//! B151. End-to-end management protocol and real delivery workers against loopback stubs.
mod activity;
mod ip;
mod location;
use super::*;
use axum::{
    Json,
    http::{HeaderMap, StatusCode, Uri},
    routing::post,
};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::sync::mpsc;
use uuid::Uuid;

const TOKEN: &str = "105551:abcde_FGHIJ-0123456789";
const CHAT: &str = "-152345678";
const BEARER: &str = "private_dummy_bearer";
const HOOK: &str = "https://hooks.example.org/abcdeXYZ?channel=secret";

fn notifications_site(dir: &Path, addr: SocketAddr, legacy: bool) -> (Router, Router) {
    fs::create_dir_all(dir.join("data")).unwrap();
    let cfg = dir.join("config.toml");
    if !cfg.exists() {
        fs::write(&cfg,"listen='127.0.0.1:8080'\nmanagement_port=8090\nbase_url='https://blog.example'\nsite_title='test'\ntheme='default'\ncontent_dir='content'\n").unwrap();
    }
    let mut cfg = Config::load(cfg.to_str().unwrap()).unwrap();
    cfg.content_dir = dir.join("content");
    if cfg.features.visits {
        cfg.database = Some(dir.join("data/blog.sqlite3"));
    }
    cfg.post_password_hash = Some(hash().to_owned());
    write(
        &cfg.content_dir,
        "secret.md",
        "visibility: private\ntitle: '한글 \"인용\" {{site}}'\nid: 10000000-0000-4000-8000-000000000001",
        "do not send this body",
    );
    write(
        &cfg.content_dir,
        "locked.md",
        "visibility: public\nprotected: true\ntitle: PrivateTitle",
        "protected body",
    );
    let mut settings: crate::notifications::Settings = toml::from_str("events=[]").unwrap();
    if legacy {
        let auth = dir.join("data/telegram.toml");
        private(&auth, &format!("bot_token='{TOKEN}'\nchat_id='{CHAT}'"));
        settings = toml::from_str(&format!(
            "events=['protected_read']\ncredentials_file='{}'",
            auth.display()
        ))
        .unwrap();
    }
    settings.test_server = Some(addr);
    cfg.telegram = Some(settings);
    web::routers(
        cfg,
        theme::Theme::load(Path::new("themes/default")).unwrap(),
    )
    .unwrap()
}

fn private(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    }
}

type Hit = (String, HeaderMap, Value);
async fn stub() -> (SocketAddr, mpsc::Receiver<Hit>, tokio::task::JoinHandle<()>) {
    let (tx, rx) = mpsc::channel(10);
    let api = Router::new().route(
        "/{*p}",
        post(
            move |uri: Uri, headers: HeaderMap, Json(payload): Json<Value>| {
                let tx = tx.clone();
                async move {
                    tx.send((uri.to_string(), headers, payload)).await.unwrap();
                    match uri.path() {
                        "/delay" => {
                            tokio::time::sleep(Duration::from_secs(5)).await;
                            StatusCode::NO_CONTENT.into_response()
                        }
                        "/redirect" => {
                            axum::response::Redirect::temporary("/wrong").into_response()
                        }
                        "/deny" => (StatusCode::UNAUTHORIZED, "server error must stay private")
                            .into_response(),
                        path if path.ends_with("sendMessage") => {
                            Json(json!({"ok":true})).into_response()
                        }
                        _ => StatusCode::NO_CONTENT.into_response(),
                    }
                }
            },
        ),
    );
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = socket.local_addr().unwrap();
    (
        addr,
        rx,
        tokio::spawn(async move { axum::serve(socket, api).await.unwrap() }),
    )
}
use axum::response::IntoResponse;

fn put(dir: &Path, action: Value) -> (String, PathBuf) {
    let nonce = Uuid::new_v4().simple().to_string();
    let path = dir.join(format!("data/.innk-notify-{nonce}.tmp"));
    private(
        &path,
        &json!({"config":"config.toml","action":action}).to_string(),
    );
    (format!("/notifications/{nonce}"), path)
}

async fn api(app: &Router, dir: &Path, action: Value, status: u16) -> Value {
    let (uri, file) = put(dir, action);
    let response = call(app, &uri, Some(""), status).await;
    assert!(!file.exists());
    absent(
        &response,
        &[
            TOKEN,
            CHAT,
            BEARER,
            HOOK,
            "abcdeXYZ",
            "server error must stay private",
        ],
    );
    serde_json::from_str(&response).unwrap()
}

fn telegram() -> Value {
    json!({
        "name":"개인 봇","events":["protected_read"],"enabled":true,"include_title":false,
        "message":"{{event}} {{access}}\n{{title}}","target":{"kind":"telegram","bot_token":TOKEN,"chat_id":CHAT}
    })
}

fn webhook() -> Value {
    json!({
        "name":"API","events":["private_read"],"enabled":true,"include_title":true,
        "message":"{{event}} / {{title}}\n{{site}}",
        "target":{"kind":"webhook","url":HOOK,"use_bearer":true,"bearer":BEARER,
            "body":r#"{"content":"{{message}}","nested":[true,3,{"key":"{{event_key}}","title":"{{title}}","id":"{{post_id}}"}]}"#}
    })
}

async fn hit(rx: &mut mpsc::Receiver<Hit>) -> Hit {
    tokio::time::timeout(Duration::from_secs(3), rx.recv())
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn b151_management_is_private_one_use_and_scoped() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (public, admin) = notifications_site(root, "127.0.0.1:9".parse().unwrap(), false);
    let (uri, path) = put(root, json!({"kind":"list"}));
    // The public catch-all handles only post passwords. Neither a valid nor an
    // incomplete form can consume an owner request.
    call(&public, &uri, Some(""), 422).await;
    call(&public, &uri, Some("password=guess"), 404).await;
    call(&public, &uri, None, 404).await;
    call(&public, "/data/notifications.json", None, 404).await;
    let req = Request::builder()
        .method("POST")
        .uri(&uri)
        .header("host", "127.0.0.1:8090")
        .header("origin", "https://example.org")
        .body(Body::empty())
        .unwrap();
    assert_eq!(admin.clone().oneshot(req).await.unwrap().status(), 403);
    assert!(path.exists());
    call(&admin, &uri, Some(""), 200).await;
    assert!(!path.exists());
    call(&admin, &uri, Some(""), 403).await;
    let (uri, path) = put(root, json!({"kind":"list"}));
    private(&path, r#"{"config":"other.toml","action":{"kind":"list"}}"#);
    call(&admin, &uri, Some(""), 403).await;
    assert!(path.exists());
    assert!(!root.join("data/notifications.json").exists());
}

#[tokio::test]
async fn b151_two_channels_json_escaping_live_updates_pause_and_restart() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (addr, mut rx, task) = stub().await;
    let (public, admin) = notifications_site(root, addr, false);
    let original = fs::read(root.join("config.toml")).unwrap();
    let initial = api(&admin, root, json!({"kind":"list"}), 200).await;
    assert_eq!(initial["channels"], json!([]));
    let create =
        |state: &Value, c: Value| json!({"kind":"save","revision":state["revision"],"channel":c});
    let first = api(&admin, root, create(&initial, telegram()), 200).await;
    let state = api(&admin, root, create(&first, webhook()), 200).await;
    assert!(rx.is_empty());
    let persisted = fs::read(root.join("data/notifications.json")).unwrap();
    api(&admin, root, create(&first, telegram()), 422).await;
    assert_eq!(
        persisted,
        fs::read(root.join("data/notifications.json")).unwrap()
    );
    call(&public, "/blog/locked/", None, 200).await;
    call(&public, "/blog/locked/", Some("password=wrong"), 403).await;
    assert!(rx.is_empty());
    call(&public, "/blog/locked/", Some("password=P%40ssw0rd"), 200).await;
    let (path, _, tg) = hit(&mut rx).await;
    assert!(path.ends_with("/sendMessage"));
    assert_eq!(tg["chat_id"], CHAT);
    assert_eq!(tg["text"], "보호 글 열람 비밀번호");
    call(&public, "/blog/secret/", None, 200).await;
    let (path, headers, hook) = hit(&mut rx).await;
    assert_eq!(path, "/abcdeXYZ?channel=secret");
    assert_eq!(headers["authorization"], format!("Bearer {BEARER}"));
    assert_eq!(hook["nested"][2]["key"], "private_read");
    assert_eq!(hook["nested"][2]["title"], "한글 \"인용\" {{site}}");
    assert_eq!(hook["nested"][0], true);
    assert_eq!(
        hook["content"],
        "비공개 글 열람 / 한글 \"인용\" {{site}}\nhttps://blog.example"
    );
    absent(
        &hook.to_string(),
        &["do not send", "/blog/secret/", TOKEN, BEARER],
    );
    let mut edit = webhook();
    edit["id"] = state["channels"][1]["id"].clone();
    edit["include_title"] = json!(false);
    edit["target"]["url"] = json!("");
    edit["target"]["bearer"] = json!("");
    let preview = api(
        &admin,
        root,
        json!({"kind":"test","revision":state["revision"],"channel":edit,"event":"private_read"}),
        200,
    )
    .await;
    assert_eq!(preview, json!({"sent":true}));
    let (_, hdr, sample) = hit(&mut rx).await;
    assert_eq!(hdr["authorization"], format!("Bearer {BEARER}"));
    assert_eq!(sample["nested"][2]["title"], "");
    assert_eq!(
        sample["nested"][2]["id"],
        state["samples"]["private_read"]["post_id"]
    );
    assert_eq!(
        persisted,
        fs::read(root.join("data/notifications.json")).unwrap()
    );
    edit["enabled"] = json!(false);
    let state = api(&admin, root, create(&state, edit), 200).await;
    let state = api(
        &admin,
        root,
        json!({"kind":"delete","revision":state["revision"],"id":state["channels"][0]["id"]}),
        200,
    )
    .await;
    assert_eq!(state["channels"].as_array().unwrap().len(), 1);
    call(&public, "/blog/secret/", None, 200).await;
    drop((public, admin));
    let (public, admin) = notifications_site(root, addr, false);
    let state2 = api(&admin, root, json!({"kind":"list"}), 200).await;
    assert_eq!(state2, state);
    call(&public, "/blog/secret/", None, 200).await;
    call(&public, "/blog/locked/", Some("password=P%40ssw0rd"), 200).await;
    assert!(
        tokio::time::timeout(Duration::from_millis(180), rx.recv())
            .await
            .is_err()
    );
    assert_eq!(fs::read(root.join("config.toml")).unwrap(), original);
    task.abort();
}

#[tokio::test]
async fn b151_invalid_url_template_secret_rotation_and_manual_tests() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (addr, mut rx, task) = stub().await;
    let (_, admin) = notifications_site(root, addr, false);
    let state = api(&admin, root, json!({"kind":"list"}), 200).await;
    let save =
        |state: &Value, c: &Value| json!({"kind":"save","channel":c,"revision":state["revision"]});
    for url in [
        "http://hooks.example.org",
        "https://127.0.0.1/",
        "https://[::1]/",
        "https://10.3.1.2/",
        "https://100.64.0.1/",
        "https://user:pw@hooks.example.org",
        "https://localhost/",
        "https://[::ffff:127.0.0.1]/",
        "https://169.254.169.254/",
        "https://internal.local/",
        "https://hooks.example.org/#token",
    ] {
        let mut hook = webhook();
        hook["target"]["url"] = json!(url);
        api(&admin, root, save(&state, &hook), 422).await;
    }
    for body in [
        "{}",
        "[]",
        "{broken",
        r#"{"key":"{{raw_headers}}"}"#,
        r#"{"key":"{{url}}"}"#,
        r#"{"value":"{{title"}"#,
        r#"{"{{message}}":true}"#,
    ] {
        let mut hook = webhook();
        hook["target"]["body"] = json!(body);
        api(&admin, root, save(&state, &hook), 422).await;
    }
    let mut invalid = telegram();
    invalid["message"] = json!("{{message}}");
    api(&admin, root, save(&state, &invalid), 422).await;
    assert!(!root.join("data/notifications.json").exists() && rx.is_empty());
    let state = api(&admin, root, save(&state, &webhook()), 200).await;
    let mut hook = webhook();
    hook["id"] = state["channels"][0]["id"].clone();
    hook["target"]["url"] = json!("https://other.example.org/redirect");
    hook["target"]["bearer"] = json!("");
    api(&admin, root, save(&state, &hook), 422).await;
    assert!(
        rx.is_empty(),
        "never forward a previous token after changing the endpoint"
    );
    hook["target"]["use_bearer"] = json!(false);
    for (suffix, status) in [("redirect", "307"), ("deny", "401")] {
        hook["target"]["url"] = json!(format!("https://other.example.org/{suffix}"));
        let result=api(&admin,root,json!({"kind":"test","channel":hook,"revision":state["revision"],"event":"private_read"}),422).await;
        assert!(result["error"].as_str().unwrap().contains(status));
        let (url, headers, _) = hit(&mut rx).await;
        assert_eq!(url, format!("/{suffix}"));
        assert!(!headers.contains_key("authorization"));
    }
    assert!(rx.is_empty());
    task.abort();
}

#[tokio::test]
async fn b151_legacy_credentials_not_copied_or_reactivated() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (addr, mut rx, task) = stub().await;
    let (public, admin) = notifications_site(root, addr, true);
    let state = api(&admin, root, json!({"kind":"list"}), 200).await;
    let mut tg = telegram();
    let id = state["channels"][0]["id"].clone();
    assert_eq!(state["channels"][0]["target"]["inherited"], true);
    tg["id"] = id.clone();
    tg["message"] = json!("새 메시지 {{event_key}}");
    tg["target"] = json!({"kind":"telegram"});
    let saved = api(
        &admin,
        root,
        json!({"kind":"save","channel":tg,"revision":state["revision"]}),
        200,
    )
    .await;
    absent(
        &fs::read_to_string(root.join("data/notifications.json")).unwrap(),
        &[TOKEN, CHAT],
    );
    call(&public, "/blog/locked/", Some("password=P%40ssw0rd"), 200).await;
    assert_eq!(hit(&mut rx).await.2["text"], "새 메시지 protected_read");
    api(
        &admin,
        root,
        json!({"kind":"delete","id":id,"revision":saved["revision"]}),
        200,
    )
    .await;
    drop((public, admin));
    let (_, admin) = notifications_site(root, addr, true);
    let state = api(&admin, root, json!({"kind":"list"}), 200).await;
    assert_eq!(state["channels"], json!([]));
    task.abort();
}

#[tokio::test]
async fn b151_independent_queues_and_cancellation() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (addr, mut rx, task) = stub().await;
    let (public, admin) = notifications_site(root, addr, false);
    let state = api(&admin, root, json!({"kind":"list"}), 200).await;
    let mut slow = webhook();
    slow["target"]["url"] = json!("https://hooks.example.org/delay");
    let saved = api(
        &admin,
        root,
        json!({"kind":"save","channel":slow,"revision":state["revision"]}),
        200,
    )
    .await;
    let mut tg = telegram();
    tg["events"] = json!(["private_read"]);
    let saved = api(
        &admin,
        root,
        json!({"kind":"save","channel":tg,"revision":saved["revision"]}),
        200,
    )
    .await;
    for _ in 0..2 {
        call(&public, "/blog/secret/", None, 200).await;
    }
    let mut hits = vec![];
    for _ in 0..3 {
        hits.push(hit(&mut rx).await.0);
    }
    assert_eq!(
        hits.iter().filter(|s| s.ends_with("/sendMessage")).count(),
        2
    );
    assert_eq!(hits.iter().filter(|s| *s == "/delay").count(), 1);
    api(
        &admin,
        root,
        json!({"kind":"delete","revision":saved["revision"],"id":saved["channels"][0]["id"]}),
        200,
    )
    .await;
    task.abort();
}
