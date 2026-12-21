//! B97, B100, B101. Only this worker touches the World database after startup.
use crate::storage::Store;
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::Duration,
};

type Batch<T> = BTreeMap<String, Arc<T>>;

pub(super) struct Database(Connection);

impl Database {
    pub(super) fn open(path: &Path, articles: &Store) -> Result<Self> {
        let mut db = Connection::open(path.with_added_extension("world.sqlite3"))?;
        if !db.table_exists(None, "world_state")? {
            let tx = db.transaction()?;
            tx.execute_batch(
                "CREATE TABLE world_state(
                    theme TEXT NOT NULL, room TEXT NOT NULL, objects TEXT NOT NULL,
                    PRIMARY KEY(theme,room)
                )",
            )?;
            articles.copy_world_state(&tx)?;
            tx.commit()?;
        }
        Ok(Self(db))
    }

    pub(super) fn load<T: DeserializeOwned>(&self, theme: &str, room: &str) -> Result<T> {
        let raw: Option<String> = self
            .0
            .query_row(
                "SELECT objects FROM world_state WHERE theme=?1 AND room=?2",
                params![theme, room],
                |r| r.get(0),
            )
            .optional()?;
        Ok(serde_json::from_str(raw.as_deref().unwrap_or("[]"))?)
    }

    fn save<T: Serialize>(&mut self, theme: &str, batch: &Batch<T>) -> Result<()> {
        let tx = self.0.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO world_state(theme,room,objects) VALUES(?1,?2,?3)
                 ON CONFLICT(theme,room) DO UPDATE SET objects=excluded.objects",
            )?;
            for (room, objects) in batch {
                stmt.execute(params![
                    theme,
                    room,
                    serde_json::to_string(objects.as_ref())?
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

pub(super) struct Writer<T> {
    pending: Arc<Mutex<Batch<T>>>,
    wake: Option<mpsc::SyncSender<()>>,
    worker: Option<thread::JoinHandle<()>>,
}

impl<T: Serialize + Send + Sync + 'static> Writer<T> {
    pub(super) fn start(mut db: Database, theme: String) -> Result<Self> {
        let pending = Arc::new(Mutex::new(Batch::new()));
        let queue = pending.clone();
        let (wake, rx) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("innk-world-save".into())
            .spawn(move || {
                let mut batch = Batch::new();
                loop {
                    let closing = if batch.is_empty() {
                        rx.recv().is_err()
                    } else {
                        // Retry a failed write even after the last visitor has left.
                        matches!(
                            rx.recv_timeout(Duration::from_secs(1)),
                            Err(mpsc::RecvTimeoutError::Disconnected)
                        )
                    };
                    // A newer snapshot always supersedes a failed or queued one.
                    let updates = std::mem::take(&mut *queue.lock().unwrap());
                    batch.extend(updates);
                    if !batch.is_empty() {
                        match db.save(&theme, &batch) {
                            Ok(()) => batch.clear(),
                            Err(err) => eprintln!("월드 저장 실패: {err}"),
                        }
                    }
                    if closing {
                        break;
                    }
                }
            })?;
        Ok(Self {
            pending,
            wake: Some(wake),
            worker: Some(worker),
        })
    }

    pub(super) fn submit(&self, snapshots: Batch<T>) {
        if snapshots.is_empty() {
            return;
        }
        self.pending.lock().unwrap().extend(snapshots);
        // At most one wake-up and one pending snapshot per configured room.
        let _ = self.wake.as_ref().unwrap().try_send(());
    }
}

impl<T> Drop for Writer<T> {
    fn drop(&mut self) {
        self.wake.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
