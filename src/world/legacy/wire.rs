//! B97, B100. One immutable frame per room and negotiated format, shared by its recipients.
use super::{Avatar, Events, Object, Player, Room, now};
use axum::extract::ws::Message;
use serde::Serialize;

#[derive(Serialize)]
struct Welcome<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    id: u32,
    players: Vec<Avatar>,
    objects: Vec<&'a Object>,
}

#[derive(Serialize)]
struct Delta<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    players: Vec<Avatar>,
    #[serde(flatten)]
    events: &'a Events,
}

fn json(data: &impl Serialize) -> Message {
    Message::Text(serde_json::to_string(data).expect("world frame").into())
}

// innk.world.v1: unsigned little-endian fields. Each list has a u16 count.
// Counts are bounded by max_players (256) and max_entities (2000).
struct Frame(Vec<u8>);

impl Frame {
    fn list<T>(&mut self, values: impl IntoIterator<Item = T>, write: impl Fn(&mut Self, T)) {
        let offset = self.0.len();
        self.0.extend_from_slice(&[0; 2]);
        let mut count = 0u16;
        for value in values {
            write(self, value);
            count += 1;
        }
        self.0[offset..offset + 2].copy_from_slice(&count.to_le_bytes());
    }

    fn player(&mut self, p: &Player) {
        let a = p.avatar;
        self.0.extend_from_slice(&a.id.to_le_bytes());
        self.0.extend_from_slice(&a.x.to_le_bytes());
        self.0.extend_from_slice(&a.y.to_le_bytes());
        self.0.push(a.hp);
        self.0.extend_from_slice(&p.goal.0.to_le_bytes());
        self.0.extend_from_slice(&p.goal.1.to_le_bytes());
    }

    fn object(&mut self, o: &Object) {
        self.0.extend_from_slice(o.id.as_bytes());
        self.0.extend_from_slice(&o.x.to_le_bytes());
        self.0.extend_from_slice(&o.y.to_le_bytes());
        self.0
            .extend_from_slice(&o.expires.unwrap_or_default().to_le_bytes());
        self.0.push(o.kind.len() as u8);
        self.0.extend_from_slice(o.kind.as_bytes());
    }

    fn events(&mut self, e: &Events) {
        self.list(&e.left, |b, id| b.0.extend_from_slice(&id.to_le_bytes()));
        self.list(&e.hits, |b, (a, target)| {
            b.0.extend_from_slice(&a.to_le_bytes());
            b.0.extend_from_slice(&target.to_le_bytes());
        });
        self.list(&e.added, Self::object);
        self.list(&e.removed, |b, id| b.0.extend_from_slice(id.as_bytes()));
    }
}

impl Room {
    pub(super) fn welcome(&self, id: u32, compact: bool) -> Message {
        let time = now();
        let objects = self
            .objects
            .iter()
            .filter(|o| o.expires.is_none_or(|t| t > time));
        if compact {
            let mut frame = Frame(Vec::with_capacity(
                9 + 13 * self.people.len() + 36 * self.objects.len(),
            ));
            frame.0.push(1);
            frame.0.extend_from_slice(&id.to_le_bytes());
            frame.list(self.people.values(), Frame::player);
            frame.list(objects, Frame::object);
            return Message::Binary(frame.0.into());
        }
        json(&Welcome {
            kind: "welcome",
            id,
            players: self.people.values().map(|p| p.avatar).collect(),
            objects: objects.collect(),
        })
    }

    pub(super) fn publish(&mut self) {
        let events = !self.events.is_empty();
        let mut reports = 0;
        let mut moved = false;
        let mut compact = false;
        let mut legacy = false;
        for p in self.people.values() {
            reports += usize::from(p.report);
            moved |= p.moved;
            compact |= p.connection.compact;
            legacy |= !p.connection.compact;
        }
        let changed = events || reports > 0;
        if !changed && (!legacy || !moved) {
            return;
        }
        let binary = (compact && changed).then(|| {
            let mut capacity = 3 + reports * 13;
            if events {
                capacity += 8
                    + self.events.left.len() * 4
                    + self.events.hits.len() * 8
                    + self
                        .events
                        .added
                        .iter()
                        .map(|o| 29 + o.kind.len())
                        .sum::<usize>()
                    + self.events.removed.len() * 16;
            }
            let mut frame = Frame(Vec::with_capacity(capacity));
            frame.0.push(2);
            frame.list(self.people.values().filter(|p| p.report), Frame::player);
            if events {
                frame.events(&self.events);
            }
            Message::Binary(frame.0.into())
        });
        let text = legacy.then(|| {
            json(&Delta {
                kind: "delta",
                players: self
                    .people
                    .values()
                    .filter(|p| p.moved || p.report)
                    .map(|p| p.avatar)
                    .collect(),
                events: &self.events,
            })
        });
        for p in self.people.values_mut() {
            if p.report {
                p.since_report = 0;
                p.report = false;
            }
            let msg = if p.connection.compact { &binary } else { &text };
            if let Some(msg) = msg
                && p.connection.outgoing.try_send(msg.clone()).is_err()
            {
                p.connection.incoming.close();
            }
        }
        self.events.clear();
    }
}
