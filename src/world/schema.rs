//! B101, B107. Compile the theme's record layouts once. Indexes come from the
//! descriptor, never from the order of a TOML parser or from a game-specific enum.
use super::{Settings, label};
use anyhow::{Context, Result, ensure};
use axum::{body::Bytes, extract::ws::Message};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const PROTOCOL: &str = "innk.world.v2";
const MAX_FIELDS: usize = 32;
const MAX_KINDS: usize = 32;

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Scalar {
    U8,
    U16,
    U32,
    I8,
    I16,
    I32,
    F32,
    Bool,
}

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(untagged)]
pub(super) enum Value {
    Int(i64),
    Float(f64),
    Bool(bool),
}

impl Scalar {
    pub fn size(self) -> usize {
        match self {
            Self::U8 | Self::I8 | Self::Bool => 1,
            Self::U16 | Self::I16 => 2,
            Self::U32 | Self::I32 | Self::F32 => 4,
        }
    }

    // All callers slice using a previously checked layout.
    fn decode(self, bytes: &[u8]) -> Value {
        macro_rules! read {
            ($ty:ty) => {
                <$ty>::from_le_bytes(bytes.try_into().unwrap())
            };
        }
        match self {
            Self::U8 => Value::Int(bytes[0].into()),
            Self::I8 => Value::Int(read!(i8).into()),
            Self::U16 => Value::Int(read!(u16).into()),
            Self::I16 => Value::Int(read!(i16).into()),
            Self::U32 => Value::Int(read!(u32).into()),
            Self::I32 => Value::Int(read!(i32).into()),
            Self::F32 => Value::Float(read!(f32).into()),
            Self::Bool => Value::Bool(bytes[0] == 1),
        }
    }

    fn encode(self, value: Value, out: &mut [u8]) -> Option<()> {
        macro_rules! integer {
            ($ty:ty) => {{
                let n = match value {
                    Value::Int(i) => <$ty>::try_from(i).ok()?,
                    Value::Float(f)
                        if f.fract() == 0.0 && f >= <$ty>::MIN as f64 && f <= <$ty>::MAX as f64 =>
                    {
                        f as $ty
                    }
                    _ => return None,
                };
                out.copy_from_slice(&n.to_le_bytes());
            }};
        }
        match self {
            Self::U8 => integer!(u8),
            Self::I8 => integer!(i8),
            Self::U16 => integer!(u16),
            Self::I16 => integer!(i16),
            Self::U32 => integer!(u32),
            Self::I32 => integer!(i32),
            Self::F32 => {
                let n = match value {
                    Value::Int(v) => v as f32,
                    Value::Float(v) => v as f32,
                    _ => return None,
                };
                if !n.is_finite() {
                    return None;
                }
                out.copy_from_slice(&n.to_le_bytes());
            }
            Self::Bool => {
                let Value::Bool(v) = value else { return None };
                out[0] = u8::from(v);
            }
        }
        Some(())
    }
}

// B107. Keep entity masks and persistence fixed-width. A command or event
// may append a single length-prefixed UTF-8 string after its numeric fields.
pub(super) const TEXT_LIMIT: usize = 240;

pub(super) fn valid_text(s: &str) -> bool {
    s.len() <= TEXT_LIMIT && !s.trim().is_empty() && !s.chars().any(char::is_control)
}

#[derive(Deserialize)]
#[serde(untagged)]
enum FieldType {
    Fixed(Scalar),
    Named(String),
}

type Types = BTreeMap<String, BTreeMap<String, FieldType>>;

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Limits {
    tick_rate: Option<u32>,
    max_players: Option<usize>,
    max_entities: Option<usize>,
    persistent: Vec<String>,
    modules: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    #[serde(default)]
    world: Limits,
    entity: Types,
    #[serde(default)]
    command: Types,
    #[serde(default)]
    event: Types,
}

// Only [name, type] is public. Offsets and widths are precomputed on each end.
#[derive(Serialize)]
pub(super) struct Field(pub String, pub Scalar, #[serde(skip)] usize);

impl Field {
    pub fn bytes<'a>(&self, data: &'a [u8]) -> &'a [u8] {
        &data[self.2..self.2 + self.1.size()]
    }
    pub fn read(&self, data: &[u8]) -> Value {
        self.1.decode(self.bytes(data))
    }
}

#[derive(Serialize)]
pub(super) struct Layout {
    pub name: String,
    pub fields: Vec<Field>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub persistent: bool,
    #[serde(skip)]
    pub size: usize,
}

fn check_name(name: &str) -> bool {
    label(name) && !matches!(name, "__proto__" | "prototype" | "constructor")
}

impl Layout {
    fn compile(types: Types, entities: bool) -> Result<Vec<Self>> {
        ensure!(
            types.len() <= MAX_KINDS,
            "world.toml: 종류는 분류별로 최대 {MAX_KINDS}개입니다"
        );
        types
            .into_iter()
            .map(|(name, values)| {
                ensure!(
                    check_name(&name)
                        && values.len() <= MAX_FIELDS
                        && (!entities || !values.is_empty()),
                    "world.toml: {name} 이름이나 필드 개수 오류"
                );
                let mut size = 0;
                let mut fields = Vec::with_capacity(values.len());
                let mut text = None;
                for (key, ty) in values {
                    ensure!(
                        check_name(&key)
                            && !matches!(key.as_str(), "id" | "type" | "kind" | "uid" | "expires"),
                        "world.toml: {name}.{key} 필드 이름 오류"
                    );
                    match ty {
                        FieldType::Fixed(ty) => {
                            fields.push(Field(key, ty, size));
                            size += ty.size();
                        }
                        FieldType::Named(ty) => {
                            ensure!(
                                ty == "text" && !entities && text.is_none(),
                                "world.toml: {name}.{key} 타입 오류. text는 명령과 이벤트에 하나씩만 허용됩니다"
                            );
                            text = Some(key);
                        }
                    }
                }
                Ok(Self {
                    name,
                    fields,
                    text,
                    size,
                    persistent: false,
                })
            })
            .collect()
    }
    pub fn full(&self) -> u32 {
        ((1u64 << self.fields.len()) - 1) as u32
    }
    pub fn mask_size(&self) -> usize {
        self.fields.len().div_ceil(8)
    }
    pub fn read_text<'a>(&self, bytes: &'a [u8]) -> Option<&'a str> {
        let (&len, data) = bytes.get(self.size..)?.split_first()?;
        if data.len() != usize::from(len) || data.len() > TEXT_LIMIT {
            return None;
        }
        let text = std::str::from_utf8(data).ok()?;
        valid_text(text).then_some(text)
    }

    pub fn valid(&self, bytes: &[u8]) -> bool {
        let valid_length = if self.text.is_some() {
            self.read_text(bytes).is_some()
        } else {
            bytes.len() == self.size
        };
        valid_length
            && self.fields.iter().all(|f| match f.1 {
                Scalar::F32 => matches!(f.read(bytes), Value::Float(v) if v.is_finite()),
                Scalar::Bool => f.bytes(bytes)[0] <= 1,
                _ => true,
            })
    }

    pub fn index(&self, key: &str) -> Option<usize> {
        self.fields.binary_search_by(|f| f.0.as_str().cmp(key)).ok()
    }
    pub fn write(&self, data: &mut [u8], index: usize, value: Value) -> Option<bool> {
        let f = &self.fields[index];
        let mut tmp = [0; 4];
        let bytes = &mut tmp[..f.1.size()];
        f.1.encode(value, bytes)?;
        if bytes == f.bytes(data) {
            return Some(false);
        }
        data[f.2..f.2 + bytes.len()].copy_from_slice(bytes);
        Some(true)
    }
}

pub(super) fn index(layouts: &[Layout], key: &str) -> Option<u8> {
    layouts
        .binary_search_by(|l| l.name.as_str().cmp(key))
        .ok()
        .map(|i| i as u8)
}

pub(super) struct Schema {
    pub entities: Vec<Layout>,
    pub commands: Vec<Layout>,
    pub events: Vec<Layout>,
    pub player: u8,
    pub descriptor: Message,
    // B101, B123, B125. Server dependencies stay out of the public descriptor.
    pub modules: Vec<String>,
}

impl Schema {
    pub fn parse(source: &str, settings: &mut Settings) -> Result<Self> {
        let def: Definition = toml::from_str(source).context("world.toml 형식 오류")?;
        let limits = def.world;
        settings.tick_rate = settings.tick_rate.min(limits.tick_rate.unwrap_or(u32::MAX));
        settings.max_players = settings
            .max_players
            .min(limits.max_players.unwrap_or(usize::MAX));
        settings.max_entities = settings
            .max_entities
            .min(limits.max_entities.unwrap_or(usize::MAX));
        ensure!(
            settings.tick_rate > 0 && settings.max_players > 0 && settings.max_entities > 0,
            "world.toml: 실행 한도는 양수여야 합니다"
        );
        ensure!(
            limits.modules.len() <= 4,
            "world.toml: Lua 모듈은 최대 4개입니다"
        );
        let mut names = BTreeSet::new();
        for name in &limits.modules {
            ensure!(
                label(name)
                    && name != "world"
                    && name
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
                    && names.insert(name),
                "world.toml: Lua 모듈 이름 오류 {name}"
            );
        }
        let mut entities = Layout::compile(def.entity, true)?;
        let player =
            index(&entities, "player").context("world.toml: entity.player가 필요합니다")?;
        let mut seen = BTreeSet::new();
        for name in limits.persistent {
            let i = index(&entities, &name)
                .with_context(|| format!("world.toml: 알 수 없는 저장 대상 {name}"))?;
            ensure!(
                i != player && seen.insert(i),
                "world.toml: 저장 대상 오류 {name}"
            );
            entities[i as usize].persistent = true;
        }
        let commands = Layout::compile(def.command, false)?;
        let events = Layout::compile(def.event, false)?;
        let mut descriptor = serde_json::json!({
            "type": "schema", "version": 2, "tick_rate": settings.tick_rate,
            "entities": entities, "commands": commands, "events": events
        });
        if commands
            .iter()
            .chain(&events)
            .any(|layout| layout.text.is_some())
        {
            descriptor["text_limit"] = TEXT_LIMIT.into();
        }
        let descriptor = Message::Text(descriptor.to_string().into());
        Ok(Self {
            entities,
            commands,
            events,
            player,
            descriptor,
            modules: limits.modules,
        })
    }

    // Only the socket identifies the actor. The payload cannot select a sender.
    pub fn command(&self, msg: Message) -> Option<Bytes> {
        let Message::Binary(data) = msg else {
            return None;
        };
        let (&code, body) = data.split_first()?;
        self.commands
            .get(code as usize)?
            .valid(body)
            .then_some(data)
    }
}
