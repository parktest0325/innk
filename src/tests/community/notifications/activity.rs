//! B152–B154. Owner operations, real public responses, SQLite and loopback deliveries.
use super::*;

fn fixture(root: &Path, addr: SocketAddr) -> (Router, Router) {
    fs::write(
        root.join("config.toml"),
        "listen='127.0.0.1:8080'\nmanagement_port=8090\nbase_url='https://blog.example'\n\
         site_title='test'\ntheme='default'\ncontent_dir='content'\ndatabase='data/blog.sqlite3'\n\
         visit_details=true\n[features]\nvisits=true\n",
    )
    .unwrap();
    for (name, visibility) in [
        ("public", "public"),
        ("미리보기", "private"),
        ("draft", "draft"),
    ] {
        write(
            &root.join("content"),
            &format!("{name}.md"),
            &format!("visibility: {visibility}\ntitle: {name}"),
            "Article body",
        );
    }
    write(
        &root.join("content"),
        "both.md",
        "visibility: private\nprotected: true\ntitle: Both",
        "Private and locked",
    );
    notifications_site(root, addr, false)
}

fn custom(rules: Value) -> Value {
    let mut ch = webhook();
    ch["events"] = json!([]);
    ch["rules"] = rules;
    ch["include_title"] = json!(false);
    ch["message"] = json!("{{visibility}} · {{source}} · {{client}}");
    ch["target"]["body"] = json!(
        r#"{"activity":"{{activity}}","event":"{{event_key}}","message":"{{message}}","title":"{{title}}"}"#
    );
    ch
}

pub(super) async fn save(admin: &Router, root: &Path, ch: Value, status: u16) -> Value {
    let init = api(admin, root, json!({"kind":"list"}), 200).await;
    assert_eq!(init["defaults"]["rule_limit"], 8);
    api(
        admin,
        root,
        json!({"kind":"save","revision":init["revision"],"channel":ch}),
        status,
    )
    .await
}

#[tokio::test]
async fn b152_validate_and_preserve_existing_subscriptions() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (_, admin) = notifications_site(root, "127.0.0.1:9".parse().unwrap(), false);
    for bad in [
        json!([]),
        json!([{"when":"private_read"},{"when":"private_read"}]),
        json!([{"when":"shared_read","scope":"private"}]),
        json!([{"when":"page_view","scope":"protected"}]),
        json!([{"when":"password_failed","scope":"unprotected"}]),
        json!([{"when":"article","path":"https://example.org/"}]),
        json!([{"when":"public_read","path":"/blog/a/?pw=sentinel"}]),
        json!([{"when":"read","path":"//example.org"}]),
        json!([{"when":"any","path":format!("/{}", "가".repeat(350))}]),
        json!([{"when":"read"},{"when":"page_view"},{"when":"any"},{"when":"protected_view"},
               {"when":"shared_read"},{"when":"private_read"},{"when":"public_read"},
               {"when":"password_read"},{"when":"password_failed"}]),
    ] {
        save(&admin, root, custom(bad), 422).await;
    }
    let mut ambiguous = custom(json!([{"when":"any"}]));
    ambiguous["events"] = json!(["protected_read"]);
    save(&admin, root, ambiguous, 422).await;
    assert!(!root.join("data/notifications.json").exists());
    let saved = save(&admin, root, telegram(), 200).await;
    assert_eq!(saved["channels"][0]["events"], json!(["protected_read"]));
    assert_eq!(saved["channels"][0]["rules"], json!([]));
    let trial = custom(
        json!([{"when":"password_failed","scope":"private","client":"bot","source":"not_inn"}]),
    );
    api(
        &admin,
        root,
        json!({"kind":"test","revision":saved["revision"],"channel":trial,"event":"password_read"}),
        422,
    )
    .await;
    assert_eq!(saved, api(&admin, root, json!({"kind":"list"}), 200).await);
}

#[tokio::test]
async fn b152_filter_at_source_and_deliver_matching_event_once_without_database() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (addr, mut rx, task) = stub().await;
    let (public, admin) = notifications_site(root, addr, false);
    let rules = json!([
        {"when":"read","scope":"private","client":"no_bots","source":"external","path":"/blog/secret/"},
        {"when":"article","scope":"unprotected","client":"browser","source":"external","path":"/blog/secret"},
        {"when":"password_failed","source":"missing"}
    ]);
    let state = save(&admin, root, custom(rules), 200).await;
    let run = |ua: &str, source: &str| {
        let req = Request::builder()
            .uri("/blog/secret/?pw=other")
            .header("user-agent", ua)
            .header("referer", source)
            .body(Body::empty())
            .unwrap();
        public.clone().oneshot(req)
    };
    for (ua, source) in [
        (
            "Mozilla/5.0 (compatible; Googlebot/2.1)",
            "https://origin.example/hidden",
        ),
        ("Mozilla/5.0", "https://blog.example/a"),
        ("Mozilla/5.0", "https://origin.example/hidden?q=raw"),
    ] {
        assert_eq!(run(ua, source).await.unwrap().status(), 200);
    }
    call(&public, "/blog/locked/", None, 200).await;
    call(&public, "/blog/locked/", Some("password=sentinel"), 403).await;
    let first = hit(&mut rx).await.2;
    assert_eq!(
        first,
        json!({"activity":"private_read","event":"private_read",
        "title":"","message":"비공개 · 외부 사이트 · 브라우저"})
    );
    let second = hit(&mut rx).await.2;
    assert_eq!(second["activity"], "password_failed");
    absent(
        &second.to_string(),
        &["sentinel", "locked", "PrivateTitle", "127.0.0.1"],
    );
    let mut trial =
        custom(json!([{"when":"password_failed","scope":"private","client":"bot","source":"inn"}]));
    trial["id"] = state["channels"][0]["id"].clone();
    api(&admin,root,json!({"kind":"test","revision":state["revision"],"channel":trial,"event":"password_failed"}),200).await;
    let sample = hit(&mut rx).await.2;
    assert_eq!(sample["message"], "비공개 · INN · 자동화 추정");
    assert!(rx.is_empty());
    assert!(!root.join("data/blog.sqlite3").exists());
    task.abort();
}

async fn issue(admin: &Router, root: &Path, path: &str, status: u16) -> String {
    let id = Uuid::new_v4().simple().to_string();
    let file = root.join(format!("data/.innk-visit-{id}.tmp"));
    let uri = format!("/open-page/{id}");
    private(
        &file,
        &json!({"config":"config.toml","action":{"kind":"open_page","path":path}}).to_string(),
    );
    let raw = call(admin, &uri, Some(""), status).await;
    assert!(!file.exists());
    call(admin, &uri, Some(""), 403).await;
    if status != 200 {
        return String::new();
    }
    let response: Value = serde_json::from_str(&raw).unwrap();
    format!("/_inn/open/{}", response["ticket"].as_str().unwrap())
}

async fn open(public: &Router, admin: &Router, root: &Path, path: &str) -> String {
    let uri = issue(admin, root, path, 200).await;
    let head = Request::builder()
        .uri(&uri)
        .method("HEAD")
        .body(Body::empty())
        .unwrap();
    assert_eq!(public.clone().oneshot(head).await.unwrap().status(), 404);
    let res = response_as(public, &uri, None, 303, "").await;
    assert_eq!(res.headers()[header::LOCATION], path);
    assert_eq!(res.headers()["x-robots-tag"], "noindex, nofollow");
    let raw = res.headers()[header::SET_COOKIE].to_str().unwrap();
    for part in [
        "innk_visit=",
        "HttpOnly",
        "Secure",
        "SameSite=Lax",
        "Max-Age=300",
        &format!("Path={path};"),
    ] {
        assert!(raw.contains(part));
    }
    call(public, &uri, None, 404).await;
    let cookie = raw.split(';').next().unwrap();
    assert!(!uri.contains(cookie.split_once('=').unwrap().1));
    cookie.into()
}

fn log(root: &Path) -> Vec<String> {
    rusqlite::Connection::open(root.join("data/blog.sqlite3")).unwrap()
        .prepare("SELECT activity || ':' || ifnull(is_private,'-') || ':' || source_kind || ':' || referrer || ':' || client FROM visit_log ORDER BY id")
        .unwrap().query_map([],|r|r.get(0)).unwrap().collect::<Result<Vec<String>,_>>().unwrap()
}

#[tokio::test]
async fn b153_attribution_is_one_use_site_scoped_and_never_unlocks_a_post() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (addr, mut rx, task) = stub().await;
    let (public, admin) = fixture(root, addr);
    save(
        &admin,
        root,
        custom(
            json!([{"when":"read","source":"inn"},{"when":"password_failed","source":"not_inn"}]),
        ),
        200,
    )
    .await;
    for path in [
        "https://elsewhere.example/",
        "//evil/",
        "/_share/",
        "/blog/../",
        "/blog/%2E%2e/",
        "/blog/a/?from=inn",
        "/blog/a/#secret",
        "/blog/a/;Path=/",
        "/blog/a/%00/",
        "/blog/a/\\b/",
    ] {
        issue(&admin, root, path, 422).await;
    }
    let secret = "/blog/secret/";
    let cookie = open(&public, &admin, root, secret).await;
    as_user(&public, "/blog/public/", None, 200, &cookie).await;
    as_user(&public, secret, None, 200, &cookie).await;
    as_user(&public, secret, None, 200, &cookie).await;
    call(&public, "/blog/secret/?from=inn", None, 200).await;
    let body = hit(&mut rx).await.2;
    assert_eq!(body["activity"], "private_read");
    assert_eq!(body["message"], "비공개 · INN · 미확인");
    let both = "/blog/both/";
    let cookie = open(&public, &admin, root, both).await;
    let locked = as_user(&public, both, None, 200, &cookie).await;
    assert!(!locked.contains("Private and locked"));
    let failed = as_user(&public, both, Some("password=bad"), 403, &cookie).await;
    assert!(!failed.contains("Private and locked"));
    let granted = as_user(&public, both, Some("password=P%40ssw0rd"), 200, &cookie).await;
    assert!(granted.contains("Private and locked"));
    let body = hit(&mut rx).await.2;
    assert_eq!(body["activity"], "password_read");
    assert_eq!(body["event"], "protected_read");
    assert_eq!(body["message"], "비공개 · INN · 미확인");
    as_user(&public, both, Some("password=bad"), 403, &cookie).await;
    assert_eq!(hit(&mut rx).await.2["activity"], "password_failed");
    assert_eq!(
        log(root),
        [
            "public_read:0:missing:direct:unknown",
            "private_read:1:inn:inn:unknown",
            "private_read:1:missing:direct:unknown",
            "private_read:1:missing:direct:unknown",
            "protected_view:1:inn:inn:unknown",
            "password_failed:1:inn:inn:unknown",
            "password_read:1:inn:inn:unknown",
            "password_failed:1:missing:direct:unknown"
        ]
    );
    task.abort();
}

#[tokio::test]
async fn b154_all_activities_preserve_counters_and_do_not_store_raw_headers() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (addr, mut rx, task) = stub().await;
    let (public, admin) = fixture(root, addr);
    save(
        &admin,
        root,
        custom(json!([{"when":"any"},{"when":"article"}])),
        200,
    )
    .await;
    call(&public, "/blog/draft/", None, 404).await;
    call(&public, "/blog/missing/", Some("password=bad"), 404).await;
    call(&public, "/blog/public/", Some("password=bad"), 405).await;
    call(&public, "/rss.xml", None, 200).await;
    let req = Request::builder()
        .method("HEAD")
        .uri("/blog/secret/")
        .body(Body::empty())
        .unwrap();
    assert_eq!(public.clone().oneshot(req).await.unwrap().status(), 200);
    let req = Request::builder()
        .uri("/?from=inn")
        .header("user-agent", "Mozilla/5.0 sentinel")
        .header("sec-fetch-site", "cross-site")
        .extension(ConnectInfo("127.0.0.1:2234".parse::<SocketAddr>().unwrap()))
        .body(Body::empty())
        .unwrap();
    assert_eq!(public.clone().oneshot(req).await.unwrap().status(), 200);
    for (path, form, status) in [
        ("/blog/public/", None, 200),
        ("/blog/secret/", None, 200),
        ("/blog/locked/", None, 200),
        ("/blog/locked/", Some("password=sentinel"), 403),
        ("/blog/locked/", Some("password=P%40ssw0rd"), 200),
    ] {
        call(&public, path, form, status).await;
    }
    let link = call(
        &admin,
        "/shares/",
        Some("label=test&days=3&password=P%40ssw0rd"),
        200,
    )
    .await
    .replace("&#x2f;", "/")
    .replace("&#x2F;", "/");
    let token = link
        .split_once("/_share/#")
        .unwrap()
        .1
        .split('"')
        .next()
        .unwrap();
    let grant = response_as(
        &public,
        "/_share/",
        Some(&format!("token={token}")),
        303,
        "",
    )
    .await;
    let cookie = grant.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap();
    as_user(&public, "/blog/locked/", None, 200, cookie).await;
    assert_eq!(
        log(root),
        [
            "page_view:-:withheld:direct:browser",
            "public_read:0:missing:direct:unknown",
            "private_read:1:missing:direct:unknown",
            "protected_view:0:missing:direct:unknown",
            "password_failed:0:missing:direct:unknown",
            "password_read:0:missing:direct:unknown",
            "shared_read:0:missing:direct:unknown"
        ]
    );
    let db = rusqlite::Connection::open(root.join("data/blog.sqlite3")).unwrap();
    let counts: (i64, i64) = db
        .query_row(
            "SELECT (SELECT sum(views) FROM region_views),(SELECT sum(views) FROM post_views)",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(counts, (4, 4));
    for expected in [
        "page_view",
        "public_read",
        "private_read",
        "protected_view",
        "password_failed",
        "password_read",
        "shared_read",
    ] {
        let payload = hit(&mut rx).await.2;
        assert_eq!(payload["activity"], expected);
        absent(
            &payload.to_string(),
            &[
                "sentinel",
                "P@ssw0rd",
                "Article body",
                token,
                "127.0.0.1",
                "PrivateTitle",
                "/blog/",
            ],
        );
    }
    assert!(rx.is_empty());
    task.abort();
}

#[tokio::test]
async fn b154_upgrades_existing_rows_without_guessing_their_scope_or_client() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("data/blog.sqlite3");
    fs::create_dir(root.join("data")).unwrap();
    let db = rusqlite::Connection::open(&file).unwrap();
    db.execute_batch("CREATE TABLE visit_log(id INTEGER PRIMARY KEY,visited_at INTEGER,ip TEXT,country TEXT,country_code TEXT,region TEXT,city TEXT,latitude REAL,longitude REAL,path TEXT,post_id TEXT,title TEXT,kind TEXT,referrer TEXT);
        INSERT INTO visit_log(id,visited_at,ip,country,city,path,title,kind,referrer)
            VALUES (45,1000,'192.0.2.1','Country','City','/blog/public/','Old heading','post','direct')").unwrap();
    drop(db);
    let addr = "127.0.0.1:9".parse().unwrap();
    let (public, admin) = fixture(root, addr);
    let req = Request::builder()
        .uri("/b%6Cog/secret/?from=inn")
        .header("user-agent", "Mozilla/5.0 Chrome/1.0")
        .header("referer", "inn")
        .header("cookie", format!("innk_visit={}", Uuid::new_v4()))
        .extension(ConnectInfo("127.0.0.1:1234".parse::<SocketAddr>().unwrap()))
        .body(Body::empty())
        .unwrap();
    assert_eq!(public.clone().oneshot(req).await.unwrap().status(), 200);
    drop((public, admin));
    drop(fixture(root, addr));
    let db = rusqlite::Connection::open(&file).unwrap();
    let old:i64=db.query_row(
        "SELECT count(*) FROM visit_log WHERE id=45 AND visited_at=1000 AND title='Old heading'
          AND referrer='direct' AND activity IS NULL AND source_kind IS NULL AND client IS NULL AND is_private IS NULL",
        [], |r| r.get(0)).unwrap();
    assert_eq!(old, 1);
    let new: i64 = db
        .query_row(
            "SELECT count(*) FROM visit_log WHERE activity='private_read' AND source_kind='invalid'
            AND referrer='direct' AND client='browser' AND is_private=1 AND path='/blog/secret/'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(new, 1);
}

// B157. Upgrade a B154 log twice and verify the exact values stored for real HTTP requests.
#[tokio::test]
async fn b157_existing_bots_stay_unattributed_and_only_known_program_names_are_stored() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("data/blog.sqlite3");
    fs::create_dir(root.join("data")).unwrap();
    let db = rusqlite::Connection::open(&file).unwrap();
    db.execute_batch("CREATE TABLE visit_log(id INTEGER PRIMARY KEY,visited_at INTEGER,ip TEXT,country TEXT,country_code TEXT,region TEXT,city TEXT,latitude REAL,longitude REAL,path TEXT,post_id TEXT,title TEXT,kind TEXT,referrer TEXT,activity TEXT,is_private INTEGER,source_kind TEXT,client TEXT);
        INSERT INTO visit_log(id,visited_at,ip,path,kind,client)
            VALUES (45,1000,'192.0.2.1','/blog/public/','post','bot')").unwrap();
    drop(db);
    let addr = "127.0.0.1:9".parse().unwrap();
    let (public, admin) = fixture(root, addr);
    for (method, url, agent, status) in [
        ("HEAD", "/blog/public/", "curl/123", 200),
        ("GET", "/blog/absent/", "GPTBot/123", 404),
        (
            "GET",
            "/blog/public/",
            "Mozilla/5.0 (compatible; gOOGLEbot/123; +https://secret.invalid/?token=private)",
            200,
        ),
        ("GET", "/blog/public/", "UndisclosedCompanyBot/123", 200),
        ("GET", "/blog/public/", "Mozilla/5.0 Chrome/123", 200),
        ("GET", "/blog/public/", "MyPrivateApp/123", 200),
        ("GET", "/blog/public/", "KAKAOTALK-SCRAP/123", 200),
    ] {
        let req = Request::builder()
            .method(method)
            .uri(url)
            .header("user-agent", agent)
            .extension(ConnectInfo("127.0.0.1:1234".parse::<SocketAddr>().unwrap()))
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            public.clone().oneshot(req).await.unwrap().status(),
            status,
            "{url}"
        );
    }
    drop((public, admin));
    drop(fixture(root, addr));
    let db = rusqlite::Connection::open(file).unwrap();
    assert!(!db.column_exists(None, "visit_log", "client_match").unwrap());
    let mut statement = db
        .prepare("SELECT client,client_name FROM visit_log ORDER BY id")
        .unwrap();
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
        })
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    let values: Vec<_> = rows
        .iter()
        .map(|(kind, name)| (kind.as_str(), name.as_deref()))
        .collect();
    assert_eq!(
        values,
        [
            ("bot", None),
            ("bot", Some("Googlebot")),
            ("bot", None),
            ("browser", None),
            ("other", None),
            ("bot", Some("카카오톡 미리보기")),
        ]
    );
    assert_eq!(
        db.query_row("SELECT visited_at FROM visit_log WHERE id=45", [], |row| {
            row.get::<_, i64>(0)
        })
        .unwrap(),
        1000
    );
}

// B158. Only the detail row may contain a raw User-Agent. The alert, response,
// aggregate-only mode, old visits and unsupported headers must stay independent.
#[tokio::test]
async fn b158_user_agent_scope_and_notification_isolation() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (addr, mut rx, task) = stub().await;
    let bot = "Mozilla/5.0 (compatible; Googlebot/2.1; +https://example.invalid/private-ua)";
    let browser = "Mozilla/5.0 Chrome/133.0 private-ua";
    let cfg = root.join("config.toml");
    drop(fixture(root, addr));
    let initial = fs::read_to_string(&cfg).unwrap();
    let sample = |raw: &str| {
        Request::builder()
            .uri("/blog/public/")
            .header("user-agent", raw)
            .header("referer", "https://origin.test/private-referrer")
            .extension(ConnectInfo("127.0.0.1:1234".parse::<SocketAddr>().unwrap()))
            .body(Body::empty())
            .unwrap()
    };
    for (settings, agents) in [
        ("visit_details=true", vec![bot]),
        (
            "visit_details=true\nvisit_user_agent='bots'",
            vec![bot, browser],
        ),
        (
            "visit_details=false\nvisit_user_agent='all'",
            vec![bot, browser],
        ),
        (
            "visit_details=true\nvisit_user_agent='all'\nvisit_referrer='full'",
            vec![browser, bot, ""],
        ),
    ] {
        fs::write(&cfg, initial.replace("visit_details=true", settings)).unwrap();
        let (public, admin) = notifications_site(root, addr, false);
        let notify = settings.starts_with("visit_details=true\nvisit_user_agent='all'");
        if notify {
            save(&admin, root, custom(json!([{"when":"any"}])), 200).await;
        }
        for ua in agents {
            let res = public.clone().oneshot(sample(ua)).await.unwrap();
            assert_eq!(res.status(), 200);
            let body = axum::body::to_bytes(res.into_body(), 1024 * 1024)
                .await
                .unwrap();
            assert!(!String::from_utf8_lossy(&body).contains("private-ua"));
            if notify {
                let (_, _, payload) = hit(&mut rx).await;
                absent(
                    &payload.to_string(),
                    &["private-ua", "private-referrer", "Googlebot", "Chrome/133"],
                );
            }
        }
    }
    let db = rusqlite::Connection::open(root.join("data/blog.sqlite3")).unwrap();
    // B159. The three notifications above received no URL despite detailed logging.
    assert_eq!(db.query_row("SELECT count(*) FROM visit_log WHERE referrer_url='https://origin.test/private-referrer'", [], |r| r.get::<_,i64>(0)).unwrap(), 3);
    let mut stmt = db
        .prepare("SELECT user_agent FROM visit_log ORDER BY id")
        .unwrap();
    let values = stmt
        .query_map([], |row| row.get::<_, Option<String>>(0))
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(
        values.iter().map(Option::as_deref).collect::<Vec<_>>(),
        [None, Some(bot), None, Some(browser), Some(bot), None]
    );
    assert_eq!(
        db.query_row("SELECT sum(views) FROM region_views", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        8
    );
    fs::write(&cfg, format!("visit_user_agent='unsupported'\n{initial}")).unwrap();
    assert!(Config::load(cfg.to_str().unwrap()).is_err());
    task.abort();
}

// B151/B152. A one-shot Telegram test is independent of live delivery. The
// server must apply an enable-only edit without replaying the visit ledger.
#[tokio::test]
async fn b151_test_while_off_then_enable_protected_and_private_except_inn() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (addr, mut rx, task) = stub().await;
    let (public, admin) = fixture(root, addr);
    let mut channel = telegram();
    channel["enabled"] = json!(false);
    channel["include_title"] = json!(true);
    channel["include_ip"] = json!(true);
    channel["include_location"] = json!(true);
    channel["message"] =
        json!("{{event}} {{title}} {{ip}} {{country}} {{region}} {{city}} {{time}}");
    channel["events"] = json!([]);
    channel["rules"] = json!([
        {"when":"any","scope":"protected","source":"not_inn"},
        {"when":"any","scope":"private","source":"not_inn"}
    ]);
    let saved = save(&admin, root, channel, 200).await;
    let mut edit = saved["channels"][0].clone();
    edit["target"] = json!({"kind":"telegram"});
    let test =
        json!({"kind":"test","revision":saved["revision"],"channel":edit,"event":"protected_view"});
    assert_eq!(api(&admin, root, test, 200).await["sent"], true);
    assert!(
        hit(&mut rx).await.2["text"]
            .as_str()
            .unwrap()
            .contains("203.0.113.42")
    );
    assert_eq!(api(&admin, root, json!({"kind":"list"}), 200).await, saved);
    let path = "/blog/locked/";
    let visit = |form: &str| {
        Request::builder()
            .method(if form.is_empty() { "GET" } else { "POST" })
            .uri(path)
            .header("host", "blog.example")
            .header("referer", "https://blog.example/blog/")
            .header("content-type", "application/x-www-form-urlencoded")
            .extension(ConnectInfo(
                "127.0.0.1:12345".parse::<SocketAddr>().unwrap(),
            ))
            .body(Body::from(form.to_owned()))
            .unwrap()
    };
    for form in ["", "password=P%40ssw0rd"] {
        assert_eq!(
            public.clone().oneshot(visit(form)).await.unwrap().status(),
            200
        );
    }
    assert_eq!(log(root).len(), 2);
    assert!(log(root).iter().all(|l| l.contains(":internal:")));
    assert!(rx.is_empty());

    edit["enabled"] = json!(true);
    let on = save(&admin, root, edit, 200).await;
    let mut expected = saved["channels"].clone();
    expected[0]["enabled"] = json!(true);
    assert_eq!(on["channels"], expected);
    let cookie = open(&public, &admin, root, path).await;
    as_user(&public, path, None, 200, &cookie).await;
    assert!(log(root).last().unwrap().contains(":inn:"));
    assert!(
        tokio::time::timeout(Duration::from_millis(150), rx.recv())
            .await
            .is_err()
    );

    for (form, label) in [
        ("", "보호 글 접근"),
        ("password=P%40ssw0rd", "보호 글 열람"),
    ] {
        assert_eq!(
            public.clone().oneshot(visit(form)).await.unwrap().status(),
            200
        );
        let body = hit(&mut rx).await.2;
        assert_eq!(body["chat_id"], CHAT);
        let msg = body["text"].as_str().unwrap();
        assert!(msg.starts_with(label) && msg.contains("127.0.0.1 로컬 미확인 내부 네트워크"));
    }
    call(&public, "/blog/secret/", None, 200).await;
    assert!(
        hit(&mut rx).await.2["text"]
            .as_str()
            .unwrap()
            .starts_with("비공개 글 열람")
    );
    task.abort();
}
