//! B147, B159. Exercise the entire router and the private, opt-in detail log.
use super::*;
use axum::extract::ConnectInfo;

#[tokio::test]
async fn b147_origin_only_and_no_backfill() -> Result<()> {
    let root = tempfile::tempdir()?;
    let db = root.path().join("visits.sqlite3");
    write(
        root.path(),
        "note.md",
        "title: Note\nvisibility: public",
        "Body",
    );
    let app = |details| {
        let mut cfg = Config::load("config.example.toml").unwrap();
        cfg.database = Some(db.clone());
        cfg.content_dir = root.path().into();
        cfg.base_url = "https://blog.example".into();
        cfg.visit_details = Some(details);
        web::routers(
            cfg,
            theme::Theme::load(Path::new("themes/default")).unwrap(),
        )
        .unwrap()
        .0
    };
    let public = app(true);
    let secret = "hide-this-sentinel";
    let long = format!("https://long.example/{}", "a".repeat(4100));
    let records: &[(&[&str], &str, &str)] = &[
        (&[], "none", "direct"),
        (&[], "same-origin", "internal"),
        (
            &["https://BLOG.example:443/private/path"],
            "same-origin",
            "internal",
        ),
        (
            &["https://Search.Example:443/q/hide-this-sentinel?pw=hide-this-sentinel#key"],
            "cross-site",
            "https://search.example",
        ),
        (
            &["http://other.example:8080/abc"],
            "cross-site",
            "http://other.example:8080",
        ),
        (
            &["https://[2001:db8::3]/xyz"],
            "cross-site",
            "https://[2001:db8::3]",
        ),
        (
            &["https://user:hide-this-sentinel@example.org/path"],
            "cross-site",
            "direct",
        ),
        (&["file:///hidden"], "cross-site", "direct"),
        (&["javascript:alert(1)"], "cross-site", "direct"),
        (&["//site.example/"], "cross-site", "direct"),
        (
            &["https://a.example/", "https://b.example/"],
            "cross-site",
            "direct",
        ),
        (&[&long], "cross-site", "direct"),
    ];
    for (headers, site, _) in records {
        let mut req = Request::builder()
            .extension(ConnectInfo("127.0.0.1:1234".parse::<SocketAddr>()?))
            .uri("/blog/note/?q=hide-this-sentinel")
            .header("sec-fetch-site", *site);
        for value in *headers {
            req = req.header(header::REFERER, *value);
        }
        let result = public.clone().oneshot(req.body(Body::empty())?).await?;
        assert_eq!(result.status(), 200);
        assert_eq!(result.headers()[header::REFERRER_POLICY], "no-referrer");
        absent(
            &String::from_utf8(to_bytes(result.into_body(), 1024 * 1024).await?.to_vec())?,
            &[secret, "search.example"],
        );
    }
    drop(public);
    let disabled = app(false);
    let req = Request::builder()
        .extension(ConnectInfo("127.0.0.1:1234".parse::<SocketAddr>()?))
        .uri("/")
        .header(header::REFERER, "https://not-recorded.example/");
    assert_eq!(
        disabled
            .clone()
            .oneshot(req.body(Body::empty())?)
            .await?
            .status(),
        200
    );
    drop(disabled);
    let conn = rusqlite::Connection::open(&db)?;
    let rows: Vec<String> = conn
        .prepare("SELECT referrer FROM visit_log ORDER BY id")?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    assert_eq!(rows, records.iter().map(|r| r.2).collect::<Vec<_>>());
    drop(conn);
    absent(
        &String::from_utf8_lossy(&fs::read(db)?),
        &[secret, "not-recorded.example"],
    );
    Ok(())
}

// B159. A visitor can supply arbitrary header text. Only the sanitized external
// address may reach the private row. The browser's actual request URL stays out.
#[tokio::test]
async fn b159_external_referrer_detail_is_opt_in_and_bounded() -> Result<()> {
    let root = tempfile::tempdir()?;
    let database = root.path().join("visits.sqlite3");
    write(
        root.path(),
        "post.md",
        "title: Public\nvisibility: public",
        "Page",
    );
    let load = |setting: &str, details: bool| -> Result<_> {
        let mut cfg = Config::load("config.example.toml")?;
        cfg.visit_referrer = serde_json::from_value(serde_json::json!(setting))?;
        cfg.database = Some(database.clone());
        cfg.content_dir = root.path().into();
        cfg.base_url = "https://blog.example".into();
        cfg.visit_details = Some(details);
        Ok(web::routers(cfg, theme::Theme::load(Path::new("themes/default"))?)?.0)
    };
    let url = "https://Search.Example:443/posts/one?x=1&%70W=hidden-data&x=2&q=a%20b&accessToken=hidden-data;api_key=hidden-data#hidden-data";
    let full =
        "https://search.example/posts/one?x=1&%70W=***&x=2&q=a%20b&accessToken=***;api_key=***";
    let long = format!("https://search.example/path?{}", "z".repeat(4096));
    let cases: &[(&str, &[&str], &str, Option<&str>)] = &[
        ("origin", &[url], "https://search.example", None),
        (
            "path",
            &[url],
            "https://search.example",
            Some("https://search.example/posts/one"),
        ),
        ("full", &[url], "https://search.example", Some(full)),
        (
            "full",
            &["http://origin.test:8080/post?a=b&c#x"],
            "http://origin.test:8080",
            Some("http://origin.test:8080/post?a=b&c"),
        ),
        (
            "full",
            &["https://example.org/"],
            "https://example.org",
            Some("https://example.org/"),
        ),
        (
            "full",
            &["https://blog.example/blog/hidden-data/"],
            "internal",
            None,
        ),
        (
            "full",
            &["https://user:hidden-data@origin.example/p/"],
            "direct",
            None,
        ),
        ("full", &[&long], "direct", None),
        ("full", &[url, url], "direct", None),
        ("full", &["javascript:hidden-data"], "direct", None),
        (
            "full",
            &[
                "https://ref.example/a?next=https%3A%2F%2Fid.example%2F%3Ftoken%3Dhidden-data&page=3",
            ],
            "https://ref.example",
            Some("https://ref.example/a?next=***&page=3"),
        ),
        (
            "full",
            &[
                "https://ref.example/path?code=hidden-data&item=1&secret=hidden-data&item=two+words&x=2%2F3",
            ],
            "https://ref.example",
            Some("https://ref.example/path?code=***&item=1&secret=***&item=two+words&x=2%2F3"),
        ),
        ("full", &[], "direct", None),
    ];
    for (mode, headers, _, _) in cases {
        let mut req = Request::builder()
            .uri("/blog/post/?pw=hidden-data")
            .extension(ConnectInfo("127.0.0.1:1234".parse::<SocketAddr>()?));
        for value in *headers {
            req = req.header(header::REFERER, *value);
        }
        let response = load(mode, true)?.oneshot(req.body(Body::empty())?).await?;
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()[header::REFERRER_POLICY], "no-referrer");
        absent(
            &String::from_utf8(to_bytes(response.into_body(), 1024 * 1024).await?.to_vec())?,
            &["hidden-data", "search.example", "origin.test"],
        );
    }
    let req = Request::builder()
        .uri("/")
        .header(header::REFERER, url)
        .extension(ConnectInfo("127.0.0.1:1234".parse::<SocketAddr>()?));
    assert_eq!(
        load("full", false)?
            .oneshot(req.body(Body::empty())?)
            .await?
            .status(),
        200
    );
    let conn = rusqlite::Connection::open(&database)?;
    let rows: Vec<(String, Option<String>)> = conn
        .prepare("SELECT referrer,referrer_url FROM visit_log ORDER BY id")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    assert_eq!(rows.len(), cases.len());
    for ((origin, address), (_, _, expected, detail)) in rows.iter().zip(cases) {
        assert_eq!(origin, expected);
        assert_eq!(address.as_deref(), *detail);
    }
    drop(conn);
    absent(
        &String::from_utf8_lossy(&fs::read(&database)?),
        &["hidden-data"],
    );
    assert!(load("unknown", true).is_err());
    Ok(())
}
