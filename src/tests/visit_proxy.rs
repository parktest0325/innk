//! B145. Trust policy, then the real HTML -> SQLite pipeline.
use super::*;
use crate::visit_proxy::Settings;
use axum::{extract::ConnectInfo, http::HeaderMap};
use sha2::{Digest, Sha256};
use std::net::{IpAddr, SocketAddr};

const PUBLIC: &str = "https://blog.example.org";
const GATEWAY: &str = "172.17.0.1";
const PROXIES: &str = r#"trusted_ips = ["::ffff:172.17.0.1", "2001:db8::7"]"#;

fn settings(extra: &str) -> Settings {
    let mut config: Settings = toml::from_str(&format!("{PROXIES}\n{extra}")).unwrap();
    config.validate().unwrap();
    config
}

fn forwarded(chain: &str) -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert("host", "BLOG.Example.org:443".parse().unwrap());
    h.insert("x-forwarded-proto", "https".parse().unwrap());
    h.insert("x-forwarded-for", chain.parse().unwrap());
    h
}

fn resolve(config: &Settings, h: &HeaderMap) -> String {
    config
        .client_ip(GATEWAY.parse().unwrap(), h, PUBLIC)
        .to_string()
}

#[test]
fn b145_from_the_right_only_and_never_trust_an_unconfigured_peer() {
    let config = settings("");
    let mut h = forwarded("192.0.2.1, 203.0.113.8, 2001:db8::7");
    h.insert("x-real-ip", "192.0.2.44".parse().unwrap());
    h.insert("cf-connecting-ip", "192.0.2.77".parse().unwrap());
    assert_eq!(resolve(&config, &h), "203.0.113.8");
    let direct: IpAddr = "172.17.0.2".parse().unwrap();
    assert_eq!(config.client_ip(direct, &h, PUBLIC), direct);
    h.append("x-forwarded-for", "10.20.30.40".parse().unwrap());
    assert_eq!(resolve(&config, &h), "10.20.30.40");
    h.append(
        "x-forwarded-for",
        " 2001:db8:9::1 , 2001:db8::7".parse().unwrap(),
    );
    assert_eq!(resolve(&config, &h), "2001:db8:9::1");
    h.append("x-forwarded-for", "::ffff:192.0.2.4".parse().unwrap());
    assert_eq!(resolve(&config, &h), "192.0.2.4");
    assert_eq!(
        config
            .client_ip("::ffff:172.17.0.1".parse().unwrap(), &h, PUBLIC)
            .to_string(),
        "192.0.2.4"
    );
}

#[test]
fn b145_reject_malformed_unanchored_or_ambiguous_chains() {
    let config = settings(r#"header = "x-forwarded-for""#);
    for bad in [
        "",
        "unknown",
        "192.0.2.2,",
        "192.0.2.2, bad, 2001:db8::7",
        "2001:db8::7",
        "192.0.2.2, 0.0.0.0",
        "192.0.2.2, ::",
        "192.0.2.2, 255.255.255.255",
        "192.0.2.2, 224.0.0.1",
        "192.0.2.2, 10.0.0.1:99999",
    ] {
        assert_eq!(resolve(&config, &forwarded(bad)), GATEWAY);
    }
    let long = format!("192.0.2.2{}", ", 172.17.0.1".repeat(32));
    assert_eq!(resolve(&config, &forwarded(&long)), GATEWAY);
    for (key, value) in [
        ("host", "192.168.1.10:41899"),
        ("host", "blog.example.org.attacker.example"),
        ("x-forwarded-proto", "http"),
        ("x-forwarded-proto", "https,http"),
    ] {
        let mut h = forwarded("192.0.2.1");
        h.append(key, value.parse().unwrap());
        assert_eq!(resolve(&config, &h), GATEWAY);
        h.insert(key, value.parse().unwrap());
        assert_eq!(resolve(&config, &h), GATEWAY);
        h.remove(key);
        assert_eq!(resolve(&config, &h), GATEWAY);
    }
}

#[test]
fn b145_secret_and_explicit_real_ip_header() {
    let key = "test-only-unique-proxy-token";
    let hash = Sha256::digest(key.as_bytes());
    let config = settings(&format!(
        "header = \"x-real-ip\"\ntoken_sha256 = \"{hash:X}\""
    ));
    let mut h = forwarded("192.0.2.1");
    h.insert("x-real-ip", "203.0.113.4".parse().unwrap());
    assert_eq!(resolve(&config, &h), GATEWAY);
    h.insert("x-innk-proxy-token", "wrong".parse().unwrap());
    assert_eq!(resolve(&config, &h), GATEWAY);
    h.insert("x-innk-proxy-token", key.parse().unwrap());
    assert_eq!(resolve(&config, &h), "203.0.113.4");
    h.append("x-innk-proxy-token", key.parse().unwrap());
    assert_eq!(resolve(&config, &h), GATEWAY);
    h.insert("x-innk-proxy-token", key.parse().unwrap());
    h.append("x-real-ip", "192.0.2.9".parse().unwrap());
    assert_eq!(resolve(&config, &h), GATEWAY);
    h.remove("x-real-ip");
    assert_eq!(resolve(&config, &h), GATEWAY);
}

#[test]
fn b145_bad_proxy_configuration_fails_at_startup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let base = fs::read_to_string("config.example.toml").unwrap();
    for bad in [
        "trusted_ips = []",
        "trusted_ips = ['0.0.0.0']",
        "trusted_ips = ['::']",
        "trusted_ips = ['192.0.2.1/0']",
        "trusted_ips = ['*']",
        "trusted_ips = ['127.0.0.1']\nheader = 'any'",
        "trusted_ips = ['127.0.0.1']\ntoken_sha256 = 'not a digest'",
    ] {
        fs::write(&path, format!("{base}\n[visit_proxy]\n{bad}")).unwrap();
        assert!(Config::load(path.to_str().unwrap()).is_err(), "{bad}");
    }
    fs::write(&path, format!("{base}\n[visit_proxy]\n{PROXIES}")).unwrap();
    assert!(
        Config::load(path.to_str().unwrap())
            .unwrap()
            .visit_proxy
            .is_some()
    );
}

// B145. Neither a forwarded chain nor a proxy credential should reach storage or HTML.
#[tokio::test]
async fn b145_forwarded_html_unlock_and_geoip_reach_visit_log() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("stats.sqlite3");
    let mut config = Config::load("config.example.toml").unwrap();
    config.content_dir = dir.path().join("content");
    config.database = Some(db.clone());
    config.visit_details = Some(true);
    config.base_url = PUBLIC.to_owned();
    config.visit_proxy = Some(settings(""));
    config.post_password_hash = Some(hash().to_owned());
    let mmdb = Path::new("data/city.mmdb");
    config.geoip_db = mmdb.is_file().then(|| mmdb.to_owned());
    write(
        &config.content_dir,
        "locked.md",
        "title: Lock\nvisibility: public\nprotected: true",
        "InsideLock",
    );
    write(
        &config.content_dir,
        "open.md",
        "title: Open\nvisibility: public",
        "Readable",
    );
    write(
        &config.content_dir,
        "hidden.md",
        "title: SecretBlogTitle\nvisibility: private",
        "SecretBlogBody",
    );
    let (app, _) = web::routers(
        config,
        theme::Theme::load(Path::new("themes/default")).unwrap(),
    )
    .unwrap();

    for (method, path, body, code, ip) in [
        ("GET", "/blog/?q=SensitiveSearch", "", 200, "8.8.8.8"),
        ("GET", "/blog/open/", "", 200, "2001:db8::10"),
        ("GET", "/blog/locked/", "", 200, "192.168.7.2"),
        (
            "POST",
            "/blog/locked/",
            "password=incorrect",
            403,
            "192.0.2.23",
        ),
        (
            "POST",
            "/blog/locked/",
            "password=P%40ssw0rd",
            200,
            "8.8.8.8",
        ),
        ("HEAD", "/blog/open/", "", 200, "8.8.8.8"),
        ("GET", "/rss.xml", "", 200, "8.8.8.8"),
        ("GET", "/style.css", "", 200, "8.8.8.8"),
        ("GET", "/absent/", "", 404, "8.8.8.8"),
    ] {
        let mut request = Request::builder()
            .uri(path)
            .extension(ConnectInfo(
                "172.17.0.1:4000".parse::<SocketAddr>().unwrap(),
            ))
            .method(method)
            .body(Body::from(body))
            .unwrap();
        let headers = request.headers_mut();
        *headers = forwarded(&format!("192.0.2.90, {ip}, 2001:db8::7"));
        headers.insert("x-innk-proxy-token", "not-for-display".parse().unwrap());
        if method == "POST" {
            headers.insert(
                header::CONTENT_TYPE,
                "application/x-www-form-urlencoded".parse().unwrap(),
            );
        }
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), code, "{method} {path}");
        let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        absent(
            &html,
            &[
                "192.0.2.90",
                GATEWAY,
                ip,
                "not-for-display",
                "SecretBlogTitle",
                "SecretBlogBody",
            ],
        );
        assert_eq!(html.contains("InsideLock"), method == "POST" && code == 200);
    }
    let db = rusqlite::Connection::open(db).unwrap();
    let rows = db
        .prepare("SELECT ip || ' ' || path || ' ' || kind FROM visit_log ORDER BY id")
        .unwrap()
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(
        rows,
        [
            "8.8.8.8 /blog/ page",
            "2001:db8::10 /blog/open/ post",
            "192.168.7.2 /blog/locked/ locked",
            "192.0.2.23 /blog/locked/ locked", // B152. Failed password attempt.
            "8.8.8.8 /blog/locked/ unlock",
        ]
    );
    let totals = db
        .query_row(
            "SELECT (SELECT sum(views) FROM region_views),
                (SELECT sum(views) FROM post_views),
                (SELECT count(latitude) FROM visit_log WHERE ip='8.8.8.8')",
            [],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(totals, (3, 2, if mmdb.is_file() { 2 } else { 0 }));
}
