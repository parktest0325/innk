//! B97, B100, B101. One scheduler, admission policy and writer for all World protocols.
use super::{
    Pending, Settings,
    persistence::{Database, Writer},
};
use crate::storage::Store;
use anyhow::Result;
use serde::Serialize;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

pub(super) trait Room: Sized + Send + 'static {
    type Snapshot: Serialize + Send + Sync + 'static;
    type Program: Send + 'static;

    fn open(
        db: &Database,
        theme: &str,
        name: &str,
        settings: &Settings,
        program: &Self::Program,
    ) -> Result<Self>;
    fn players(&self) -> usize;
    fn contains(&self, id: u32) -> bool;
    fn accept(&mut self, id: u32, conn: Pending);
    fn step(&mut self, settings: &Settings, program: &Self::Program);
    fn snapshot(&mut self) -> Option<Arc<Self::Snapshot>>;
}

pub(super) struct Engine<R: Room> {
    rooms: BTreeMap<String, R>,
    settings: Settings,
    writer: Writer<R::Snapshot>,
    program: R::Program,
}

impl<R: Room> Engine<R> {
    pub(super) fn launch(
        settings: Settings,
        theme: String,
        program: R::Program,
        path: &Path,
        articles: &Store,
        queue: mpsc::Receiver<Pending>,
    ) -> Result<()> {
        let db = Database::open(path, articles)?;
        let mut rooms = BTreeMap::new();
        for name in &settings.rooms {
            rooms.insert(
                name.clone(),
                R::open(&db, &theme, name, &settings, &program)?,
            );
        }
        let writer = Writer::start(db, theme)?;
        let engine = Self {
            rooms,
            settings,
            writer,
            program,
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        std::thread::Builder::new()
            .name("innk-world".into())
            .spawn(move || runtime.block_on(engine.run(queue)))?;
        Ok(())
    }

    pub(super) async fn run(mut self, mut queue: mpsc::Receiver<Pending>) {
        let mut timer = tokio::time::interval(Duration::from_secs(1) / self.settings.tick_rate);
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut last_save = Instant::now();
        let mut id = 0u32;
        loop {
            let active = self.rooms.values().any(|r| r.players() != 0);
            let incoming = if active {
                tokio::select! {
                    biased;
                    _ = timer.tick() => None,
                    pending = queue.recv() => Some(pending),
                }
            } else {
                let pending = queue.recv().await;
                timer.reset_immediately();
                Some(pending)
            };
            if let Some(pending) = incoming {
                let Some(conn) = pending else {
                    self.flush();
                    return;
                };
                if self.rooms.values().map(|r| r.players()).sum::<usize>()
                    < self.settings.max_players
                {
                    // The upper half of the ID space is reserved for entities.
                    loop {
                        id = id % 0x7fff_ffff + 1;
                        if !self.rooms.values().any(|room| room.contains(id)) {
                            break;
                        }
                    }
                    self.rooms.get_mut(&conn.room).unwrap().accept(id, conn);
                }
                continue;
            }
            let mut emptied = false;
            for room in self.rooms.values_mut() {
                if room.players() != 0 {
                    room.step(&self.settings, &self.program);
                    emptied |= room.players() == 0;
                }
            }
            if last_save.elapsed() >= Duration::from_secs(1) || emptied {
                self.flush();
                last_save = Instant::now();
            }
        }
    }

    fn flush(&mut self) {
        let snapshots = self
            .rooms
            .iter_mut()
            .filter_map(|(name, room)| room.snapshot().map(|data| (name.clone(), data)))
            .collect();
        self.writer.submit(snapshots);
    }
}
