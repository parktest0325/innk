//! B154, B157. An automation marker is a hint supplied by the caller, not
//! an authenticated identity. Only constants from these rules can reach SQLite.
use aho_corasick::AhoCorasick;
use axum::http::HeaderValue;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Client {
    #[default]
    Unknown,
    Browser,
    Other,
    Automated {
        name: Option<&'static str>,
        marker: &'static str,
    },
}

impl Client {
    pub fn key(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Browser => "browser",
            Self::Other => "other",
            Self::Automated { .. } => "bot",
        }
    }
}

// The first matching rule wins, irrespective of the order of tokens in the
// header. E.g. a Lighthouse run can also mention Chrome and HeadlessChrome.
const NAMED: &[(&str, &str)] = &[
    ("Googlebot-Image", "Googlebot-Image"),
    ("Googlebot-Video", "Googlebot-Video"),
    ("Googlebot-News", "Googlebot-News"),
    ("Googlebot", "Googlebot"),
    ("Google-InspectionTool", "Google-InspectionTool"),
    ("GoogleOther", "GoogleOther"),
    ("AdsBot-Google", "AdsBot-Google"),
    ("Mediapartners-Google", "Mediapartners-Google"),
    ("Bingbot", "Bingbot"),
    ("BingPreview", "BingPreview"),
    ("Yeti/", "Yeti"),
    ("Yeti;", "Yeti"),
    ("Daum/", "Daum"),
    ("Slurp", "Slurp"),
    ("Baiduspider", "Baiduspider"),
    ("DuckDuckBot", "DuckDuckBot"),
    ("YandexBot", "YandexBot"),
    ("Bytespider", "Bytespider"),
    ("AhrefsBot", "AhrefsBot"),
    ("SemrushBot", "SemrushBot"),
    ("MJ12bot", "MJ12bot"),
    ("CCBot", "CCBot"),
    ("GPTBot", "GPTBot"),
    ("ChatGPT-User", "ChatGPT-User"),
    ("OAI-SearchBot", "OAI-SearchBot"),
    ("ClaudeBot", "ClaudeBot"),
    ("Claude-User", "Claude-User"),
    ("Claude-SearchBot", "Claude-SearchBot"),
    ("PerplexityBot", "PerplexityBot"),
    ("Perplexity-User", "Perplexity-User"),
    ("kakaotalk-scrap", "카카오톡 미리보기"),
    ("facebookexternalhit", "Facebook 미리보기"),
    ("Slackbot-LinkExpanding", "Slack 미리보기"),
    ("Slackbot", "Slackbot"),
    ("TelegramBot", "TelegramBot"),
    ("Discordbot", "Discordbot"),
    ("Twitterbot", "Twitterbot"),
    ("LinkedInBot", "LinkedInBot"),
    ("Embedly", "Embedly"),
    ("Lighthouse", "Lighthouse"),
    ("HeadlessChrome", "HeadlessChrome"),
    ("python-requests/", "Python Requests"),
    ("Python-urllib/", "Python urllib"),
    ("Go-http-client/", "Go HTTP Client"),
    ("libcurl/", "libcurl"),
    ("curl/", "curl"),
    ("Wget/", "Wget"),
    ("Apache-HttpClient/", "Apache HttpClient"),
];

// Retain B154's generic signals even if the product is unknown. Never
// extract a prefix, a version, a URL or a free-form product from the header.
const GENERIC: &[&str] = &[
    "bot/",
    "bot ",
    "bot;",
    "crawler",
    "spider",
    "preview/",
    "httpclient/",
];
const BROWSERS: &[&str] = &[
    "Mozilla/", "Chrome/", "Firefox/", "Safari/", "Edg/", "Opera/",
];

// One shared, case-insensitive search. The common browser path neither
// allocates a lowercase copy nor scans the whole string for every rule.
static MATCHER: LazyLock<AhoCorasick> = LazyLock::new(|| {
    AhoCorasick::builder()
        .ascii_case_insensitive(true)
        .build(
            NAMED
                .iter()
                .map(|r| r.0)
                .chain(GENERIC.iter().copied())
                .chain(BROWSERS.iter().copied()),
        )
        .expect("valid static client signatures")
});

pub fn client(value: Option<&HeaderValue>) -> Client {
    let Some(value) = value.filter(|v| !v.is_empty() && v.as_bytes().len() <= 2048) else {
        return Client::Unknown;
    };
    let Ok(agent) = value.to_str() else {
        return Client::Unknown;
    };
    let bytes = agent.as_bytes();
    let mut best = usize::MAX;
    for hit in MATCHER.find_overlapping_iter(bytes) {
        let i = hit.pattern().as_usize();
        if i >= best {
            continue;
        }
        // "CustomGooglebot/1" still has the generic "bot/" signal. Avoid
        // attributing it to Googlebot merely because the name ends that way.
        if i < NAMED.len()
            && ((hit.start() > 0
                && (bytes[hit.start() - 1].is_ascii_alphanumeric()
                    || matches!(bytes[hit.start() - 1], b'/' | b'.' | b'_')))
                || (bytes[hit.end() - 1].is_ascii_alphanumeric()
                    && bytes.get(hit.end()).is_some_and(u8::is_ascii_alphanumeric)))
        {
            continue;
        }
        best = i;
    }
    if let Some(&(marker, name)) = NAMED.get(best) {
        Client::Automated {
            name: Some(name),
            marker,
        }
    } else if let Some(&marker) = GENERIC.get(best - NAMED.len()) {
        Client::Automated { name: None, marker }
    } else if bytes
        .last_chunk::<3>()
        .is_some_and(|end| end.eq_ignore_ascii_case(b"bot"))
    {
        Client::Automated {
            name: None,
            marker: "bot",
        }
    } else if best != usize::MAX {
        Client::Browser
    } else {
        Client::Other
    }
}

#[cfg(test)]
mod tests;
