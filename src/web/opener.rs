//! B153. Tag one browser visit initiated by an authenticated INN workspace.
//! These short-lived values are analytics-only. They never enter the login,
//! password, image or share authorization paths.
use super::{
    App, HeaderValue, IntoResponse, Method, Path, Redirect, Response, State, StatusCode, header,
};
use crate::{activity::Activity, owner};
use axum::{Json, http::HeaderMap};
use serde::Deserialize;
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};
use uuid::Uuid;

const COOKIE: &str = "innk_visit";
const MAX_PENDING: usize = 128;

#[derive(Default)]
pub(super) struct Openings(Mutex<HashMap<Uuid, Opening>>);

#[derive(PartialEq, Eq)]
enum Phase {
    Ticket,
    FirstPage,
    Password,
}

struct Opening {
    phase: Phase,
    path: String,
    expires: Instant,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Open {
    OpenPage { path: String },
}

fn valid_path(path: &str, sections: &crate::sections::Sections) -> bool {
    if path == "/" {
        return true;
    }
    if !path
        .strip_prefix('/')
        .is_some_and(|rest| sections.is_content_route(rest))
        || path.len() > 4096
        || !path.ends_with('/')
        || path.contains("//")
        || path.contains("%2F")
        || path.contains("%2f")
        || !path
            .bytes()
            .all(|b| b.is_ascii_graphic() && !matches!(b, b'\\' | b'?' | b'#' | b';'))
    {
        return false;
    }
    let Ok(decoded) = percent_encoding::percent_decode_str(path).decode_utf8() else {
        return false;
    };
    !decoded.contains('\\')
        && !decoded.chars().any(char::is_control)
        && !decoded.split('/').any(|s| matches!(s, "." | ".."))
        && url::Url::parse(&format!("https://example.org{path}")).is_ok_and(|u| u.path() == path)
}

// Management POST can only consume a one-use file next to this site's config.
pub(super) async fn issue(State(blog): App, Path(id): Path<Uuid>) -> Response {
    let site = blog.clone();
    let result =
        tokio::task::spawn_blocking(move || owner::take::<Open>(&site.config, id, "visit")).await;
    let Ok(Ok(Open::OpenPage { path })) = result else {
        return StatusCode::FORBIDDEN.into_response();
    };
    if !valid_path(&path, &blog.config.sections) {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    }
    let now = Instant::now();
    let mut entries = blog.openings.0.lock().unwrap_or_else(|e| e.into_inner());
    entries.retain(|_, v| v.expires > now);
    if entries.len() >= MAX_PENDING {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let ticket = Uuid::new_v4();
    entries.insert(
        ticket,
        Opening {
            phase: Phase::Ticket,
            path,
            expires: now + Duration::from_secs(90),
        },
    );
    Json(serde_json::json!({"ticket":ticket})).into_response()
}

fn set_cookie(headers: &mut HeaderMap, value: &str, path: &str, age: u32, secure: bool) {
    let secure = if secure { "; Secure" } else { "" };
    if let Ok(value) = HeaderValue::from_str(&format!(
        "{COOKIE}={value}; Path={path}; Max-Age={age}; HttpOnly; SameSite=Lax{secure}"
    )) {
        headers.append(header::SET_COOKIE, value);
    }
}

// Neither the marker nor an arbitrary return address survives in the destination URL.
pub(super) async fn activate(State(blog): App, Path(id): Path<Uuid>, method: Method) -> Response {
    let mut entries = blog.openings.0.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    if method != Method::GET
        || !entries
            .get(&id)
            .is_some_and(|x| x.phase == Phase::Ticket && x.expires > now)
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Some(mut item) = entries.remove(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut response = Redirect::to(&item.path).into_response();
    let receipt = Uuid::new_v4();
    set_cookie(
        response.headers_mut(),
        &receipt.to_string(),
        &item.path,
        300,
        blog.config.base_url.starts_with("https://"),
    );
    response.headers_mut().insert(
        "x-robots-tag",
        HeaderValue::from_static("noindex, nofollow"),
    );
    item.phase = Phase::FirstPage;
    item.expires = now + Duration::from_secs(300);
    entries.insert(receipt, item);
    response
}

impl Openings {
    pub(super) fn receipt(&self, headers: &HeaderMap, path: &str) -> Option<Uuid> {
        for cookie in headers.get_all(header::COOKIE) {
            let Ok(text) = cookie.to_str() else { continue };
            for value in text
                .split(';')
                .filter_map(|v| v.trim().strip_prefix("innk_visit="))
            {
                if let Ok(id) = Uuid::parse_str(value)
                    && self
                        .0
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .get(&id)
                        .is_some_and(|entry| entry.path == path && entry.phase != Phase::Ticket)
                {
                    return Some(id);
                }
            }
        }
        None
    }

    // Carry the attribution through the password form (including retries) only.
    // A reload, unrelated navigation or subsequent direct visit cannot reuse it.
    pub(super) fn finish(
        &self,
        id: Uuid,
        activity: Option<Activity>,
        get: bool,
        secure: bool,
        response: &mut Response,
    ) -> bool {
        let mut entries = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let Some(item) = entries.get_mut(&id) else {
            return false;
        };
        let valid = item.expires > Instant::now()
            && activity.is_some()
            && match item.phase {
                Phase::Ticket => return false,
                Phase::FirstPage => get,
                Phase::Password => {
                    !get && matches!(
                        activity,
                        Some(Activity::PasswordRead | Activity::PasswordFailed)
                    )
                }
            };
        if valid
            && matches!(
                activity,
                Some(Activity::ProtectedView | Activity::PasswordFailed)
            )
        {
            item.phase = Phase::Password;
        } else {
            set_cookie(response.headers_mut(), "", &item.path, 0, secure);
            entries.remove(&id);
        }
        valid
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderMap;

    #[test]
    fn b153_marker_is_not_a_login_and_expires_without_a_timer() {
        let openings = Openings::default();
        let path = "/blog/notes/";
        let id = Uuid::new_v4();
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!("a=b; innk_visit={id}")).unwrap(),
        );
        let insert = |phase, expires| {
            openings.0.lock().unwrap().insert(
                id,
                Opening {
                    phase,
                    expires,
                    path: path.into(),
                },
            );
        };
        let later = Instant::now() + Duration::from_secs(45);
        insert(Phase::Ticket, later);
        assert!(openings.receipt(&headers, path).is_none());
        insert(Phase::FirstPage, Instant::now() - Duration::from_secs(1));
        assert!(openings.receipt(&headers, "/blog/").is_none());
        let mut response = StatusCode::OK.into_response();
        assert!(!openings.finish(id, Some(Activity::PrivateRead), true, true, &mut response));
        assert!(
            response.headers()[header::SET_COOKIE]
                .to_str()
                .unwrap()
                .contains("Max-Age=0")
        );
        assert!(openings.0.lock().unwrap().is_empty());
        insert(Phase::FirstPage, later);
        assert!(!openings.finish(id, Some(Activity::PasswordRead), false, true, &mut response));
        insert(Phase::Password, later);
        assert!(!openings.finish(id, Some(Activity::ProtectedView), true, true, &mut response));
        assert!(openings.0.lock().unwrap().is_empty());
        // B156. A view from INN may target only a declared site menu.
        let sections: crate::sections::Sections =
            serde_json::from_str(r#"[{"id":"lab","label":"연구"}]"#).unwrap();
        assert!(valid_path("/lab/notes/", &sections));
        assert!(!valid_path("/lab-old/notes/", &sections));
        assert!(!valid_path("/projects/tool/", &sections));
        for invalid in [
            "/blog/a/%2Fb/",
            "/blog/%2e./",
            "/blog/a\nb/",
            "/blog/x%0d/",
            "//example.org/",
        ] {
            assert!(!valid_path(invalid, &Default::default()));
        }
    }
}
