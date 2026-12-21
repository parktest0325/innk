//! B101. One room's authoritative state. Only successful Lua calls commit their
//! touched records and events. No copies of an idle room or per-client state.
use crate::world::{
    now,
    schema::{self, Layout, Schema, Value},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize, Serializer, ser::SerializeMap};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::Arc,
    time::Instant,
};
use uuid::Uuid;

#[derive(Deserialize)]
pub(super) struct Stored {
    id: Uuid,
    kind: String,
    expires: Option<u64>,
    // Preserves the previous courtyard's flat {id, kind, x, y, expires} rows.
    #[serde(flatten)]
    values: BTreeMap<String, Value>,
}

#[derive(Clone)]
pub(super) struct Row {
    pub kind: u8,
    pub data: Arc<[u8]>,
    pub uid: Option<Uuid>,
    pub expires: Option<u64>,
    pub mask: u32,
    pub quiet: u32,
}

impl Row {
    pub fn new(kind: u8, layout: &Layout, ttl: u32) -> Self {
        Self {
            kind,
            data: vec![0; layout.size].into(),
            uid: layout.persistent.then(Uuid::new_v4),
            expires: (ttl != 0).then(|| now() + u64::from(ttl)),
            mask: layout.full(),
            quiet: 0,
        }
    }
}

// The World thread takes a shallow snapshot of the persistent records. Decoding
// and JSON field names belong to the SQLite worker, outside the tick budget.
pub(in crate::world) struct Snapshot {
    schema: Arc<Schema>,
    rows: Vec<Row>,
}

impl Serialize for Snapshot {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        struct Record<'a>(&'a Layout, &'a Row);
        impl Serialize for Record<'_> {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                let mut map = serializer.serialize_map(Some(self.0.fields.len() + 3))?;
                map.serialize_entry("id", &self.1.uid)?;
                map.serialize_entry("kind", &self.0.name)?;
                map.serialize_entry("expires", &self.1.expires)?;
                for field in &self.0.fields {
                    map.serialize_entry(&field.0, &field.read(&self.1.data))?;
                }
                map.end()
            }
        }
        serializer.collect_seq(
            self.rows
                .iter()
                .map(|row| Record(&self.schema.entities[row.kind as usize], row)),
        )
    }
}

pub(super) struct State {
    pub schema: Arc<Schema>,
    pub rows: BTreeMap<u32, Row>,
    // Numeric session IDs occupy the lower half, session-independent entities
    // the upper half. Only persistent entities also have a permanent UUID.
    order: VecDeque<u32>,
    next: u32,
    pub(super) max: usize,
    dirty: bool,
    checked: u64,
    pub clock: Instant,
    pub reports: Vec<u32>,
    pub removed: Vec<u32>,
    pub events: Vec<Vec<u8>>,
    changes: BTreeMap<u32, Option<Row>>,
    pending: Vec<Vec<u8>>,
    pub budget: usize,
    spawned: usize,
}

impl State {
    pub fn load(schema: Arc<Schema>, max: usize, mut saved: Vec<Stored>) -> Result<Self> {
        let checked = now();
        let original = saved.len();
        saved.retain(|item| item.expires.is_none_or(|t| t > checked));
        saved.drain(..saved.len().saturating_sub(max));
        let mut state = Self {
            schema,
            rows: BTreeMap::new(),
            order: VecDeque::new(),
            next: 0x8000_0000,
            max,
            dirty: saved.len() != original,
            checked,
            clock: Instant::now(),
            reports: vec![],
            removed: vec![],
            events: vec![],
            changes: BTreeMap::new(),
            pending: vec![],
            budget: 0,
            spawned: 0,
        };
        let mut ids = BTreeSet::new();
        for item in saved {
            let id = state.new_id();
            let kind = schema::index(&state.schema.entities, &item.kind)
                .with_context(|| format!("world 저장 데이터에 알 수 없는 종류 {}", item.kind))?;
            let layout = &state.schema.entities[kind as usize];
            ensure!(
                layout.persistent
                    && ids.insert(item.id)
                    && item.values.len() == layout.fields.len(),
                "world 저장 형식 오류: {}",
                item.kind
            );
            let mut data = vec![0; layout.size].into_boxed_slice();
            for (key, value) in item.values {
                let index = layout.index(&key).context("world 저장 필드 오류")?;
                layout
                    .write(&mut data, index, value)
                    .context("world 저장 값 오류")?;
            }
            state.rows.insert(
                id,
                Row {
                    kind,
                    data: data.into(),
                    uid: Some(item.id),
                    expires: item.expires,
                    mask: 0,
                    quiet: 0,
                },
            );
            state.order.push_back(id);
        }
        Ok(state)
    }

    pub fn snapshot(&mut self) -> Option<Arc<Snapshot>> {
        if !std::mem::take(&mut self.dirty) {
            return None;
        }
        let rows = self
            .order
            .iter()
            .map(|id| &self.rows[id])
            .filter(|row| row.uid.is_some())
            .cloned()
            .collect();
        Some(Arc::new(Snapshot {
            schema: self.schema.clone(),
            rows,
        }))
    }

    fn new_id(&mut self) -> u32 {
        loop {
            let id = self.next;
            self.next = self.next.wrapping_add(1) | 0x8000_0000;
            if !self.rows.contains_key(&id) && !self.changes.contains_key(&id) {
                return id;
            }
        }
    }

    pub fn get(&self, id: u32) -> Option<&Row> {
        match self.changes.get(&id) {
            Some(row) => row.as_ref(),
            None => self.rows.get(&id),
        }
    }

    pub fn ids(&self, kind: u8) -> Vec<u32> {
        let mut ids = self
            .rows
            .iter()
            .filter_map(|(&id, row)| {
                (row.kind == kind && !matches!(self.changes.get(&id), Some(None))).then_some(id)
            })
            .collect::<Vec<_>>();
        ids.extend(self.changes.iter().filter_map(|(&id, row)| {
            (!self.rows.contains_key(&id) && row.as_ref().is_some_and(|r| r.kind == kind))
                .then_some(id)
        }));
        ids
    }

    pub fn stage(&mut self, id: u32, row: Option<Row>) {
        self.changes.insert(id, row);
    }

    pub fn spawn(&mut self, row: Row) -> Option<u32> {
        // Includes entities created then immediately removed, to bound churn.
        if self.spawned >= self.max.max(256) {
            return None;
        }
        self.spawned += 1;
        let id = self.new_id();
        self.stage(id, Some(row));
        Some(id)
    }

    pub fn emit(&mut self, data: Vec<u8>) -> bool {
        if self.events.len() + self.pending.len() >= 256 {
            return false;
        }
        self.pending.push(data);
        true
    }

    pub fn finish(&mut self, success: bool) {
        if !success {
            self.changes.clear();
            self.pending.clear();
            return;
        }
        self.events.append(&mut self.pending);
        for (id, after) in std::mem::take(&mut self.changes) {
            match after {
                Some(row) => {
                    self.dirty |= row.uid.is_some();
                    let object = row.kind != self.schema.player;
                    let notify = row.mask != 0;
                    let old = self.rows.insert(id, row);
                    // Queue a record just once, even after several writes in one tick.
                    if notify && old.as_ref().is_none_or(|r| r.mask == 0) {
                        self.reports.push(id);
                    }
                    if old.is_none() && object {
                        self.order.push_back(id);
                    }
                }
                None => self.remove(id),
            }
        }
        while self.order.len() > self.max {
            let id = self.order.pop_front().unwrap();
            self.discard(id);
        }
    }

    fn discard(&mut self, id: u32) {
        if let Some(row) = self.rows.remove(&id) {
            self.dirty |= row.uid.is_some();
            self.removed.push(id);
        }
    }
    pub fn remove(&mut self, id: u32) {
        if id >= 0x8000_0000 {
            self.order.retain(|&key| key != id);
        }
        self.discard(id);
    }

    pub fn expire(&mut self, time: u64) {
        if self.checked == time {
            return;
        }
        self.checked = time;
        self.order.retain(|id| {
            if self.rows[id].expires.is_some_and(|t| t <= time) {
                let row = self.rows.remove(id).unwrap();
                self.dirty |= row.uid.is_some();
                self.removed.push(*id);
                false
            } else {
                true
            }
        });
    }

    pub fn sent(&mut self) {
        self.spawned = 0;
        self.events.clear();
        self.removed.clear();
        for id in self.reports.drain(..) {
            if let Some(row) = self.rows.get_mut(&id) {
                row.mask = 0;
                row.quiet = 0;
            }
        }
    }
}
