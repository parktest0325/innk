//! B97, B101. Optional, bounded rooms. World traffic has no access to posts or accounts.
mod legacy;
mod persistence;
mod runtime;
mod schema;
mod scripted;
use crate::storage::Store;
use anyhow::{Context, Result, ensure};
use axum::{
    extract::{
        WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use futures_util::SinkExt;
use serde::{Deserialize, Serialize};
use std::{
    io::Read,
    path::Path,
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc};

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub enabled: bool,
    pub rooms: Vec<String>,
    max_players: usize,
    tick_rate: u32,
    max_entities: usize,
    #[serde(skip_serializing)]
    allow_scripts: bool,
    #[serde(skip)]
    schema: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            rooms: vec!["main".into()],
            max_players: 100,
            tick_rate: 10,
            max_entities: 256,
            allow_scripts: false,
            schema: false,
        }
    }
}
fn label(s: &str) -> bool {
    (1..=32).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}
fn read_theme(root: &Path, name: &str) -> Result<String> {
    let mut source = String::new();
    crate::files::open_file(root, &root.join(name))
        .with_context(|| format!("{name} 파일을 확인하세요"))?
        .take(65537)
        .read_to_string(&mut source)?;
    ensure!(source.len() <= 65536, "{name}는 최대 64 KiB입니다");
    Ok(source)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

enum Plan {
    Legacy(Option<legacy::rules::Script>),
    Scripted(scripted::Program),
}

impl Settings {
    pub fn protocol(&self) -> &'static str {
        if self.schema {
            schema::PROTOCOL
        } else {
            legacy::PROTOCOL
        }
    }

    pub fn check(&self, db: Option<&Path>, dir: &Path) -> Result<()> {
        let mut settings = self.clone();
        if let Some(Plan::Scripted(program)) = settings.prepare(db, dir)? {
            program.check(&settings)?;
        }
        Ok(())
    }

    fn prepare(&mut self, db: Option<&Path>, dir: &Path) -> Result<Option<Plan>> {
        if !self.enabled {
            return Ok(None);
        }
        ensure!(db.is_some(), "world 저장에는 database가 필요합니다");
        ensure!(
            (1..=256).contains(&self.max_players)
                && (1..=30).contains(&self.tick_rate)
                && (1..=2000).contains(&self.max_entities),
            "world 설정 범위를 확인하세요"
        );
        ensure!(
            (1..=16).contains(&self.rooms.len())
                && self
                    .rooms
                    .iter()
                    .enumerate()
                    .all(|(i, s)| label(s) && !self.rooms[..i].contains(s)),
            "world.rooms 이름 또는 개수가 잘못되었습니다"
        );
        // Never fall back to legacy rules on a broken or inaccessible manifest.
        match dir.join("world.toml").symlink_metadata() {
            Ok(_) => {
                ensure!(
                    self.allow_scripts,
                    "world.toml 테마는 world.allow_scripts = true가 필요합니다"
                );
                self.schema = true;
                Ok(Some(Plan::Scripted(scripted::Program::load(dir, self)?)))
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                let rule = self
                    .allow_scripts
                    .then(|| legacy::rules::Script::load(dir))
                    .transpose()?;
                Ok(Some(Plan::Legacy(rule)))
            }
            Err(err) => Err(err.into()),
        }
    }
}

// B101. This browser module is built into the server, independent of theme assets.
pub async fn client() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        include_str!("world/client.js"),
    )
}

struct Pending {
    room: String,
    socket: WebSocket,
    slot: OwnedSemaphorePermit,
}

struct Join<I> {
    incoming: mpsc::Receiver<I>,
    outgoing: mpsc::Sender<Message>,
    compact: bool,
}

impl Pending {
    // Run all session work on the World runtime, including slow socket writes.
    fn begin<I: Send + 'static>(
        self,
        decode: impl Fn(Message, bool) -> Option<I> + Send + 'static,
    ) -> Join<I> {
        let compact = self.socket.protocol().is_some();
        let (outgoing, rx) = mpsc::channel(16);
        let (tx, incoming) = mpsc::channel(32);
        tokio::spawn(async move {
            let _slot = self.slot;
            session(self.socket, tx, rx, compact, decode).await;
        });
        Join {
            incoming,
            outgoing,
            compact,
        }
    }
}

pub struct World {
    limit: Arc<Semaphore>,
    join: mpsc::Sender<Pending>,
    origin: String,
    protocol: &'static str,
    rooms: Vec<String>,
}

impl World {
    pub fn start(config: &mut crate::Config, dir: &Path, store: &Store) -> Result<Option<Self>> {
        let Some(plan) = config.world.prepare(config.database.as_deref(), dir)? else {
            return Ok(None);
        };
        let settings = config.world.clone();
        let (join, queue) = mpsc::channel(settings.max_players);
        let world = Self {
            limit: Arc::new(Semaphore::new(settings.max_players)),
            join,
            origin: config.base_url.clone(),
            protocol: settings.protocol(),
            rooms: settings.rooms.clone(),
        };
        let db = config
            .database
            .as_deref()
            .expect("validated world database");
        let theme = config.theme.clone();
        match plan {
            Plan::Scripted(program) => runtime::Engine::<scripted::Room>::launch(
                settings, theme, program, db, store, queue,
            )?,
            Plan::Legacy(rule) => {
                runtime::Engine::<legacy::Room>::launch(settings, theme, rule, db, store, queue)?
            }
        }
        Ok(Some(world))
    }

    pub fn connect(&self, room: String, headers: HeaderMap, ws: WebSocketUpgrade) -> Response {
        if !self.rooms.contains(&room) {
            return StatusCode::NOT_FOUND.into_response();
        }
        if headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) != Some(self.origin.as_str()) {
            return StatusCode::FORBIDDEN.into_response();
        }
        let ws = ws.protocols([self.protocol]);
        if self.protocol == schema::PROTOCOL && ws.selected_protocol().is_none() {
            return StatusCode::BAD_REQUEST.into_response();
        }
        let Ok(slot) = self.limit.clone().try_acquire_owned() else {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        };
        let join = self.join.clone();
        ws.read_buffer_size(1024)
            .write_buffer_size(0)
            .max_message_size(512)
            .max_frame_size(512)
            .on_upgrade(move |socket| async move {
                let _ = join.try_send(Pending { room, socket, slot });
            })
    }
}

async fn session<I>(
    mut socket: WebSocket,
    tx: mpsc::Sender<I>,
    mut rx: mpsc::Receiver<Message>,
    compact: bool,
    decode: impl Fn(Message, bool) -> Option<I>,
) {
    let mut ping = tokio::time::interval(Duration::from_secs(15));
    ping.reset();
    let mut alive = Instant::now();
    let mut window = alive;
    let mut count = 0;
    loop {
        // A full outbound queue removes this player. Do not drain obsolete frames.
        if tx.is_closed() {
            break;
        }
        let send = tokio::select! {
            msg = rx.recv() => match msg {
                Some(data) => data,
                None => break,
            },
            _ = ping.tick() => {
                if alive.elapsed() > Duration::from_secs(45) { break; }
                Message::Ping(Default::default())
            }
            input = socket.recv() => {
                let Some(Ok(msg)) = input else { break };
                // B97, B107. Tungstenite queues a reply when it receives Close.
                // Release the player before waiting on the final socket flush.
                if matches!(msg, Message::Close(_)) {
                    drop(tx);
                    rx.close();
                    let _ = tokio::time::timeout(Duration::from_secs(1), socket.flush()).await;
                    break;
                }
                alive = Instant::now();
                if window.elapsed() >= Duration::from_secs(1) {
                    window = alive;
                    count = 0;
                }
                count += 1;
                if count > 60 { break; }
                let input = match msg {
                    Message::Ping(_) | Message::Pong(_) => continue,
                    msg => decode(msg, compact),
                };
                let Some(input) = input else { break };
                if tx.try_send(input).is_err() { break; }
                continue;
            }
        };
        if !matches!(
            tokio::time::timeout(Duration::from_secs(4), socket.send(send)).await,
            Ok(Ok(()))
        ) {
            break;
        }
    }
}
