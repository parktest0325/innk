//! B155. Check the real request, SQLite row and both provider payloads together.
use super::{activity::save, *};
use axum::extract::ConnectInfo;

pub(super) async fn visit(
    public: &Router,
    peer: &str,
    forwarded: &str,
    path: &str,
    form: Option<&str>,
    status: u16,
) {
    let req = Request::builder()
        .method(if form.is_some() { "POST" } else { "GET" })
        .uri(path)
        .extension(ConnectInfo(peer.parse::<SocketAddr>().unwrap()))
        .header("host", "blog.example")
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-for", forwarded)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(form.unwrap_or_default().to_owned()))
        .unwrap();
    let response = public.clone().oneshot(req).await.unwrap();
    assert_eq!(response.status(), status);
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    let html = std::str::from_utf8(&bytes).unwrap();
    absent(
        html,
        &[
            peer,
            forwarded,
            "IP 203.0.113.42",
            "172.17.0.1",
            "192.0.2.112",
            "2001:db8::24",
            "198.51.100.12",
        ],
    );
}

#[tokio::test]
async fn b155_address_matches_visit_log_and_spoofed_prefix_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (addr, mut rx, task) = stub().await;
    fs::write(root.join("config.toml"),
        "listen='127.0.0.1:8080'\nmanagement_port=8090\nbase_url='https://blog.example'\n\
         site_title='test'\ntheme='default'\ncontent_dir='content'\ndatabase='data/blog.sqlite3'\n\
         visit_details=true\n[features]\nvisits=true\n[visit_proxy]\ntrusted_ips=['172.17.0.1','2001:db8::7']\n"
    ).unwrap();
    let (public, admin) = notifications_site(root, addr, false);
    let mut ch = webhook();
    ch["events"] = json!([]);
    ch["rules"] = json!([{"when":"any"}]);
    ch["include_ip"] = json!(true);
    ch["include_title"] = json!(false);
    ch["message"] = json!("{{activity}}");
    ch["target"]["body"] =
        json!(r#"{"event":"{{message}}","client":[{"address":"\u007b{ ip }}"}]}"#);
    let state = save(&admin, root, ch, 200).await;
    assert_eq!(state["defaults"]["supports_ip"], true);
    assert_eq!(state["channels"][0]["include_ip"], true);
    assert_eq!(state["samples"]["private_read"]["ip"], "203.0.113.42");
    let db = rusqlite::Connection::open(root.join("data/blog.sqlite3")).unwrap();
    let proxy = "172.17.0.1:3456";
    for (peer, chain, path, form, code, activity, ip) in [
        (
            proxy,
            "203.0.113.91, ::ffff:192.0.2.112, 2001:db8::7",
            "/blog/locked/",
            None,
            200,
            "protected_view",
            "192.0.2.112",
        ),
        (
            proxy,
            "203.0.113.91, 2001:db8::24",
            "/blog/locked/",
            Some("password=bad-guess"),
            403,
            "password_failed",
            "2001:db8::24",
        ),
        (
            "198.51.100.12:3456",
            "203.0.113.91",
            "/blog/locked/",
            Some("password=P%40ssw0rd"),
            200,
            "password_read",
            "198.51.100.12",
        ),
        (
            proxy,
            "203.0.113.91, bad",
            "/blog/secret/",
            None,
            200,
            "private_read",
            "172.17.0.1",
        ),
        (
            proxy,
            "203.0.113.91, 192.0.2.112",
            "/blog/",
            None,
            200,
            "page_view",
            "192.0.2.112",
        ),
    ] {
        visit(&public, peer, chain, path, form, code).await;
        let packet = hit(&mut rx).await.2;
        assert_eq!(packet, json!({"event":activity,"client":[{"address":ip}]}));
        let row: (String, String) = db
            .query_row(
                "SELECT activity,ip FROM visit_log ORDER BY id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(row, (activity.to_owned(), ip.to_owned()));
    }
    absent(
        &api(&admin, root, json!({"kind":"list"}), 200)
            .await
            .to_string(),
        &["192.0.2.112", "2001:db8::24", "198.51.100.12"],
    );
    assert!(rx.is_empty());
    task.abort();
}

#[tokio::test]
async fn b155_separate_recipients_restart_and_test_address_without_stats() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (addr, mut rx, task) = stub().await;
    let (public, admin) = notifications_site(root, addr, false);
    let mut tg = telegram();
    tg["events"] = json!(["private_read"]);
    tg["include_ip"] = json!(true);
    tg["message"] = json!("{{event}}\n{{title}}");
    let mut hook = webhook();
    hook["include_ip"] = json!(false);
    hook["message"] = json!("{{activity}} {{ip}}");
    hook["target"]["body"] = json!(r#"{"label":"{{message}}","ip":"{{ip}}"}"#);
    save(&admin, root, tg.clone(), 200).await;
    let state = save(&admin, root, hook, 200).await;
    drop((public, admin));
    let (public, admin) = notifications_site(root, addr, false);
    assert_eq!(api(&admin, root, json!({"kind":"list"}), 200).await, state);
    let peer = "[::ffff:198.51.100.12]:4567";
    visit(&public, peer, "203.0.113.91", "/blog/secret/", None, 200).await;
    let mut payloads = [hit(&mut rx).await.2, hit(&mut rx).await.2];
    payloads.sort_by_key(|v| v.get("chat_id").is_none());
    assert_eq!(payloads[0]["text"], "비공개 글 열람\nIP 198.51.100.12");
    assert_eq!(payloads[1], json!({"label":"private_read","ip":""}));
    tg["id"] = state["channels"][0]["id"].clone();
    tg["message"] = json!("{{ ip }} · {{activity}}");
    tg["target"] = json!({"kind":"telegram"});
    api(
        &admin,
        root,
        json!({"kind":"test","revision":state["revision"],"channel":tg,"event":"private_read"}),
        200,
    )
    .await;
    assert_eq!(hit(&mut rx).await.2["text"], "203.0.113.42 · private_read");
    tg["include_ip"] = json!(false);
    tg["message"] = json!("{{activity}} {{ip}}");
    save(&admin, root, tg, 200).await;
    visit(&public, peer, "203.0.113.91", "/blog/secret/", None, 200).await;
    for _ in 0..2 {
        let packet = hit(&mut rx).await.2;
        absent(
            &packet.to_string(),
            &["198.51.100.12", "203.0.113.91", "203.0.113.42"],
        );
    }
    assert!(!root.join("data/blog.sqlite3").exists());
    assert!(rx.is_empty());
    task.abort();
}

#[tokio::test]
async fn b155_inline_opt_in_from_older_inn_never_overrides_a_disabled_field() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (addr, mut rx, task) = stub().await;
    let (public, admin) = notifications_site(root, addr, false);
    let mut hook = webhook();
    let initial = save(&admin, root, hook.clone(), 200).await;
    assert_eq!(initial["channels"][0]["include_ip"], false);
    hook["id"] = initial["channels"][0]["id"].clone();
    hook["message"] = json!("{{activity}} · {{ ip }}");
    let state = save(&admin, root, hook.clone(), 200).await;
    assert_eq!(state["channels"][0]["include_ip"], true);
    visit(
        &public,
        "[2001:db8::24]:1234",
        "203.0.113.91",
        "/blog/secret/",
        None,
        200,
    )
    .await;
    assert_eq!(
        hit(&mut rx).await.2["content"],
        "private_read · 2001:db8::24"
    );
    let mut off = hook.clone();
    off["include_ip"] = json!(false);
    save(&admin, root, off, 200).await;
    save(&admin, root, hook.clone(), 422).await;
    hook["message"] = json!("{{event}}");
    assert_eq!(
        save(&admin, root, hook.clone(), 200).await["channels"][0]["include_ip"],
        false
    );
    hook["target"]["body"] = json!(r#"{"ip":"{{ip}}","activity":"{{activity}}"}"#);
    assert_eq!(
        save(&admin, root, hook.clone(), 200).await["channels"][0]["include_ip"],
        true
    );
    hook["include_ip"] = json!(true);
    hook["target"]["body"] = json!(r#"{"activity":"{{activity}}"}"#);
    let error = save(&admin, root, hook.clone(), 422).await;
    assert!(
        error["error"].as_str().unwrap().contains("{{ip}}"),
        "{error}"
    );
    hook["target"]["body"] = json!(r#"{"message":"{{ message }}"}"#);
    save(&admin, root, hook, 200).await;
    call(&public, "/blog/secret/", None, 200).await;
    assert_eq!(
        hit(&mut rx).await.2["message"],
        "비공개 글 열람\nIP 127.0.0.1"
    );
    let req = Request::builder()
        .uri("/blog/secret/")
        .header("x-forwarded-for", "203.0.113.19")
        .body(Body::empty())
        .unwrap();
    assert_eq!(public.oneshot(req).await.unwrap().status(), 200);
    assert_eq!(hit(&mut rx).await.2["message"], "비공개 글 열람");
    assert!(rx.is_empty());
    task.abort();
}
