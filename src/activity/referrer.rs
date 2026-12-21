//! B159. Optional external Referer detail, kept separate from the origin used by B147.
use percent_encoding::percent_decode_str;
use url::Url;

pub(super) const MAX_BYTES: usize = 4096;

#[derive(Clone, Copy, Default, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReferrerLog {
    #[default]
    Origin,
    Path,
    Full,
}

impl ReferrerLog {
    pub(super) fn recorded(self, mut url: Url) -> Option<String> {
        match self {
            Self::Origin => return None,
            Self::Path => url.set_query(None),
            Self::Full => {
                if let Some(query) = url.query()
                    && let Some(clean) = mask_query(query)
                {
                    url.set_query(Some(&clean));
                }
            }
        }
        url.set_fragment(None);
        (url.as_str().len() <= MAX_BYTES).then(|| url.into())
    }
}

// Preserve the original encoding, order and duplicate parameters of ordinary links.
// A denylist cannot cover application-specific secrets, so retaining queries is opt-in.
fn mask_query(query: &str) -> Option<String> {
    let mut clean = String::new();
    let mut offset = 0;
    let mut copied = 0;
    for pair in query.split(['&', ';']) {
        let end = offset + pair.len();
        if let Some((name, value)) = pair.split_once('=')
            && !value.is_empty()
            && (sensitive(name) || nested_secret(value))
        {
            clean.push_str(&query[copied..offset + name.len() + 1]);
            clean.push_str("***");
            copied = end;
        }
        offset = end + 1;
    }
    if copied == 0 {
        return None;
    }
    clean.push_str(&query[copied..]);
    Some(clean)
}

// A redirect target can carry its own query. Mask the whole outer value
// instead of changing a URL inside it or recursively decoding arbitrary input.
fn nested_secret(value: &str) -> bool {
    if !value.contains(['%', '=']) {
        return false;
    }
    let decoded = percent_decode_str(value).decode_utf8_lossy();
    decoded
        .split(['?', '&', ';', '#'])
        .filter_map(|part| part.split_once('='))
        .any(|(key, _)| sensitive(key))
}

fn sensitive(name: &str) -> bool {
    let key = percent_decode_str(name)
        .decode_utf8_lossy()
        .to_ascii_lowercase();
    key.split(|c: char| !c.is_ascii_alphanumeric()).any(|part| {
        matches!(
            part,
            "pw" | "pwd"
                | "pass"
                | "passwd"
                | "password"
                | "auth"
                | "authorization"
                | "bearer"
                | "credential"
                | "token"
                | "secret"
                | "key"
                | "apikey"
                | "signature"
                | "sig"
                | "jwt"
                | "code"
                | "state"
                | "session"
                | "sessionid"
                | "jsessionid"
                | "samlresponse"
                | "samlrequest"
                | "sid"
        ) || part.ends_with("token")
            || part.ends_with("password")
            || part.ends_with("secret")
    })
}
