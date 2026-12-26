//! B73, B84, B181, B188. Test the actual article and attachment responses.
use super::*;
use axum::response::Response;

pub(super) fn snapshot_url(page: &str) -> &str {
    let prefix = "href=\"/_inn/snapshot/";
    let at = page.find(prefix).expect("missing snapshot URL") + 6;
    let url = page[at..].split('"').next().unwrap();
    assert_eq!(url.len(), snapshot::PREFIX.len() + 32);
    assert!(page.contains("target=\"_blank\" rel=\"noopener noreferrer\""));
    absent(
        page,
        &[
            "download=\"snapshot.html\"",
            "data:application/octet-stream",
            "보관본 내려받기",
        ],
    );
    url
}

async fn visit(app: &Router, url: &str, pw: Option<&str>) -> (String, String) {
    let req = if let Some(pw) = pw {
        Request::post(url)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(format!("password={pw}")))
    } else {
        Request::get(url).body(Body::empty())
    };
    let res = app.clone().oneshot(req.unwrap()).await.unwrap();
    assert_eq!(res.status(), 200);
    let cookie = res
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|v| v.to_str().unwrap())
        .find(|c| c.contains("_snapshot="))
        .unwrap()
        .to_owned();
    let body = String::from_utf8(
        to_bytes(res.into_body(), 512 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(cookie.contains(&format!(
        "; Path={}; Max-Age=1800; HttpOnly; SameSite=Strict",
        snapshot_url(&body)
    )));
    (body, cookie.split(';').next().unwrap().to_owned())
}

pub(super) async fn capture(app: &Router, url: &str, cookie: &str, status: u16) -> Response {
    let req = Request::get(url)
        .header(header::COOKIE, cookie)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), status);
    if status == 200 {
        let h = res.headers();
        assert_eq!(h[header::CONTENT_TYPE], "text/html; charset=utf-8");
        assert_eq!(h[header::CONTENT_DISPOSITION], "inline");
        assert_eq!(h[header::CACHE_CONTROL], "private, no-store");
        assert_eq!(h[header::REFERRER_POLICY], "no-referrer");
        assert_eq!(h[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
        assert_eq!(h["cross-origin-resource-policy"], "same-origin");
        assert_eq!(h["x-robots-tag"], "noindex, nofollow, noarchive");
        let policy = h[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
        for part in [
            "sandbox",
            "default-src 'none'",
            "base-uri 'none'",
            "form-action 'none'",
            "img-src data:",
            "frame-ancestors 'none'",
        ] {
            assert!(policy.split("; ").any(|directive| directive == part));
        }
        absent(
            policy,
            &[
                "'self'",
                "allow-scripts",
                "allow-same-origin",
                "https:",
                "connect-src",
            ],
        );
        assert_eq!(
            h.contains_key(header::SET_COOKIE),
            cookie.contains("_snapshot=")
        );
    } else {
        assert!(!res.headers().contains_key(header::SET_COOKIE));
    }
    res
}

pub(super) async fn bytes(app: &Router, url: &str, cookie: &str) -> Vec<u8> {
    let res = capture(app, url, cookie, 200).await;
    to_bytes(res.into_body(), 512 * 1024)
        .await
        .unwrap()
        .to_vec()
}

// B73. Snapshots use exactly the same access check as the document, including direct links.
#[tokio::test]
async fn b73_wayback_link_is_scoped_to_the_article() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let (dir, router) = fixture();
    let html = b"<!-- INN Wayback v3 -->\n<html>offline copy</html>";
    let data = STANDARD.encode(html);
    let link = "[Archived snapshot](./snapshot.html) [repeat](./snapshot.html) [bad](data:application/octet-stream;base64,QQ==)";
    for (slug, access) in [
        ("hidden", "visibility: private".to_owned()),
        (
            "locked",
            format!("visibility: public\npassword_hash: {}", hash()),
        ),
        ("draft", "visibility: draft".to_owned()),
    ] {
        write(
            dir.path(),
            &format!("archive/{slug}/index.md"),
            &format!("title: B73-{slug}\n{access}"),
            link,
        );
        fs::write(
            dir.path().join(format!("archive/{slug}/snapshot.html")),
            html,
        )
        .unwrap();
    }
    let locked = "/blog/archive/locked/";
    let hidden = "/blog/archive/hidden/";
    for route in ["/", "/blog/", "/rss.xml", "/sitemap.xml", locked] {
        absent(
            &request(&router, route, None, 200).await,
            &["B73-hidden", "B73-draft", &data, snapshot::PREFIX],
        );
    }
    absent(
        &request(&router, locked, Some("wrong"), 403).await,
        &[&data, snapshot::PREFIX],
    );
    let (hidden_page, cookie) = visit(&router, hidden, None).await;
    let (locked_page, ticket) = visit(&router, locked, Some("P@ssw0rd")).await;
    for (page, auth, other) in [
        (&hidden_page, &cookie, &ticket),
        (&locked_page, &ticket, &cookie),
    ] {
        assert!(page.contains(">Archived snapshot</a>"));
        assert_eq!(page.matches(snapshot::PREFIX).count(), 1);
        absent(
            page,
            &["<html>offline", "base64,QQ==", &data, ">repeat</a>"],
        );
        let url = snapshot_url(page);
        capture(&router, url, "", 404).await;
        capture(&router, url, other, 404).await;
        assert_eq!(bytes(&router, url, auth).await, html);
    }
    for route in [
        "/blog/archive/draft/",
        "/blog/archive/hidden/snapshot.html",
        "/archive/hidden/snapshot.html",
    ] {
        absent(&request(&router, route, None, 404).await, &[&data]);
    }
    fs::write(
        dir.path().join("archive/hidden/snapshot.html"),
        "other file",
    )
    .unwrap();
    absent(
        &request(&router, hidden, None, 200).await,
        &[snapshot::PREFIX],
    );
    capture(&router, snapshot_url(&hidden_page), &cookie, 404).await;
}

// B181. Only an authorized archive page issues the image cookie. The offline document needs a separate grant.
#[tokio::test]
async fn b181_wayback_bundle_follows_the_visibility_of_its_article() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let (dir, router) = fixture();
    let root = dir.path();
    let folder = root.join("archive/web/notes");
    fs::create_dir_all(folder.join("images")).unwrap();
    let image = b"web-image-contents";
    let html = b"<!-- INN Wayback v3 -->\n<html>full offline content</html>";
    fs::write(folder.join("snapshot.html"), html).unwrap();
    fs::write(folder.join("images/web-first.png"), image).unwrap();
    let id = uuid::Uuid::new_v4();
    let original = "https://example.org/notes";
    let data = STANDARD.encode(html);
    let route = "/blog/archive/web/notes/";
    let save = |access: &str| {
        write(
            root,
            "archive/web/notes/index.md",
            &format!("id: {id}\ntitle: WebNotes\ncategory: 보관함/web\n{access}"),
            &format!(
                "[원문]({original}) · [보관본 내려받기](./snapshot.html)\n\n## 보관 이미지\n\n![보관 이미지 1](./images/web-first.png)"
            ),
        );
    };
    save("visibility: private");
    for url in ["/", "/blog/", "/rss.xml", "/sitemap.xml"] {
        let page = request(&router, url, None, 200).await;
        let decoded = page.replace("&#x2f;", "/").replace("&#x2F;", "/");
        absent(
            &decoded,
            &["WebNotes", route, original, &data, "web-first.png"],
        );
    }
    let (article, cookie) = image_page(&router, route, None).await;
    assert!(
        article.contains(original) && article.contains("보관본 열기") && !article.contains(&data)
    );
    let url = image_url(&article);
    let link = snapshot_url(&article);
    let (_, private) = visit(&router, route, None).await;
    assert_eq!(bytes(&router, link, &private).await, html);
    capture(
        &router,
        link,
        &cookie.replace("_images=", "_snapshot="),
        404,
    )
    .await;
    image_bytes(
        &router,
        url,
        &private.replace("_snapshot=", "_images="),
        404,
    )
    .await;
    image_bytes(&router, url, "", 404).await;
    assert_eq!(image_bytes(&router, url, &cookie, 200).await, image);
    save(&format!("visibility: public\npassword_hash: {}", hash()));
    capture(&router, link, &private, 404).await;
    for (password, code) in [(None, 200), (Some("wrong"), 403)] {
        absent(
            &request(&router, route, password, code).await,
            &[original, &data, "web-first.png", snapshot::PREFIX],
        );
    }
    let (article, ticket) = image_page(&router, route, Some("P@ssw0rd")).await;
    assert!(
        article.contains(original) && article.contains("보관본 열기") && !article.contains(&data)
    );
    let protected = image_url(&article);
    assert_eq!(image_bytes(&router, protected, &ticket, 200).await, image);
    let (_, session) = visit(&router, route, Some("P@ssw0rd")).await;
    let snapshot = snapshot_url(&article);
    assert_eq!(bytes(&router, snapshot, &session).await, html);
    save("visibility: draft");
    capture(&router, snapshot, &session, 404).await;
    image_bytes(&router, protected, &ticket, 404).await;
    absent(
        &request(&router, route, None, 404).await,
        &[original, &data],
    );
    let draft = request(&router, "/rss.xml", None, 200).await;
    absent(
        &quick_xml::escape::unescape(&draft).unwrap(),
        &["WebNotes", route, original, &data],
    );
    save("visibility: public");
    let public = request(&router, route, None, 200).await;
    assert!(public.contains(original) && !public.contains(&data));
    assert_eq!(bytes(&router, snapshot_url(&public), "").await, html);
    assert_eq!(
        image_bytes(&router, image_url(&public), "", 200).await,
        image
    );
    let feed = request(&router, "/rss.xml", None, 200).await;
    assert!(quick_xml::escape::unescape(&feed).unwrap().contains(route));
}

// B84. Exercise the actual Axum body, including the development reload layer.
#[tokio::test]
async fn b84_large_snapshot_stream() {
    use futures_util::TryStreamExt;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let url = "/blog/large/";
    let link = "[one](./snapshot.html) [two](./snapshot.html)";
    write(
        root,
        "large/index.md",
        "title: HugeCopy\nvisibility: private",
        link,
    );
    let mut original = b"<!-- INN Wayback v3 -->\n".to_vec();
    original.resize(12 * 1024 * 1024 + 1, b'x');
    original.extend_from_slice(b"END");
    fs::write(root.join("large/snapshot.html"), &original).unwrap();
    for hot_reload in [false, true] {
        let mut config = Config::load("docs/preview.toml").unwrap();
        config.content_dir = root.into();
        config.features = storage::Features::default();
        config.database = None;
        config.hot_reload = hot_reload;
        let router = web::routers(
            config,
            theme::Theme::load(Path::new("themes/default")).unwrap(),
        )
        .unwrap()
        .0;
        for path in ["/blog/", "/blog/?q=HugeCopy", "/rss.xml", "/sitemap.xml"] {
            absent(
                &request(&router, path, None, 200).await,
                &[url, snapshot::PREFIX],
            );
        }
        request(&router, "/blog/large/snapshot.html", None, 404).await;
        let (page, cookie) = visit(&router, url, None).await;
        assert_eq!(page.contains("/_reload.js"), hot_reload);
        assert!(page.len() < 64 * 1024);
        assert_eq!(page.matches(snapshot::PREFIX).count(), 1);
        let res = capture(&router, snapshot_url(&page), &cookie, 200).await;
        assert_eq!(
            res.headers()[header::CONTENT_LENGTH],
            original.len().to_string()
        );
        let mut stream = res.into_body().into_data_stream();
        let mut offset = 0;
        while let Some(chunk) = stream.try_next().await.unwrap() {
            assert!(chunk.len() <= 64 * 1024);
            assert_eq!(chunk, original[offset..offset + chunk.len()]);
            offset += chunk.len();
        }
        assert_eq!(offset, original.len());
    }
}

// B84. Each public project must keep its own file even if a theme sorts projects differently.
#[tokio::test]
async fn b84_project_snapshots_follow_their_own_links() {
    let dir = tempfile::tempdir().unwrap();
    let theme = copy_theme();
    fs::write(
        theme.path().join("projects.html"),
        "{% for p in projects|reverse %}{{ p.entry.title }}={{ p.body|safe }}{% endfor %}",
    )
    .unwrap();
    let mut expected = Vec::new();
    for name in ["alpha", "beta"] {
        let raw = format!("<!-- INN Wayback v3 -->{name}");
        write(
            dir.path(),
            &format!("projects/{name}/index.md"),
            &format!("title: {name}\nvisibility: public"),
            "[open](./snapshot.html)",
        );
        fs::write(
            dir.path().join(format!("projects/{name}/snapshot.html")),
            &raw,
        )
        .unwrap();
        expected.push((name, raw));
    }
    let router = app(dir.path(), theme.path());
    let page = request(&router, "/projects/", None, 200).await;
    for (name, raw) in expected {
        let card = page
            .split_once(&format!("{name}="))
            .unwrap()
            .1
            .split_once("</p>")
            .unwrap()
            .0;
        assert_eq!(bytes(&router, snapshot_url(card), "").await, raw.as_bytes());
    }
}

// B188. An old URL cannot expose unlinked files, other documents or hidden folders.
#[tokio::test]
async fn b188_snapshot_rechecks_ownership_and_current_access() {
    let (dir, router) = fixture();
    let root = dir.path();
    let id = uuid::Uuid::new_v4();
    let route = "/blog/past/copy/";
    let html = b"<!-- INN Wayback v3 -->\n<html><script>run()</script></html>";
    let link = "[보관본 열기](./snapshot.html)";
    let save = |body: &str| {
        write(
            root,
            "past/copy/index.md",
            &format!("id: {id}\ntitle: Snapshot\nvisibility: public"),
            body,
        )
    };
    save(link);
    let file = root.join("past/copy/snapshot.html");
    fs::write(&file, html).unwrap();
    let page = request(&router, route, None, 200).await;
    let url = snapshot_url(&page);
    assert_eq!(bytes(&router, url, "").await, html);
    for bad in [
        "",
        "`[test](./snapshot.html)`",
        "[other](../snapshot.html)",
        "./snapshot.html",
    ] {
        save(bad);
        capture(&router, url, "", 404).await;
        absent(
            &request(&router, route, None, 200).await,
            &[snapshot::PREFIX],
        );
    }
    save(link);
    write(
        root,
        "past/_index.md",
        "title: Hidden\nvisibility: private",
        "",
    );
    capture(&router, url, "", 404).await;
    let (page, cookie) = visit(&router, route, None).await;
    let private = snapshot_url(&page);
    assert_ne!(url, private);
    write(
        root,
        "paste.md",
        "title: Paste\nvisibility: public",
        &format!("[restricted](https://example.org{private})"),
    );
    absent(
        &request(&router, "/blog/paste/", None, 200).await,
        &["restricted", private],
    );
    assert_eq!(bytes(&router, private, &cookie).await, html);
    save(&format!("Revised\n\n{link}"));
    capture(&router, private, &cookie, 404).await;
    let (_, cookie) = visit(&router, route, None).await;
    assert_eq!(bytes(&router, private, &cookie).await, html);
    fs::remove_file(file).unwrap();
    capture(&router, private, &cookie, 404).await;
    absent(
        &request(&router, route, None, 200).await,
        &[snapshot::PREFIX],
    );
}

// B188. Only plugin bundles may reference the adjacent file.
#[tokio::test]
async fn b188_snapshot_requires_index_and_marker() {
    let (dir, router) = fixture();
    let root = dir.path();
    let link = "[open](./snapshot.html)";
    write(root, "note.md", "title: Lone\nvisibility: public", link);
    fs::write(
        root.join("snapshot.html"),
        "<!-- INN Wayback v3 -->unexpected",
    )
    .unwrap();
    absent(
        &request(&router, "/blog/note/", None, 200).await,
        &[snapshot::PREFIX],
    );
    write(
        root,
        "bad/index.md",
        "title: Invalid\nvisibility: public",
        link,
    );
    let file = root.join("bad/snapshot.html");
    for other in [
        "",
        "no marker",
        "<html>not Wayback</html><!-- INN Wayback v3 -->",
    ] {
        fs::write(&file, other).unwrap();
        absent(
            &request(&router, "/blog/bad/", None, 200).await,
            &[snapshot::PREFIX],
        );
    }
    #[cfg(unix)]
    {
        fs::remove_file(&file).unwrap();
        std::os::unix::fs::symlink(root.join("snapshot.html"), &file).unwrap();
        absent(
            &request(&router, "/blog/bad/", None, 200).await,
            &[snapshot::PREFIX],
        );
    }
}
