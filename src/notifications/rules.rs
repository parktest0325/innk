//! B152. Each rule is an intersection. A channel subscribes to their union.
use super::Channel;
use crate::{activity::Activity, storage::Visit};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

pub(super) const MAX_RULES: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Event {
    Any,
    Article,
    Read,
    ProtectedRead,
    PublicRead,
    PrivateRead,
    ProtectedView,
    PasswordRead,
    SharedRead,
    PasswordFailed,
    PageView,
}

impl Event {
    fn includes(self, a: Activity) -> bool {
        match self {
            Self::Any => true,
            Self::Article => a != Activity::PageView,
            Self::Read => a.body(),
            Self::ProtectedRead => a.body() && a.protected(),
            Self::PublicRead => a == Activity::PublicRead,
            Self::PrivateRead => a == Activity::PrivateRead,
            Self::ProtectedView => a == Activity::ProtectedView,
            Self::PasswordRead => a == Activity::PasswordRead,
            Self::SharedRead => a == Activity::SharedRead,
            Self::PasswordFailed => a == Activity::PasswordFailed,
            Self::PageView => a == Activity::PageView,
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Scope {
    #[default]
    Any,
    Public,
    Private,
    Protected,
    Unprotected,
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Source {
    #[default]
    Any,
    Inn,
    NotInn,
    External,
    Internal,
    Withheld,
    Direct,
    Missing,
    Invalid,
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Client {
    #[default]
    Any,
    NoBots,
    Browser,
    Bot,
    Other,
    Unknown,
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Rule {
    when: Event,
    #[serde(default)]
    scope: Scope,
    #[serde(default)]
    source: Source,
    #[serde(default)]
    client: Client,
    #[serde(default)]
    path: String,
}

impl Rule {
    fn simple(when: Event) -> Self {
        Self {
            when,
            scope: Scope::Any,
            source: Source::Any,
            client: Client::Any,
            path: String::new(),
        }
    }

    fn accepts(&self, a: Activity, private: bool) -> bool {
        self.when.includes(a)
            && match self.scope {
                Scope::Any => true,
                Scope::Private => a != Activity::PageView && private,
                Scope::Public => a != Activity::PageView && !private,
                Scope::Protected => a.protected(),
                Scope::Unprotected => a != Activity::PageView && !a.protected(),
            }
    }

    pub fn possible(&self, a: Activity) -> bool {
        match a {
            Activity::PrivateRead => self.accepts(a, true),
            Activity::ProtectedView | Activity::PasswordRead | Activity::PasswordFailed => {
                self.accepts(a, false) || self.accepts(a, true)
            }
            _ => self.accepts(a, false),
        }
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            Activity::ALL.iter().any(|&a| self.possible(a)),
            "활동과 공개 범위를 동시에 만족하는 글이 없습니다."
        );
        ensure!(
            self.path.is_empty()
                || (self.path.starts_with('/')
                    && !self.path.starts_with("//")
                    && self.path.len() <= 1024
                    && !self
                        .path
                        .chars()
                        .any(|c| c.is_control() || matches!(c, '?' | '#' | '\\'))),
            "경로는 /로 시작하고 쿼리나 조각을 제외한 1,024바이트 이내의 값이어야 합니다."
        );
        Ok(())
    }

    pub fn matches(&self, v: &Visit) -> bool {
        self.accepts(v.activity, v.private)
            && match self.source {
                Source::Any => true,
                Source::Inn => v.source == "inn",
                Source::NotInn => v.source != "inn",
                Source::External => v.source == "external",
                Source::Internal => v.source == "internal",
                Source::Withheld => v.source == "withheld",
                Source::Direct => v.source == "direct",
                Source::Missing => v.source == "missing",
                Source::Invalid => v.source == "invalid",
            }
            && match self.client {
                Client::Any => true,
                Client::NoBots => v.client.key() != "bot",
                Client::Bot => v.client.key() == "bot",
                Client::Browser => v.client.key() == "browser",
                Client::Other => v.client.key() == "other",
                Client::Unknown => v.client.key() == "unknown",
            }
            && (self.path.is_empty()
                || v.path.starts_with(&self.path)
                || percent_encoding::percent_decode_str(&v.path)
                    .decode_utf8_lossy()
                    .starts_with(&self.path))
    }

    // The example uses a compatible visibility, source and client. A preview
    // never includes real request data, even for a rule scoped to a single post.
    pub fn example(&self, a: Activity) -> (bool, &'static str, &'static str) {
        let source = match self.source {
            Source::Inn => "inn",
            Source::Internal => "internal",
            Source::Withheld => "withheld",
            Source::Direct => "direct",
            Source::Missing => "missing",
            Source::Invalid => "invalid",
            _ => "external",
        };
        let client = match self.client {
            Client::Bot => "bot",
            Client::Other => "other",
            Client::Unknown => "unknown",
            _ => "browser",
        };
        (
            a == Activity::PrivateRead || self.scope == Scope::Private,
            source,
            client,
        )
    }
}

impl Channel {
    pub(super) fn subscriptions(&self) -> Vec<Rule> {
        if self.rules.is_empty() {
            self.events.iter().copied().map(Rule::simple).collect()
        } else {
            self.rules.clone()
        }
    }

    pub(super) fn validate_rules(&self) -> Result<()> {
        ensure!(
            self.events.is_empty() != self.rules.is_empty(),
            "이벤트 목록 또는 알림 규칙 중 한 가지를 설정하세요."
        );
        let rules = self.subscriptions();
        ensure!(
            rules.len() <= MAX_RULES,
            "알림 규칙은 채널당 최대 8개입니다."
        );
        for (n, rule) in rules.iter().enumerate() {
            rule.validate()?;
            ensure!(!rules[..n].contains(rule), "중복된 알림 규칙을 확인하세요.");
        }
        Ok(())
    }
}
