//! B151. Interpolate a fixed set of values once. Never interpret a title as a template.
use super::{Channel, Rule};
use crate::activity::Activity;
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
    pub activity: Activity,
    pub private: bool,
    pub source: &'static str,
    pub client: &'static str,
    pub time: DateTime<Utc>,
    pub id: Option<Uuid>,
    pub title: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Fields<'a> {
    pub event: &'static str,
    pub event_key: &'static str,
    pub activity: &'static str,
    pub access: &'static str,
    pub visibility: &'static str,
    pub source: &'static str,
    pub client: &'static str,
    pub site: &'a str,
    pub time: String,
    pub post_id: String,
    pub title: &'a str,
}

impl<'a> Fields<'a> {
    pub fn from_read(site: &'a str, read: &'a Read) -> Self {
        let mut fields = Self::base(site, read.activity);
        fields.context(read.activity, read.private, read.source, read.client);
        fields.time = read.time.format("%Y-%m-%d %H:%M:%S UTC").to_string();
        fields.post_id = read.id.map(|id| id.to_string()).unwrap_or_default();
        fields.title = read.title.as_deref().unwrap_or_default();
        fields
    }

    fn context(&mut self, activity: Activity, private: bool, source: &str, client: &str) {
        self.visibility = if activity == Activity::PageView {
            "일반 페이지"
        } else if private {
            "비공개"
        } else {
            "공개"
        };
        self.source = match source {
            "inn" => "INN",
            "internal" => "사이트 내부",
            "external" => "외부 사이트",
            "withheld" => "외부 이동 · 주소 미전달",
            "invalid" => "유효하지 않은 출처",
            "direct" => "직접 실행 추정",
            _ => "출처 미상",
        };
        self.client = match client {
            "bot" => "자동화 추정",
            "browser" => "브라우저",
            "other" => "기타",
            _ => "미확인",
        };
    }

    fn base(site: &'a str, activity: Activity) -> Self {
        let (event, access) = match activity {
            Activity::PasswordRead => ("보호 글 열람", "비밀번호"),
            Activity::SharedRead => ("보호 글 열람", "공유 권한"),
            Activity::PrivateRead => ("비공개 글 열람", "직접 주소"),
            Activity::PublicRead => ("일반 글 열람", "일반 열람"),
            Activity::ProtectedView => ("보호 글 접근", "잠금 화면"),
            Activity::PasswordFailed => ("비밀번호 실패", "인증 거절"),
            Activity::PageView => ("페이지 방문", "일반 페이지"),
        };
        Self {
            event,
            access,
            site,
            activity: activity.key(),
            // B151. Existing webhook consumers still receive protected_read for either grant.
            event_key: if activity.protected() && activity.body() {
                "protected_read"
            } else {
                activity.key()
            },
            source: "",
            client: "",
            visibility: "",
            time: String::new(),
            post_id: String::new(),
            title: "",
        }
    }

    pub fn sample(site: &'a str, activity: Activity, rule: Option<&Rule>) -> Self {
        let mut fields = Self::base(site, activity);
        fields.time = "2026-01-02 03:04:05 UTC".to_owned();
        if activity != Activity::PageView {
            fields.post_id = "00000000-0000-4000-8000-000000000001".to_owned();
            fields.title = "예시 글 \"서버 운영 기록\"";
        }
        let (private, source, client) = rule.map(|r| r.example(activity)).unwrap_or((
            activity == Activity::PrivateRead,
            "external",
            "browser",
        ));
        fields.context(activity, private, source, client);
        fields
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
                "event_key" => self.event_key,
                "activity" => self.activity,
                "visibility" => self.visibility,
                "source" => self.source,
                "client" => self.client,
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
