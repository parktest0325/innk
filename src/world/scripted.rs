//! B101. Schema-driven rooms. Game names and rules live in the selected theme.
mod lua;
mod state;
#[cfg(test)]
mod tests;
mod wire;

use super::{
    Join, Pending, Settings, now, persistence::Database, read_theme, runtime, schema::Schema,
};
use anyhow::{Context, Result};
use axum::body::Bytes;
use lua::Script;
use state::{State, Stored};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

pub(super) struct Program {
    schema: Arc<Schema>,
    source: String,
    modules: Vec<(String, String)>,
}

impl Program {
    pub(super) fn load(dir: &Path, settings: &mut Settings) -> Result<Self> {
        let schema = Arc::new(Schema::parse(&read_theme(dir, "world.toml")?, settings)?);
        // B101, B123, B125. Read the manifest's fixed list once, using the
        // theme's usual file boundary. No Lua runtime file lookup or require.
        let source = read_theme(dir, "server/world.lua")?;
        let mut modules = Vec::with_capacity(schema.modules.len());
        let mut total = source.len();
        for name in &schema.modules {
            let body = read_theme(dir, &format!("server/{name}.lua"))?;
            total += body.len();
            anyhow::ensure!(
                total <= 128 * 1024,
                "서버 Lua 소스 합계는 최대 128 KiB입니다"
            );
            modules.push((name.clone(), body));
        }
        Ok(Self {
            schema,
            source,
            modules,
        })
    }
    fn script(&self, settings: &Settings, saved: Vec<Stored>) -> Result<Script> {
        let state = State::load(self.schema.clone(), settings.max_entities, saved)?;
        Script::load(&self.source, &self.modules, state, settings.tick_rate)
            .context("server/world.lua 초기화 오류")
    }
    pub(super) fn check(&self, settings: &Settings) -> Result<()> {
        let script = self.script(settings, vec![])?;
        script.join(1).context("world.lua join")?;
        script
            .tick(1.0 / f64::from(settings.tick_rate))
            .context("world.lua tick")?;
        script.leave(1).context("world.lua leave")?;
        Ok(())
    }
}

pub(super) struct Room {
    script: Script,
    peers: BTreeMap<u32, Join<Bytes>>,
    last_error: Option<Instant>,
}

fn report(last: &mut Option<Instant>, err: mlua::Error) {
    if last.is_none_or(|time| time.elapsed() >= Duration::from_secs(10)) {
        eprintln!("world.lua: {err}");
        *last = Some(Instant::now());
    }
}

impl Room {
    fn join(&mut self, id: u32, conn: Join<Bytes>) {
        self.script
            .lua
            .app_data_mut::<State>()
            .unwrap()
            .expire(now());
        if let Err(err) = self.script.join(id) {
            report(&mut self.last_error, err);
            return;
        }
        let s = self.script.lua.app_data_ref::<State>().unwrap();
        let sent = conn.outgoing.try_send(s.schema.descriptor.clone()).is_ok()
            && conn
                .outgoing
                .try_send(wire::frame(&s, Some(id)).unwrap())
                .is_ok();
        drop(s);
        if sent {
            self.peers.insert(id, conn);
        } else if let Err(err) = self.script.leave(id) {
            report(&mut self.last_error, err);
        }
    }

    fn advance(&mut self, rate: u32) {
        self.script
            .lua
            .app_data_mut::<State>()
            .unwrap()
            .expire(now());
        self.peers.retain(|&id, conn| {
            if conn.incoming.is_closed() || conn.outgoing.is_closed() {
                if let Err(err) = self.script.leave(id) {
                    report(&mut self.last_error, err);
                }
                return false;
            }
            // Bound a burst from one socket independently of other peers.
            for _ in 0..60u32.div_ceil(rate).min(32) {
                let Ok(input) = conn.incoming.try_recv() else {
                    break;
                };
                if let Err(err) = self.script.command(id, &input) {
                    report(&mut self.last_error, err);
                }
            }
            true
        });
        if !self.peers.is_empty()
            && let Err(err) = self.script.tick(1.0 / f64::from(rate))
        {
            report(&mut self.last_error, err);
        }

        let mut s = self.script.lua.app_data_mut::<State>().unwrap();
        let update = wire::frame(&s, None);
        s.sent();
        drop(s);
        if let Some(frame) = update {
            self.peers.retain(|&id, conn| {
                if conn.outgoing.try_send(frame.clone()).is_ok() {
                    return true;
                }
                if let Err(err) = self.script.leave(id) {
                    report(&mut self.last_error, err);
                }
                false
            });
        }
    }
}

impl runtime::Room for Room {
    type Snapshot = state::Snapshot;
    type Program = Program;

    fn open(
        db: &Database,
        theme: &str,
        name: &str,
        settings: &Settings,
        program: &Program,
    ) -> Result<Self> {
        let script = program.script(settings, db.load(theme, name)?)?;
        Ok(Self {
            script,
            peers: BTreeMap::new(),
            last_error: None,
        })
    }
    fn players(&self) -> usize {
        self.peers.len()
    }
    fn contains(&self, id: u32) -> bool {
        self.peers.contains_key(&id)
    }
    fn accept(&mut self, id: u32, conn: Pending) {
        let schema = self
            .script
            .lua
            .app_data_ref::<State>()
            .unwrap()
            .schema
            .clone();
        self.join(id, conn.begin(move |msg, _| schema.command(msg)));
    }
    fn step(&mut self, settings: &Settings, _: &Program) {
        self.advance(settings.tick_rate);
    }
    fn snapshot(&mut self) -> Option<Arc<Self::Snapshot>> {
        self.script.lua.app_data_mut::<State>().unwrap().snapshot()
    }
}
