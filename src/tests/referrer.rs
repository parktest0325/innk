//! B147. Exercise the entire router rather than saving the incoming URL to SQLite.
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
