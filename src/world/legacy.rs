//! B97, B98, B100, B101. Compatibility for themes with no world.toml.
pub(super) mod rules;
mod wire;
use super::now;
use super::{Join, Pending, Settings, persistence::Database, runtime};
use anyhow::{Result, ensure};
use axum::extract::ws::Message;
use rules::{Effect, Script};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};
use uuid::Uuid;

#[derive(Deserialize, Debug)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Input {
    Move { x: u16, y: u16 },
    Attack { target: u32 },
    Place {},
}

// B97, B100. Original JSON and compact protocols.
pub(crate) const PROTOCOL: &str = "innk.world.v1";

impl Input {
    fn binary(frame: &[u8]) -> Option<Self> {
        Some(match *frame {
            [1, x0, x1, y0, y1] => Self::Move {
                x: u16::from_le_bytes([x0, x1]),
                y: u16::from_le_bytes([y0, y1]),
            },
            [2, a, b, c, d] => Self::Attack {
                target: u32::from_le_bytes([a, b, c, d]),
            },
            [3] => Self::Place {},
            _ => return None,
        })
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Object {
    id: Uuid,
    kind: String,
    x: u16,
    y: u16,
    expires: Option<u64>,
}

#[derive(Serialize, Copy, Clone)]
struct Avatar {
    id: u32,
    x: u16,
    y: u16,
    hp: u8,
}

struct Player {
    avatar: Avatar,
    goal: (u16, u16),
    cooldown: Instant,
    connection: Join<Input>,
    moved: bool,
    report: bool,
    since_report: u32,
}

#[derive(Default, Serialize)]
struct Events {
    left: Vec<u32>,
    hits: Vec<(u32, u32)>,
    added: Vec<Object>,
    removed: Vec<Uuid>,
}

impl Events {
    fn is_empty(&self) -> bool {
        self.left.is_empty()
            && self.hits.is_empty()
            && self.added.is_empty()
            && self.removed.is_empty()
    }
    fn clear(&mut self) {
        self.left.clear();
        self.hits.clear();
        self.added.clear();
        self.removed.clear();
    }
}

pub(super) struct Room {
    people: BTreeMap<u32, Player>,
    objects: Arc<VecDeque<Object>>,
    dirty: bool,
    events: Events,
    checked_at: u64,
}

impl Room {
    fn load(store: &Database, theme: &str, name: &str, max: usize) -> Result<Self> {
        let mut objects: VecDeque<Object> = store.load(theme, name)?;
        let count = objects.len();
        let time = now();
        objects.retain(|o| o.expires.is_none_or(|t| t > time));
        objects.drain(..objects.len().saturating_sub(max));
        ensure!(
            objects.iter().all(|o| super::label(&o.kind)),
            "월드 오브젝트 종류 오류"
        );
        Ok(Self {
            people: BTreeMap::new(),
            dirty: objects.len() != count,
            objects: Arc::new(objects),
            events: Events::default(),
            checked_at: time,
        })
    }

    fn join(&mut self, id: u32, connection: Join<Input>) {
        let avatar = Avatar {
            id,
            x: 50 + ((id % 117 + 5) % 13) as u16 * 75,
            y: 40 + (((id % 117 + 5) / 13 + 4) % 9) as u16 * 60,
            hp: 100,
        };
        let compact = connection.compact;
        self.people.insert(
            id,
            Player {
                avatar,
                goal: (avatar.x, avatar.y),
                cooldown: Instant::now(),
                connection,
                moved: false,
                report: true,
                since_report: 0,
            },
        );
        let msg = self.welcome(id, compact);
        if self.people[&id].connection.outgoing.try_send(msg).is_err() {
            self.people.remove(&id);
        }
    }

    fn expire(&mut self, time: u64) {
        if self.checked_at == time {
            return;
        }
        self.checked_at = time;
        let expired = |obj: &Object| obj.expires.is_some_and(|t| t <= time);
        if self.objects.iter().any(expired) {
            Arc::make_mut(&mut self.objects).retain(|obj| {
                if expired(obj) {
                    self.events.removed.push(obj.id);
                    false
                } else {
                    true
                }
            });
        }
    }

    fn tick(&mut self, settings: &Settings, script: Option<&Script>) {
        self.expire(now());
        let mut actions = vec![];
        let step = 240.0 / f64::from(settings.tick_rate);
        let instant = Instant::now();
        self.people.retain(|&id, p| {
            if p.connection.outgoing.is_closed() || p.connection.incoming.is_closed() {
                self.events.left.push(id);
                return false;
            }
            p.moved = false;
            let old_goal = p.goal;
            for _ in 0..32 {
                let Ok(msg) = p.connection.incoming.try_recv() else {
                    break;
                };
                match msg {
                    Input::Move { x, y } if p.avatar.hp > 0 => p.goal = (x.min(1000), y.min(560)),
                    action if p.avatar.hp > 0 && p.cooldown <= instant => {
                        p.cooldown = instant + Duration::from_millis(500);
                        actions.push((id, action));
                    }
                    _ => {}
                }
            }
            let a = &mut p.avatar;
            if a.hp == 0 {
                if p.cooldown > instant {
                    return true;
                }
                a.hp = 100;
                a.x = 500;
                a.y = 280;
                p.goal = (500, 280);
                p.report = true;
            }
            p.report |= old_goal != p.goal;
            if p.goal != (a.x, a.y) {
                let dx = f64::from(p.goal.0) - f64::from(a.x);
                let dy = f64::from(p.goal.1) - f64::from(a.y);
                let ratio = (step / dx.hypot(dy)).min(1.);
                a.x = (f64::from(a.x) + dx * ratio).round() as u16;
                a.y = (f64::from(a.y) + dy * ratio).round() as u16;
                p.moved = true;
                // Compact clients interpolate a stable goal between corrections.
                p.since_report += 1;
                p.report |= p.goal == (a.x, a.y) || p.since_report >= settings.tick_rate * 2;
            }
            true
        });
        for (id, input) in actions {
            self.act(id, input, script, settings.max_entities);
        }
        self.dirty |= !self.events.added.is_empty() || !self.events.removed.is_empty();
        self.publish();
    }
    fn act(&mut self, id: u32, input: Input, script: Option<&Script>, max: usize) {
        let a = self.people[&id].avatar;
        if a.hp == 0 {
            return;
        }
        let (action, point, distance) = match input {
            Input::Attack { target } if target != id => {
                let Some(target) = self.people.get(&target) else {
                    return;
                };
                let b = target.avatar;
                let d = f64::from(a.x.abs_diff(b.x)).hypot(f64::from(a.y.abs_diff(b.y)));
                if b.hp == 0 || d > 160.0 {
                    return;
                }
                ("attack", b, d.round() as u16)
            }
            Input::Place {} => ("place", a, 0),
            _ => return,
        };
        let hp = if action == "attack" { point.hp } else { 0 };
        let effect = if let Some(script) = script {
            let Ok(effect) = script.effect(action, hp, distance) else {
                return;
            };
            effect
        } else if hp > 0 {
            Effect {
                damage: 25,
                kind: "impact".into(),
                seconds: 3600,
            }
        } else {
            Effect {
                damage: 0,
                kind: "mark".into(),
                seconds: 86400,
            }
        };
        if hp > 0 {
            let p = self.people.get_mut(&point.id).unwrap();
            p.avatar.hp = hp.saturating_sub(effect.damage);
            if p.avatar.hp == 0 {
                p.cooldown = Instant::now() + Duration::from_secs(3);
                p.goal = (p.avatar.x, p.avatar.y);
            }
            p.report = true;
            self.events.hits.push((id, point.id));
        }
        let obj = Object {
            id: Uuid::new_v4(),
            x: point.x,
            y: point.y,
            kind: effect.kind,
            expires: (effect.seconds != 0).then(|| now() + u64::from(effect.seconds)),
        };
        let objects = Arc::make_mut(&mut self.objects);
        objects.push_back(obj.clone());
        self.events.added.push(obj);
        if objects.len() > max {
            let old = objects.pop_front().unwrap();
            self.events.removed.push(old.id);
        }
    }
}

impl runtime::Room for Room {
    type Snapshot = VecDeque<Object>;
    type Program = Option<Script>;

    fn open(
        db: &Database,
        theme: &str,
        name: &str,
        settings: &Settings,
        _: &Self::Program,
    ) -> Result<Self> {
        Self::load(db, theme, name, settings.max_entities)
    }

    fn players(&self) -> usize {
        self.people.len()
    }

    fn contains(&self, id: u32) -> bool {
        self.people.contains_key(&id)
    }

    fn accept(&mut self, id: u32, conn: Pending) {
        self.join(
            id,
            conn.begin(|msg, compact| match msg {
                Message::Text(text) if !compact => serde_json::from_str(text.as_str()).ok(),
                Message::Binary(data) if compact => Input::binary(&data),
                _ => None,
            }),
        );
    }

    fn step(&mut self, settings: &Settings, script: &Self::Program) {
        self.tick(settings, script.as_ref());
    }

    fn snapshot(&mut self) -> Option<Arc<Self::Snapshot>> {
        std::mem::take(&mut self.dirty).then(|| self.objects.clone())
    }
}

#[cfg(test)]
mod tests;
