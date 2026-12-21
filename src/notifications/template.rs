//! B151. Interpolate a fixed set of values once. Never interpret a title as a template.
use super::{Channel, Event};
use anyhow::{Result, bail, ensure};
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{Value, json};
use uuid::Uuid;

pub(super) const DEFAULT_MESSAGE: &str =
    "{{event}} · {{access}}\n{{site}}\n{{time}}\n{{post_id}}\n{{title}}";
pub(super) const DEFAULT_BODY: &str =
    "{\n  \"event\": \"{{event_key}}\",\n  \"message\": \"{{message}}\"\n}";

pub(super) struct Read {
    pub event: Event,
    pub shared: bool,
    pub time: DateTime<Utc>,
    pub id: Option<Uuid>,
    pub title: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Fields<'a> {
    pub event: &'static str,
    pub event_key: Event,
    pub access: &'static str,
    pub site: &'a str,
    pub time: String,
    pub post_id: String,
    pub title: &'a str,
}

impl<'a> Fields<'a> {
    pub fn from_read(site: &'a str, read: &'a Read) -> Self {
        let (event, access) = match (read.event, read.shared) {
            (Event::ProtectedRead, true) => ("보호 글 열람", "공유 권한"),
            (Event::ProtectedRead, false) => ("보호 글 열람", "비밀번호"),
            (Event::PrivateRead, _) => ("비공개 글 열람", "직접 주소"),
        };
        Self {
            event,
            event_key: read.event,
            access,
            site,
            time: read.time.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
            post_id: read.id.map(|id| id.to_string()).unwrap_or_default(),
            title: read.title.as_deref().unwrap_or_default(),
        }
    }

    pub fn sample(site: &'a str, event: Event) -> Self {
        Self {
            time: "2026-01-02 03:04:05 UTC".to_owned(),
            post_id: "00000000-0000-4000-8000-000000000001".to_owned(),
            title: "예시 글 \"서버 운영 기록\"",
            site,
            event_key: event,
            event: match event {
                Event::ProtectedRead => "보호 글 열람",
                Event::PrivateRead => "비공개 글 열람",
            },
            access: match event {
                Event::ProtectedRead => "비밀번호",
                Event::PrivateRead => "직접 주소",
            },
        }
    }

    fn render(&self, mut input: &str, title: bool, message: Option<&str>) -> Result<String> {
        let mut out = String::with_capacity(input.len());
        while let Some((prefix, rest)) = input.split_once("{{") {
            let Some((key, tail)) = rest.split_once("}}") else {
                bail!("닫히지 않은 메시지 변수가 있습니다.")
            };
            ensure!(!prefix.contains("}}"), "메시지 변수의 중괄호를 확인하세요.");
            let value = match key.trim() {
                "event" => self.event,
                "event_key" => self.event_key.key(),
                "site" => self.site,
                "access" => self.access,
                "time" => &self.time,
                "post_id" => &self.post_id,
                "title" => {
                    if title {
                        self.title
                    } else {
                        ""
                    }
                }
                "message" if message.is_some() => message.unwrap_or_default(),
                _ => bail!(
                    "지원하지 않는 메시지 변수입니다. message는 웹훅 본문에만 쓸 수 있습니다."
                ),
            };
            out.push_str(prefix);
            out.push_str(value);
            ensure!(out.len() <= 65536, "메시지 변수의 반복 횟수를 줄여 주세요.");
            input = tail;
        }
        ensure!(!input.contains("}}"), "메시지 변수의 중괄호를 확인하세요.");
        out.push_str(input);
        Ok(out)
    }

    pub fn body(&self, channel: &Channel, template: Option<&Value>) -> Result<Value> {
        let rendered = self.render(&channel.message, channel.include_title, None)?;
        let text = rendered.trim();
        ensure!(
            !text.is_empty() && text.chars().count() <= 4096,
            "치환한 메시지는 1~4,096자여야 합니다."
        );
        if let Some(json) = template {
            let mut value = json.clone();
            let mut budget = 65536usize;
            self.insert(&mut value, channel.include_title, text, 0, &mut budget)?;
            ensure!(
                serde_json::to_vec(&value)?.len() <= 65536,
                "웹훅 본문이 64 KiB를 초과합니다."
            );
            Ok(value)
        } else {
            Ok(json!({"text":text, "link_preview_options":{"is_disabled":true}}))
        }
    }

    fn insert(
        &self,
        value: &mut Value,
        title: bool,
        text: &str,
        depth: u8,
        budget: &mut usize,
    ) -> Result<()> {
        ensure!(depth <= 16, "웹훅 JSON은 16단계까지만 지원합니다.");
        match value {
            Value::String(s) => {
                *s = self.render(s, title, Some(text))?;
                ensure!(s.len() <= *budget, "웹훅 본문이 64 KiB를 초과합니다.");
                *budget -= s.len();
            }
            Value::Object(obj) => {
                for (key, item) in obj {
                    ensure!(
                        !key.contains("{{") && !key.contains("}}"),
                        "웹훅 변수는 JSON 값에만 쓸 수 있습니다."
                    );
                    self.insert(item, title, text, depth + 1, budget)?;
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.insert(item, title, text, depth + 1, budget)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

pub(super) fn parse_json(input: &str) -> Result<Value> {
    ensure!(input.len() <= 16384, "웹훅 양식은 16 KiB 이하여야 합니다.");
    let body: Value = serde_json::from_str(input)
        .map_err(|_| anyhow::anyhow!("웹훅 본문의 JSON 형식을 확인하세요."))?;
    ensure!(
        body.as_object().is_some_and(|o| !o.is_empty()),
        "웹훅 본문은 비어 있지 않은 JSON 객체여야 합니다."
    );
    Ok(body)
}
