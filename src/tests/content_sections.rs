//! B156. Sections belong to a site, including its menu, public routes and metadata boundaries.
use super::*;

// MiniJinja escapes slashes in dynamic hrefs. Compare the addresses seen by browsers.
async fn request(app: &Router, url: &str, password: Option<&str>, status: u16) -> String {
    super::request(app, url, password, status)
        .await
        .replace("&#x2f;", "/")
        .replace("&#x2F;", "/")
}

const MENU: &str = r#"
sections = [
  { id = "research", label = "기록 & 실험", heading = "연구 노트", layout = "list" },
  { id = "blog", label = "기술 일지" },
  { id = "projects", label = "작업물", layout = "cards" },
  { id = "art-2", label = "작품", layout = "cards" },
  { id = "empty", label = "예정" },
]"#;

fn config(menu: &str) -> Result<Config, toml::de::Error> {
    toml::from_str(&format!(
        r#"
listen = "127.0.0.1:0"
site_title = "Test"
base_url = "https://example.org"
theme = "default"
content_dir = "content"
{menu}
"#
    ))
}

fn site(root: &Path, theme: &Path, menu: &str) -> Router {
    let mut config = config(menu).unwrap();
    config.content_dir = root.to_owned();
    config.post_password_hash = Some(hash().into());
    web::routers(config, theme::Theme::load(theme).unwrap())
        .unwrap()
        .0
}

#[test]
fn b156_config_defaults_order_and_invalid_definitions() {
    let ids = |raw: &str| {
        config(raw)
            .unwrap()
            .sections
            .all()
            .iter()
            .map(|s| s.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(""), ["blog", "projects"]);
    assert_eq!(ids("sections = []"), ["blog"]);
    assert_eq!(
        ids("sections = [{id='notes', label='노트'}]"),
        ["blog", "notes"]
    );
    assert_eq!(
        ids(MENU),
        ["research", "blog", "projects", "art-2", "empty"]
    );
    for def in [
        "{id='notes', label='A'}, {id='notes', label='B'}",
        "{id='blog', label='A', layout='cards'}",
        "{id='bad', label='X', layout='blog'}",
        "{id='bad', label='X', layout='gallery'}",
        "{id='bad', label='  '}",
        "{id='bad', label='X', heading=''}",
        "{id='bad', label='X', typo='x'}",
    ] {
        assert!(config(&format!("sections = [{def}]")).is_err(), "{def}");
    }
    for id in [
        "",
        ".",
        "..",
        "A",
        "_inn",
        "a/b",
        "home",
        "guestbook",
        "comments",
        "assets",
        "images",
        "auth",
        "a?b",
        "a%2fb",
        "{name}",
    ] {
        assert!(
            config(&format!("sections = [{{id='{id}',label='test'}}]")).is_err(),
            "{id}"
        );
    }
    let root = tempfile::tempdir().unwrap();
    let sections = config(MENU).unwrap().sections;
    for path in ["research.md", "research/index.md"] {
        write(
            root.path(),
            path,
            "title: Taken\nvisibility: public",
            "Text",
        );
        assert!(posts::Catalog::check(root.path(), true, &sections).is_err());
        fs::remove_file(root.path().join(path)).unwrap();
    }
}

#[tokio::test]
async fn b156_real_menu_collections_and_visibility() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    for (name, title, text) in [
        ("project/tool.md", "Ordinary", "BlogText"),
        ("research-news/first.md", "Similar", "SimilarText"),
        ("os/research/tool.md", "Nested", "NestedText"),
        ("projects/tool.md", "Portfolio", "CardText"),
        ("art-2/item/index.md", "Illustration", "ArtText"),
        ("research/group/post.md", "StudyOne", "StudyText"),
        (
            "ref.md",
            "Source",
            "[StudyLink](research/group/post.md) [MenuLink](/research/) [HiddenLink](/research/secret/) [HiddenAbs](https://example.org/research/secret/)",
        ),
    ] {
        write(
            dir,
            name,
            &format!("title: {title}\nvisibility: public"),
            text,
        );
    }
    for id in ["research", "art-2"] {
        write(
            dir,
            &format!("{id}/secret.md"),
            "title: PrivateStudy\nvisibility: private",
            "PrivateText",
        );
        write(
            dir,
            &format!("{id}/draft.md"),
            "title: FutureStudy\nvisibility: draft",
            "DraftText",
        );
        write(
            dir,
            &format!("{id}/locked.md"),
            "title: PublishedLock\nvisibility: public\nprotected: true\ntags: [SealedTag]",
            "SealedBody",
        );
    }
    let app = site(dir, Path::new("themes/default"), MENU);
    let forbidden = [
        "PrivateStudy",
        "PrivateText",
        "FutureStudy",
        "DraftText",
        "/secret/",
        "/draft/",
        "HiddenLink",
        "HiddenAbs",
        "SealedBody",
        "SealedTag",
    ];
    for url in ["/", "/blog/", "/blog/?q=Study", "/rss.xml", "/blog/ref/"] {
        let html = request(&app, url, None, 200).await;
        absent(&html, &forbidden);
        absent(
            &html,
            &[
                "StudyOne",
                "StudyText",
                "PublishedLock",
                "Portfolio",
                "Illustration",
            ],
        );
    }
    let blog = request(&app, "/blog/", None, 200).await;
    for route in [
        "/blog/project/tool/",
        "/blog/research-news/first/",
        "/blog/os/research/tool/",
    ] {
        assert!(blog.contains(route), "{route}");
    }
    let reference = request(&app, "/blog/ref/", None, 200).await;
    assert!(reference.contains("StudyLink") && reference.contains("MenuLink"));
    for id in ["research", "art-2"] {
        let root_url = format!("/{id}/");
        let list = request(&app, &root_url, None, 200).await;
        assert!(list.contains("PublishedLock"));
        assert!(list.contains(&format!(r#"href="{root_url}" aria-current="page""#)));
        absent(&list, &forbidden);
        absent(&list, &["Ordinary", "Portfolio", "StudyText"]);
        let secret = request(&app, &format!("{root_url}secret/"), None, 200).await;
        assert!(secret.contains("PrivateText") && secret.contains("noindex"));
        request(&app, &format!("{root_url}draft/"), None, 404).await;
        let locked = format!("{root_url}locked/");
        for (pw, status) in [(None, 200), (Some("wrong"), 403)] {
            let screen = request(&app, &locked, pw, status).await;
            absent(&screen, &forbidden);
            assert!(screen.contains(&format!(r#"href="{root_url}" class="back""#)));
        }
        let unlocked = request(&app, &locked, Some("P@ssw0rd"), 200).await;
        assert!(unlocked.contains("SealedBody"));
    }
    let list = request(&app, "/research/", None, 200).await;
    assert!(list.contains("StudyOne") && list.contains("연구 노트"));
    assert!(list.find("기록 &amp; 실험").unwrap() < list.find("기술 일지").unwrap());
    assert!(!list.contains("/article.js"));
    let detail = request(&app, "/research/group/post/", None, 200).await;
    assert!(detail.contains("StudyText") && detail.contains("← 연구 노트"));
    let cards = request(&app, "/art-2/", None, 200).await;
    assert!(cards.contains("ArtText") && cards.contains("/art-2/item/"));
    let portfolio = request(&app, "/projects/", None, 200).await;
    assert!(portfolio.contains("CardText") && portfolio.contains("작업물"));
    assert!(
        request(&app, "/empty/", None, 200)
            .await
            .contains("아직 공개한 글")
    );
    request(&app, "/blog/research/group/post/", None, 404).await;
    let map = request(&app, "/sitemap.xml", None, 200).await;
    absent(&map, &forbidden);
    absent(&map, &["/locked/"]);
    assert!(map.contains("/research/group/post/") && map.contains("/art-2/item/"));
}

#[tokio::test]
async fn b156_per_theme_overrides_and_blog_only() {
    let root = tempfile::tempdir().unwrap();
    write(
        root.path(),
        "projects/tool.md",
        "title: Tool\nvisibility: public",
        "Detail",
    );
    let theme = copy_theme();
    let overrides = theme.path().join("templates/sections");
    fs::create_dir_all(&overrides).unwrap();
    fs::write(
        overrides.join("research.html"),
        "Special {{ current_section.id }} {{ items|length }}",
    )
    .unwrap();
    fs::write(
        theme.path().join("projects.html"),
        "Legacy {{ projects[0].entry.title }}",
    )
    .unwrap();
    let app = site(root.path(), theme.path(), MENU);
    assert_eq!(
        request(&app, "/research/", None, 200).await,
        "Special research 0"
    );
    assert_eq!(request(&app, "/projects/", None, 200).await, "Legacy Tool");
    let plain = site(root.path(), theme.path(), "sections = []");
    let blog = request(&plain, "/blog/", None, 200).await;
    assert!(blog.contains("/blog/projects/tool/"));
    assert!(!blog.contains(r#"href="/projects/""#));
    request(&plain, "/projects/", None, 404).await;
}
