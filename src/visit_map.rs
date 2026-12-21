//! B75. Only the server asks for its own outward-facing IP. MMDB lookup stays local.
use crate::storage::Store;
use std::{net::IpAddr, sync::Arc, time::Duration};

const IP_SERVICE: &str = "https://api64.ipify.org";

async fn external_ip(url: &str) -> Option<IpAddr> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?;
    let mut response = client.get(url).send().await.ok()?;
    if response.status() != reqwest::StatusCode::OK {
        return None;
    }
    let mut body = Vec::new();
    while let Some(part) = response.chunk().await.ok()? {
        if body.len() + part.len() > 64 {
            return None;
        }
        body.extend_from_slice(&part);
    }
    std::str::from_utf8(&body).ok()?.trim().parse().ok()
}

// No visitor data, request thread, or page load depends on this lookup.
pub fn start(store: &Arc<Store>) {
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return;
    };
    let weak = Arc::downgrade(store);
    runtime.spawn(async move {
        while weak.strong_count() != 0 {
            let ip = external_ip(IP_SERVICE).await;
            // B146. A temporary IP service outage must not erase the last known destination.
            let saved = if let Some(ip) = ip {
                let Some(store) = weak.upgrade() else { break };
                matches!(
                    tokio::task::spawn_blocking(move || store.set_destination(Some(ip))).await,
                    Ok(Ok(true))
                )
            } else {
                false
            };
            let delay = if saved {
                6 * 3600
            } else {
                eprintln!("방문 지도에서 서버 위치를 추정할 수 없습니다. 15분 후 다시 확인합니다.");
                15 * 60
            };
            tokio::time::sleep(Duration::from_secs(delay)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, routing::get};

    #[tokio::test]
    async fn b75_lookup_accepts_only_a_single_bounded_address() {
        let server = Router::new()
            .route("/", get(|| async { "2001:db8::1\n" }))
            .route("/bad", get(|| async { "127.0.0.1 127.0.0.2" }))
            .route("/long", get(|| async { " ".repeat(65) + "127.0.0.1" }))
            .route(
                "/redirect",
                get(|| async { axum::response::Redirect::temporary("/") }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });
        assert_eq!(
            external_ip(&base).await.unwrap(),
            "2001:db8::1".parse::<IpAddr>().unwrap()
        );
        for path in ["bad", "long", "missing", "redirect"] {
            assert!(external_ip(&format!("{base}/{path}")).await.is_none());
        }
        task.abort();
    }
}
