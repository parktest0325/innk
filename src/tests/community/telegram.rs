//! B148. The only Telegram endpoint used here is the loopback stub.
use super::*;
use axum::{
    Json,
    http::{StatusCode, Uri},
    routing::post,
};
use serde_json::{Value, json};
use std::time::Duration;

fn settings(dir: &Path, events: &str) -> crate::notifications::Settings {
    configured(dir, events, false)
}

fn configured(dir: &Path, events: &str, include_title: bool) -> crate::notifications::Settings {
    let file = dir.join("bot.toml");
    fs::write(
        &file,
        "bot_token='123456:aBcde_0123456789-zYXwv'\nchat_id='-101'\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    }
    toml::from_str(&format!(
        "events=[{events}]\ninclude_title={include_title}\ncredentials_file='{}'",
        file.display()
    ))
    .unwrap()
}

#[test]
fn b148_no_implicit_delivery_and_no_credentials_in_errors() {
    let root = tempfile::tempdir().unwrap();
    let mut config = Config::load("config.example.toml").unwrap();
    assert!(config.telegram.is_none());
    for raw in [
        "events=['unknown']",
        "events=[]\nbot_token='inline'",
        "events=[]\ntest_server='127.0.0.1:8888'",
    ] {
        assert!(toml::from_str::<crate::notifications::Settings>(raw).is_err());
    }
    let ignored = settings(root.path(), "");
    let subscription = settings(root.path(), "'protected_read', 'private_read'");
    config.telegram = Some(subscription);
    crate::notifications::check(&config).unwrap();
    let file = root.path().join("bot.toml");
    for bad in [
        "bot_token='sensitive-data",
        "bot_token='1:sensitive-data/../../..'\nchat_id='12'",
        "bot_token='123456:sensitive-dataabcdefgh'\nchat_id='@public'",
    ] {
        fs::write(&file, bad).unwrap();
        let message = format!("{:?}", config.check(false).unwrap_err());
        assert!(message.contains("텔레그램"));
        assert!(!message.contains("sensitive-data"));
    }
    fs::remove_file(file).unwrap();
    config.telegram = Some(ignored);
    // An empty B148 subscription needs neither an existing file nor an async runtime.
    crate::notifications::check(&config).unwrap();
    crate::notifications::Notifications::open(&config).unwrap();
}

#[tokio::test]
async fn b148_only_successful_reads_and_telegram_rate_limits() {
    let root = tempfile::tempdir().unwrap();
    let mut cfg = Config::load("config.example.toml").unwrap();
    cfg.content_dir = root.path().join("content");
    cfg.database = Some(root.path().join("visits.sqlite3"));
    cfg.base_url = "https://example.org".into();
    cfg.features.visits = false;
    cfg.management_port = Some(8090);
    cfg.post_password_hash = Some(hash().into());
    for (slug, fields) in [
        ("open", "visibility: public"),
        ("unlisted", "visibility: private"),
        ("draft", "visibility: draft\nprotected: true"),
        (
            "locked",
            "visibility: public\nprotected: true\nid: d4b0dc4e-dcbe-41e2-9d79-4ce0ce0101d5",
        ),
    ] {
        write(
            &cfg.content_dir,
            &format!("{slug}.md"),
            &format!("title: SecretTitle-{slug}\n{fields}"),
            "SecretBody",
        );
    }
    let (tx, mut rx) = tokio::sync::mpsc::channel(8);
    let counter = std::sync::Arc::new(std::sync::atomic::AtomicUsize::default());
    let api = Router::new().route(
        "/{*endpoint}",
        post(move |uri: Uri, Json(payload): Json<Value>| {
            let tx = tx.clone();
            let i = counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            async move {
                tx.send((uri.path().to_owned(), payload)).await.unwrap();
                match i {
                    0 => (
                        StatusCode::TOO_MANY_REQUESTS,
                        Json(json!({"ok":false,"parameters":{"retry_after":1}})),
                    ),
                    _ => (StatusCode::OK, Json(json!({"ok":true}))),
                }
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut subscription = settings(root.path(), "'protected_read'");
    subscription.test_server = Some(listener.local_addr().unwrap());
    cfg.telegram = Some(subscription);
    let worker = tokio::spawn(async move { axum::serve(listener, api).await.unwrap() });
    let (public, admin) = web::routers(
        cfg,
        theme::Theme::load(Path::new("themes/default")).unwrap(),
    )
    .unwrap();
    let path = "/blog/locked/";
    for url in [
        "/",
        "/blog/",
        "/rss.xml",
        "/blog/open/",
        "/blog/unlisted/",
        path,
    ] {
        call(&public, url, None, 200).await;
    }
    call(&public, "/blog/draft/", None, 404).await;
    call(&public, path, Some("password=wrong"), 403).await;
    assert!(rx.is_empty());
    let msg = call(&public, path, Some("password=P%40ssw0rd"), 200).await;
    assert!(msg.contains("SecretBody"));
    let receive = async |rx: &mut tokio::sync::mpsc::Receiver<(String, Value)>| {
        tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .unwrap()
            .unwrap()
    };
    let first = receive(&mut rx).await;
    assert_eq!(first.0, "/bot123456:aBcde_0123456789-zYXwv/sendMessage");
    assert_eq!(first.1["chat_id"], "-101");
    assert_eq!(first.1["link_preview_options"]["is_disabled"], true);
    let text = first.1["text"].as_str().unwrap();
    assert!(text.contains("비밀번호") && text.contains("d4b0dc4e-dcbe-41e2-9d79-4ce0ce0101d5"));
    absent(
        text,
        &[
            "SecretBody",
            "SecretTitle",
            "127.0.0.1",
            "P@ssw0rd",
            path,
            "aBcde_",
        ],
    );
    assert_eq!(receive(&mut rx).await, first);
    let form = "label=Test&days=1&password=P%40ssw0rd";
    let issue = call(&admin, "/shares/", Some(form), 200)
        .await
        .replace("&#x2f;", "/")
        .replace("&#x2F;", "/");
    let token = issue
        .split_once("/_share/#")
        .unwrap()
        .1
        .split('"')
        .next()
        .unwrap();
    let redeem = response_as(
        &public,
        "/_share/",
        Some(&format!("token={token}")),
        303,
        "",
    )
    .await;
    let cookie = redeem.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap();
    let head = Request::builder()
        .method("HEAD")
        .uri(path)
        .header(header::COOKIE, cookie)
        .body(Body::empty())
        .unwrap();
    assert_eq!(public.clone().oneshot(head).await.unwrap().status(), 200);
    assert!(
        as_user(&public, path, None, 200, cookie)
            .await
            .contains("SecretBody")
    );
    let shared = receive(&mut rx).await;
    let text = shared.1["text"].as_str().unwrap();
    assert!(text.contains("공유 권한"));
    absent(text, &[cookie, token, "SecretTitle", "SecretBody", path]);
    // Drop all router senders and wait for the worker to drain any extra deliveries.
    drop(public);
    drop(admin);
    assert!(
        tokio::time::timeout(Duration::from_millis(1250), rx.recv())
            .await
            .is_err()
    );
    worker.abort();
}

#[tokio::test]
async fn b148_private_title_opt_in_slow_api_and_no_forwarding() {
    let root = tempfile::tempdir().unwrap();
    let mut cfg = Config::load("config.example.toml").unwrap();
    cfg.content_dir = root.path().join("content");
    cfg.database = Some(root.path().join("visits.sqlite3"));
    cfg.base_url = "https://example.org".into();
    cfg.features.visits = false;
    for slug in ["first", "second"] {
        write(
            &cfg.content_dir,
            &format!("{slug}.md"),
            &format!("title: Title-{slug}\nvisibility: private"),
            "PrivateBody",
        );
    }
    let release = std::sync::Arc::new(tokio::sync::Notify::new());
    let gate = release.clone();
    let (tx, mut rx) = tokio::sync::mpsc::channel(4);
    let api = Router::new().route(
        "/{*endpoint}",
        post(move |uri: Uri, Json(payload): Json<Value>| {
            let tx = tx.clone();
            let gate = gate.clone();
            async move {
                tx.send((uri.path().to_owned(), payload)).await.unwrap();
                gate.notified().await;
                axum::response::Redirect::temporary("/must-not-forward")
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut subscription = configured(root.path(), "'private_read'", true);
    subscription.test_server = Some(listener.local_addr().unwrap());
    cfg.telegram = Some(subscription);
    let worker = tokio::spawn(async move { axum::serve(listener, api).await.unwrap() });
    let (public, _admin) = web::routers(
        cfg,
        theme::Theme::load(Path::new("themes/default")).unwrap(),
    )
    .unwrap();
    for slug in ["first", "second"] {
        let path = format!("/blog/{slug}/");
        // The API cannot respond until the article body has been returned.
        let page = tokio::time::timeout(Duration::from_secs(3), call(&public, &path, None, 200))
            .await
            .expect("article waited on slow notification service");
        assert!(page.contains("PrivateBody"));
        let (endpoint, payload) = tokio::time::timeout(Duration::from_secs(4), rx.recv())
            .await
            .unwrap()
            .unwrap();
        // A redirected first request would be received before the second event.
        assert_eq!(endpoint, "/bot123456:aBcde_0123456789-zYXwv/sendMessage");
        let text = payload["text"].as_str().unwrap();
        assert!(text.contains("비공개 글 열람") && text.contains(&format!("Title-{slug}")));
        absent(text, &["PrivateBody", &path]);
        release.notify_one();
    }
    worker.abort();
}
