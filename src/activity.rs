//! B152–B154. A rendered response has exactly one activity. The same facts feed
//! the private log and channel rules, even when persistent analytics are off.
use axum::http::{HeaderMap, HeaderValue, header};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Activity {
    PageView,
    PublicRead,
    PrivateRead,
    ProtectedView,
    #[serde(alias = "protected_read")]
    PasswordRead,
    SharedRead,
    PasswordFailed,
}

impl Activity {
    pub const ALL: [Self; 7] = [
        Self::PageView,
        Self::PublicRead,
        Self::PrivateRead,
        Self::ProtectedView,
        Self::PasswordRead,
        Self::SharedRead,
        Self::PasswordFailed,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::PageView => "page_view",
            Self::PublicRead => "public_read",
            Self::PrivateRead => "private_read",
            Self::ProtectedView => "protected_view",
            Self::PasswordRead => "password_read",
            Self::SharedRead => "shared_read",
            Self::PasswordFailed => "password_failed",
        }
    }

    // The original CHECK constraint describes the displayed page. Activity
    // distinguishes the rejected password form from the initial lock screen.
    pub fn kind(self) -> &'static str {
        match self {
            Self::PageView => "page",
            Self::PublicRead | Self::PrivateRead => "post",
            Self::ProtectedView | Self::PasswordFailed => "locked",
            Self::PasswordRead | Self::SharedRead => "unlock",
        }
    }

    pub fn protected(self) -> bool {
        matches!(
            self,
            Self::ProtectedView | Self::PasswordFailed | Self::PasswordRead | Self::SharedRead
        )
    }

    pub fn body(self) -> bool {
        matches!(
            self,
            Self::PublicRead | Self::PrivateRead | Self::PasswordRead | Self::SharedRead
        )
    }
}

// B157. Store the same classification used by notification filters.
mod agent;
pub use agent::{Client, MAX_AGENT_BYTES, UserAgentLog, client};

mod referrer;
pub use referrer::ReferrerLog;

pub struct Referral {
    raw: Option<HeaderValue>,
    invalid: bool,
    relation: &'static str,
}

impl Referral {
    pub fn capture(headers: &HeaderMap) -> Self {
        let mut values = headers.get_all(header::REFERER).iter();
        let first = values.next();
        let invalid = first.is_some_and(|v| v.as_bytes().len() > referrer::MAX_BYTES)
            || values.next().is_some();
        let relation = match headers.get("sec-fetch-site").map(|v| v.as_bytes()) {
            Some(b"same-origin") => "internal",
            Some(b"cross-site" | b"same-site") => "withheld",
            Some(b"none") => "direct",
            _ => "missing",
        };
        Self {
            raw: first.filter(|_| !invalid).cloned(),
            invalid,
            relation,
        }
    }

    // B147, B159. Only the last field is eligible for the private detail log.
    pub fn classify(
        self,
        base: &str,
        inn: bool,
        mode: ReferrerLog,
    ) -> (&'static str, String, Option<String>) {
        if inn {
            return ("inn", "inn".into(), None);
        }
        if let Some(raw) = self.raw.as_ref().and_then(|v| v.to_str().ok())
            && raw.split_once("://").is_some_and(|(scheme, _)| {
                scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
            })
            && let Ok(url) = url::Url::parse(raw)
            && url.username().is_empty()
            && url.password().is_none()
            && url.host_str().is_some_and(|name| name.len() <= 253)
        {
            let origin = url.origin().ascii_serialization();
            if origin != base {
                return ("external", origin, mode.recorded(url));
            }
            return ("internal", "internal".into(), None);
        }
        if self.relation == "internal" {
            ("internal", "internal".into(), None)
        } else if self.invalid || self.raw.is_some() {
            ("invalid", "direct".into(), None)
        } else {
            (self.relation, "direct".into(), None)
        }
    }
}
