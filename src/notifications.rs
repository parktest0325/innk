//! B148/B151. Only successful, explicitly subscribed reads enter bounded per-channel queues.
mod delivery;
mod manage;
mod store;
mod template;

use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Utc};
use delivery::Sender;
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{
        Mutex, RwLock,
        atomic::{AtomicU64, Ordering},
    },
    time::SystemTime,
};
use template::{DEFAULT_MESSAGE, Read};
use tokio::sync::mpsc;
use uuid::Uuid;

const LEGACY: Uuid = Uuid::from_u128(1);
const MAX_CHANNELS: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Event {
    ProtectedRead,
    PrivateRead,
}
impl Event {
    fn key(self) -> &'static str {
        match self {
            Self::ProtectedRead => "protected_read",
            Self::PrivateRead => "private_read",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    events: Vec<Event>,
    #[serde(default)]
    include_title: bool,
    credentials_file: Option<PathBuf>,
    // Inject a loopback stub only in the test binary. Not a TOML option.
    #[cfg(test)]
    #[serde(skip)]
    pub test_server: Option<std::net::SocketAddr>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Credentials {
    bot_token: String,
    chat_id: String,
}

impl Settings {
    fn credentials(&self) -> Result<Credentials> {
        let credentials = if let Some(path) = &self.credentials_file {
            let meta = path
                .symlink_metadata()
                .context("telegram.credentials_file을 확인하세요")?;
            ensure!(
                meta.is_file() && meta.len() <= 4096,
                "텔레그램 인증 파일을 확인하세요"
            );
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                ensure!(
                    meta.permissions().mode() & 0o077 == 0,
                    "텔레그램 인증 파일 권한을 600으로 제한하세요"
                );
            }
            // A TOML parse error may contain a copy of the secret. Never propagate it.
            std::fs::read_to_string(path)
                .ok()
                .and_then(|s| toml::from_str::<Credentials>(&s).ok())
                .context("텔레그램 인증 파일의 bot_token과 chat_id를 확인하세요")?
        } else {
            Credentials {
                bot_token: std::env::var("INNK_TELEGRAM_BOT_TOKEN").unwrap_or_default(),
                chat_id: std::env::var("INNK_TELEGRAM_CHAT_ID").unwrap_or_default(),
            }
        };
        credentials.validate()?;
        Ok(credentials)
    }

    fn channel(&self) -> Option<Channel> {
        if self.events.is_empty() {
            return None;
        }
        let events = [Event::ProtectedRead, Event::PrivateRead]
            .into_iter()
            .filter(|e| self.events.contains(e))
            .collect();
        Some(Channel {
            id: LEGACY,
            name: "Telegram".into(),
            enabled: true,
            events,
            include_title: self.include_title,
            message: DEFAULT_MESSAGE.into(),
            target: Target::Telegram {
                bot_token: String::new(),
                chat_id: String::new(),
            },
        })
    }
}

impl Credentials {
    fn validate(&self) -> Result<()> {
        ensure!(
            self.bot_token.split_once(':').is_some_and(|(id, key)| id
                .parse::<u64>()
                .is_ok_and(|n| n > 0)
                && id.bytes().all(|c| c.is_ascii_digit())
                && (20..=128).contains(&key.len())
                && key
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')),
            "텔레그램 봇 토큰을 확인하세요"
        );
        ensure!(
            self.chat_id
                .parse::<i64>()
                .is_ok_and(|id| id != 0 && id.to_string() == self.chat_id),
            "텔레그램 대화 ID는 0이 아닌 정수 문자열이어야 합니다"
        );
        Ok(())
    }
}

// Credentials are never serialized into the INN response. Only store::save writes Channel.
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Target {
    Telegram {
        #[serde(default)]
        bot_token: String,
        #[serde(default)]
        chat_id: String,
    },
    Webhook {
        #[serde(default)]
        url: String,
        #[serde(default)]
        use_bearer: bool,
        #[serde(default)]
        bearer: String,
        body: String,
    },
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Channel {
    #[serde(default)]
    id: Uuid,
    name: String,
    enabled: bool,
    events: Vec<Event>,
    include_title: bool,
    message: String,
    target: Target,
}

impl Channel {
    // An imported B148 channel follows the existing credential file/environment until replaced.
    fn inherited(&self) -> bool {
        self.id == LEGACY
            && matches!(&self.target,Target::Telegram{bot_token,chat_id} if bot_token.is_empty()&&chat_id.is_empty())
    }

    fn prepare(&self, config: &crate::Config) -> Result<Sender> {
        ensure!(
            !self.id.is_nil()
                && !self.name.trim().is_empty()
                && self.name.chars().count() <= 60
                && !self.name.chars().any(char::is_control),
            "채널 이름은 1~60자로 입력하세요."
        );
        ensure!(
            (1..=2).contains(&self.events.len())
                && (self.events.len() == 1 || self.events[0] != self.events[1]),
            "알림을 받을 이벤트를 선택하세요."
        );
        ensure!(
            !self.message.trim().is_empty() && self.message.chars().count() <= 4096,
            "메시지 양식은 1~4,096자로 입력하세요."
        );
        Sender::build(self, config)
    }
}

struct Binding {
    id: Uuid,
    events: Vec<Event>,
    title: bool,
    tx: mpsc::Sender<Read>,
    task: tokio::task::JoinHandle<()>,
    dropped: AtomicU64,
}

impl Drop for Binding {
    fn drop(&mut self) {
        // Disabling/removing a recipient must not drain queued private messages to the old address.
        self.task.abort();
    }
}

impl Binding {
    fn start(site: &str, channel: &Channel, sender: Sender) -> Self {
        let (tx, rx) = mpsc::channel(64);
        let task = tokio::spawn(sender.run(site.to_owned(), rx));
        Self {
            id: channel.id,
            events: channel.events.clone(),
            title: channel.include_title,
            tx,
            task,
            dropped: AtomicU64::new(0),
        }
    }
}

pub struct Notifications {
    // Management may wait for an atomic file replacement. Article rendering never takes this mutex.
    state: Mutex<store::Document>,
    active: RwLock<Vec<Binding>>,
    testing: tokio::sync::Semaphore,
}

pub fn check(config: &crate::Config) -> Result<()> {
    for channel in store::load(config)?.channels {
        channel.prepare(config)?;
    }
    Ok(())
}

impl Notifications {
    pub fn open(config: &crate::Config) -> Result<Self> {
        let state = store::load(config)?;
        let mut active = Vec::new();
        for channel in &state.channels {
            let sender = channel.prepare(config)?;
            if channel.enabled {
                active.push(Binding::start(&config.base_url, channel, sender));
            }
        }
        Ok(Self {
            state: Mutex::new(state),
            active: RwLock::new(active),
            testing: tokio::sync::Semaphore::new(1),
        })
    }

    pub fn read(&self, post: &crate::posts::Post, unlisted: bool, shared: bool) {
        let event = if post.entry.protected {
            Event::ProtectedRead
        } else if unlisted {
            Event::PrivateRead
        } else {
            return;
        };
        let bindings = self.active.read().unwrap_or_else(|e| e.into_inner());
        for binding in bindings.iter().filter(|b| b.events.contains(&event)) {
            let Ok(slot) = binding.tx.try_reserve() else {
                let count = binding.dropped.fetch_add(1, Ordering::Relaxed) + 1;
                if count.is_power_of_two() {
                    eprintln!("알림 대기열 초과 · 채널 {} 누락 누계 {count}건", binding.id);
                }
                continue;
            };
            slot.send(Read {
                event,
                shared,
                time: DateTime::<Utc>::from(SystemTime::now()),
                id: post.id,
                title: binding.title.then(|| {
                    post.entry
                        .title
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(160)
                        .collect()
                }),
            });
        }
    }
}
