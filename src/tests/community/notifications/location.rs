//! B155. Share the location already resolved for visit statistics, with independent IP consent.
use super::{activity::save, ip::visit, *};

fn with_stats(root: &Path, addr: SocketAddr, details: bool) -> (Router, Router) {
    let path = Path::new("data/city.mmdb");
    let geo = if path.is_file() {
        format!("geoip_db='{}'\n", path.canonicalize().unwrap().display())
    } else {
        String::new()
    };
    fs::write(root.join("config.toml"),format!(
        "listen='127.0.0.1:8080'\nmanagement_port=8090\nbase_url='https://blog.example'\n\
         site_title='test'\ntheme='default'\ncontent_dir='content'\ndatabase='data/blog.sqlite3'\n\
         visit_details={details}\n{geo}[features]\nvisits=true\n[visit_proxy]\ntrusted_ips=['172.17.0.1']\n"
    )).unwrap();
    notifications_site(root, addr, false)
}

fn split() -> Value {
    let mut hook = webhook();
    hook["include_title"] = json!(false);
    hook["include_ip"] = json!(false);
    hook["message"] = json!("{{activity}}");
    hook["target"]["body"] = json!(
        r#"{"summary":"{{message}}","address":"{{ip}}","where":["{{ country }}","{{region}}","{{city}}","{{location}}"]}"#
    );
    hook
}

#[tokio::test]
async fn b155_any_number_of_recipients_can_share_the_saved_location() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (addr, mut rx, task) = stub().await;
    let (public, admin) = with_stats(root, addr, true);
    let mut tg = telegram();
    tg["events"] = json!(["private_read"]);
    tg["include_ip"] = json!(true);
    tg["include_location"] = json!(true);
    tg["message"] = json!("{{activity}}");
    save(&admin, root, tg, 200).await;
    // Legacy INN explicitly types the units into JSON without a new flag.
    let state = save(&admin, root, split(), 200).await;
    assert_eq!(state["defaults"]["supports_location"], true);
    assert_eq!(
        state["defaults"]["location_mode"],
        if Path::new("data/city.mmdb").is_file() {
            "detailed"
        } else {
            "local"
        }
    );
    assert_eq!(state["channels"][1]["include_location"], true);
    assert_eq!(state["channels"][1]["include_ip"], false);
    drop((public, admin));
    let (public, admin) = notifications_site(root, addr, false);
    assert_eq!(api(&admin, root, json!({"kind":"list"}), 200).await, state);
    let db = rusqlite::Connection::open(root.join("data/blog.sqlite3")).unwrap();
    for ip in ["8.8.8.8", "192.168.0.8"] {
        visit(&public, "172.17.0.1:1234", ip, "/blog/secret/", None, 200).await;
        let mut packets = [hit(&mut rx).await.2, hit(&mut rx).await.2];
        packets.sort_by_key(|v| v.get("chat_id").is_none());
        let row: [String; 3] = db
            .query_row(
                "SELECT country,coalesce(region,'미확인'),city FROM visit_log WHERE ip=?1",
                [ip],
                |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?]),
            )
            .unwrap();
        if ip == "192.168.0.8" {
            assert_eq!(row, ["로컬", "미확인", "내부 네트워크"]);
        } else if Path::new("data/city.mmdb").is_file() {
            assert_ne!(row[0], "미확인");
        }
        let mut parts = Vec::new();
        for unit in &row {
            if unit != "미확인" && !parts.contains(unit) {
                parts.push(unit.clone());
            }
        }
        let label = if parts.is_empty() {
            "미확인".to_owned()
        } else {
            parts.join(" · ")
        };
        assert_eq!(
            packets[0]["text"],
            format!("private_read\nIP {ip}\n지역 {label}")
        );
        assert_eq!(
            packets[1],
            json!({"summary":"private_read","address":"","where":[row[0],row[1],row[2],label]})
        );
    }
    assert_eq!(
        db.query_row("SELECT count(*) FROM visit_log", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
    assert!(rx.is_empty());
    task.abort();
}

#[tokio::test]
async fn b155_city_only_is_not_expanded_and_statistics_off_never_triggers_a_lookup() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (addr, mut rx, task) = stub().await;
    let (public, admin) = notifications_site(root, addr, false);
    let mut tg = telegram();
    tg["events"] = json!(["private_read"]);
    tg["include_ip"] = json!(true);
    tg["message"] = json!("{{ip}} / {{ city }}");
    let state = save(&admin, root, tg.clone(), 200).await;
    assert_eq!(state["defaults"]["location_mode"], "off");
    let mut edit = tg.clone();
    edit["id"] = state["channels"][0]["id"].clone();
    edit["target"] = json!({"kind":"telegram"});
    assert_eq!(state["channels"][0]["include_location"], true);
    api(
        &admin,
        root,
        json!({"kind":"test","revision":state["revision"],"channel":edit,"event":"private_read"}),
        200,
    )
    .await;
    assert_eq!(hit(&mut rx).await.2["text"], "203.0.113.42 / Seongnam");
    // A new GeoIP lookup would classify this address as internal.
    call(&public, "/blog/secret/", None, 200).await;
    assert_eq!(hit(&mut rx).await.2["text"], "127.0.0.1 / 미확인");
    let mut off = edit.clone();
    off["include_location"] = json!(false);
    let state = save(&admin, root, off, 200).await;
    assert_eq!(state["channels"][0]["include_location"], false);
    save(&admin, root, edit, 422).await;
    let mut hook = split();
    hook["include_location"] = json!(false);
    api(
        &admin,
        root,
        json!({"kind":"test","revision":state["revision"],"channel":hook,"event":"private_read"}),
        200,
    )
    .await;
    assert_eq!(
        hit(&mut rx).await.2,
        json!({"summary":"private_read","address":"","where":["","","",""]})
    );
    hook["include_location"] = json!(true);
    hook["target"]["body"] = json!(r#"{"event":"{{event}}"}"#);
    let error = save(&admin, root, hook, 422).await;
    assert!(error["error"].as_str().unwrap().contains("{{location}}"));
    assert!(!root.join("data/blog.sqlite3").exists());
    task.abort();
}

#[tokio::test]
async fn b155_aggregate_stats_use_existing_get_location_without_collecting_post_details() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (addr, mut rx, task) = stub().await;
    let (public, admin) = with_stats(root, addr, false);
    let mut hook = split();
    hook["events"] = json!([]);
    hook["rules"] = json!([{"when":"any"}]);
    hook["include_location"] = json!(true);
    let state = save(&admin, root, hook, 200).await;
    assert_eq!(
        state["defaults"]["location_mode"],
        if Path::new("data/city.mmdb").is_file() {
            "aggregate"
        } else {
            "local"
        }
    );
    call(&public, "/blog/locked/", None, 200).await;
    assert_eq!(
        hit(&mut rx).await.2["where"],
        json!(["로컬", "미확인", "내부 네트워크", "로컬 · 내부 네트워크"])
    );
    call(&public, "/blog/locked/", Some("password=incorrect"), 403).await;
    assert_eq!(
        hit(&mut rx).await.2["where"],
        json!(["미확인", "미확인", "미확인", "미확인"])
    );
    let db = rusqlite::Connection::open(root.join("data/blog.sqlite3")).unwrap();
    let counts: (i64, i64) = db
        .query_row(
            "SELECT (SELECT count(*) FROM visit_log),sum(views) FROM region_views",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(counts, (0, 1));
    task.abort();
}

// B155. The file-based Telegram channel must honor the same switches as INN.
// A failed visit write must not suppress a notification or erase its region.
#[tokio::test]
async fn b155_file_based_telegram_uses_the_same_location_even_if_logging_fails() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (addr, mut rx, task) = stub().await;
    fs::create_dir(root.join("data")).unwrap();
    private(
        &root.join("data/telegram.toml"),
        &format!("bot_token='{TOKEN}'\nchat_id='{CHAT}'"),
    );
    let config = root.join("config.toml");
    fs::write(
        &config,
        format!(
            "listen='127.0.0.1:8080'\nmanagement_port=8090\nbase_url='https://blog.example'\n\
         site_title='test'\ntheme='default'\ncontent_dir='content'\ndatabase='data/blog.sqlite3'\n\
         visit_details=true\n[features]\nvisits=true\n[telegram]\nevents=['private_read']\n\
         include_location=true\ninclude_ip=false\ncredentials_file='{}'\n",
            root.join("data/telegram.toml").display()
        ),
    )
    .unwrap();
    write(
        &root.join("content"),
        "secret.md",
        "visibility: private\ntitle: NotForwarded",
        "Private body",
    );
    let mut cfg = Config::load(config.to_str().unwrap()).unwrap();
    cfg.content_dir = root.join("content");
    cfg.database = Some(root.join("data/blog.sqlite3"));
    cfg.telegram.as_mut().unwrap().test_server = Some(addr);
    let (public, admin) = web::routers(
        cfg,
        theme::Theme::load(Path::new("themes/default")).unwrap(),
    )
    .unwrap();
    let state = api(&admin, root, json!({"kind":"list"}), 200).await;
    let channel = &state["channels"][0];
    assert_eq!(channel["target"]["inherited"], true);
    assert_eq!(channel["include_location"], true);
    assert_eq!(channel["include_ip"], false);
    let db = rusqlite::Connection::open(root.join("data/blog.sqlite3")).unwrap();
    db.execute_batch("CREATE TRIGGER skip_visit BEFORE INSERT ON visit_log BEGIN SELECT RAISE(FAIL, 'test'); END;").unwrap();
    let page = call(&public, "/blog/secret/", None, 200).await;
    assert!(page.contains("Private body"));
    let packet = hit(&mut rx).await.2;
    assert!(
        packet["text"]
            .as_str()
            .unwrap()
            .ends_with("\n지역 로컬 · 내부 네트워크")
    );
    absent(
        &packet.to_string(),
        &["127.0.0.1", "203.0.113.42", "NotForwarded", "Private body"],
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM visit_log", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert!(rx.is_empty());
    task.abort();
}
