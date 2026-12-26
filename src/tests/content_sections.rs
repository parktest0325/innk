//! B156. Sections belong to a site, including its menu, public routes and metadata boundaries.
use super::*;
mod paths;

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

// B164. The preview is opt-in. Project bodies and share credentials stay off the home page.
#[tokio::test]
async fn b164_sidewalk_project_cards() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let theme = Path::new("themes/sidewalk");
    let app = site(root, theme, MENU);
    let empty = request(&app, "/", None, 200).await;
    absent(
        &empty,
        &["home-projects", "projects-heading", "project-card"],
    );

    write(
        root,
        "entry.md",
        "title: RegularPost\nvisibility: public",
        "Article",
    );
    for (path, title, meta, text) in [
        (
            "hidden.md",
            "UnlistedCard",
            "visibility: private",
            "UnlistedText",
        ),
        (
            "draft.md",
            "UnfinishedCard",
            "visibility: draft",
            "DraftText",
        ),
        (
            "locked.md",
            "PasswordCard",
            "visibility: public\ndate: 2026-06-01\nprotected: true\ndescription: ProtectedNote\ntags: [ProtectedTag]",
            "ProtectedBody",
        ),
        (
            "group/nested.md",
            "ParentHidden",
            "visibility: public",
            "ParentText",
        ),
        (
            "show.md",
            "FirstCard",
            "date: 2026-05-01\nvisibility: public\ndescription: '<b>Quick & light</b>'\ntags: [OS, Rust, Test, ExtraTopic]",
            "NeverRenderDetail",
        ),
        (
            "demo/index.md",
            "SecondCard",
            "date: 2026-04-01\nvisibility: public",
            "![ImageLabel](images/large.gif)\n\nA **short** `example` [PrivateLabel](/projects/hidden/).\n\nSecondParagraph",
        ),
        (
            "third.md",
            "ThirdCard",
            "visibility: public\ndate: 2026-03-01",
            "Three",
        ),
        (
            "old.md",
            "FourthCard",
            "visibility: public\ndate: 2026-02-01",
            "Four",
        ),
    ] {
        write(
            root,
            &format!("projects/{path}"),
            &format!("title: {title}\n{meta}"),
            text,
        );
    }
    write(root, "projects/group/_index.md", "visibility: private", "");
    let app = site(root, theme, MENU);
    let home = request(&app, "/", None, 200).await;
    assert_eq!(home.matches(r#"class="project-card""#).count(), 3);
    for (left, right) in [
        ("RegularPost", "projects-heading"),
        ("projects-heading", "FirstCard"),
        ("FirstCard", "SecondCard"),
        ("SecondCard", "ThirdCard"),
    ] {
        assert!(home.find(left).unwrap() < home.find(right).unwrap());
    }
    for needle in [
        "전체 작업물 보기",
        r#"href="/projects/""#,
        r#"href="/projects/show/""#,
        r#"href="/projects/demo/""#,
        "&lt;b&gt;Quick &amp; light&lt;",
        "A short example",
        "project-cover silicon",
        "<span>Rust</span>",
    ] {
        assert!(home.contains(needle), "missing {needle}");
    }
    let hidden = [
        "UnlistedCard",
        "/projects/hidden/",
        "UnlistedText",
        "UnfinishedCard",
        "DraftText",
        "ParentHidden",
        "ParentText",
        "ProtectedBody",
        "ProtectedNote",
        "ProtectedTag",
    ];
    absent(&home, &hidden);
    absent(
        &home,
        &[
            "FourthCard",
            "PasswordCard",
            "/projects/locked/",
            "ImageLabel",
            "large.gif",
            "SecondParagraph",
            "PrivateLabel",
            "NeverRenderDetail",
            "ExtraTopic",
            "<b>Quick",
        ],
    );
    for url in ["/blog/", "/rss.xml"] {
        let body = request(&app, url, None, 200).await;
        absent(&body, &hidden);
        absent(
            &body,
            &[
                "FirstCard",
                "SecondCard",
                "ThirdCard",
                "FourthCard",
                "PasswordCard",
            ],
        );
    }
    let listing = request(&app, "/projects/", None, 200).await;
    absent(&listing, &hidden);
    assert!(
        listing.contains("FourthCard")
            && listing.contains("PasswordCard")
            && listing.contains("NeverRenderDetail")
    );
    let opened = request(&app, "/projects/show/", None, 200).await;
    assert!(opened.contains("NeverRenderDetail"));
    assert!(
        request(&app, "/projects/hidden/", None, 200)
            .await
            .contains("UnlistedText")
    );
    request(&app, "/projects/draft/", None, 404).await;
    let locked = "/projects/locked/";
    for (pw, status) in [(None, 200), (Some("incorrect"), 403)] {
        let screen = request(&app, locked, pw, status).await;
        absent(&screen, &["ProtectedBody", "ProtectedNote", "ProtectedTag"]);
    }
    assert!(
        request(&app, locked, Some("P@ssw0rd"), 200)
            .await
            .contains("ProtectedBody")
    );

    // A reload invalidates the cached summary, even for an unchanged Markdown file.
    write(root, "projects/_index.md", "visibility: private", "");
    let updated = request(&app, "/", None, 200).await;
    absent(
        &updated,
        &[
            "home-projects",
            "FirstCard",
            "SecondCard",
            "A short example",
        ],
    );
    assert!(
        request(&app, "/projects/show/", None, 200)
            .await
            .contains("NeverRenderDetail")
    );
}

#[tokio::test]
async fn b164_template_selects_collection_and_limit() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "research/example.md",
        "title: Paper\nvisibility: public",
        &"가".repeat(180),
    );
    write(
        root,
        "projects/example.md",
        "title: Other\nvisibility: public",
        "Different text",
    );
    let theme = copy_theme();
    let template = r#"
      {% set cards = collection_preview('research', 1) %}
      {{ cards.section.label }} {{ cards.items[0].title }} {{ cards.items[0].description|length }}
      {% if collection_preview('research', 0) or collection_preview('absent', 3) %}unexpected{% endif %}"#;
    fs::write(theme.path().join("home.html"), template).unwrap();
    let app = site(root, theme.path(), MENU);
    assert_eq!(
        request(&app, "/", None, 200).await.trim(),
        "기록 &amp; 실험 Paper 160"
    );
    let plain = site(root, Path::new("themes/sidewalk"), "sections = []");
    absent(
        &request(&plain, "/", None, 200).await,
        &["projects-heading", "project-card"],
    );
}

// B166. The theme opts in to pins. A single pin is not padded, and more than
// three pins must all remain reachable. Ineligible pins do not suppress fallback.
#[tokio::test]
async fn b166_pins_are_optional_and_theme_scoped() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let add = |i: u8, pin: &str| {
        write(
            root,
            &format!("projects/p{i}.md"),
            &format!("title: Item{i}\nvisibility: public\ndate: 2025-01-0{i}\n{pin}"),
            "summary",
        );
    };
    for i in 1..=5 {
        add(i, if i == 2 { "pinned: false" } else { "" });
    }
    for (slug, state) in [
        ("secret", "private"),
        ("draft", "draft"),
        ("sealed", "public\nprotected: true"),
    ] {
        write(
            root,
            &format!("projects/{slug}.md"),
            &format!("title: Ineligible\npinned: true\nvisibility: {state}"),
            "confidential",
        );
    }
    write(
        root,
        "article.md",
        "title: OrdinaryPin\nvisibility: public\npinned: true",
        "normal",
    );
    let app = site(root, Path::new("themes/sidewalk"), MENU);
    let cards = |html: &str| {
        html.split("class=\"project-card\" href=\"")
            .skip(1)
            .map(|s| s.split('"').next().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let home = request(&app, "/", None, 200).await;
    assert_eq!(
        cards(&home),
        ["/projects/p5/", "/projects/p4/", "/projects/p3/"]
    );
    absent(&home, &["Ineligible", "confidential"]);
    add(1, "pinned: true");
    assert_eq!(
        cards(&request(&app, "/", None, 200).await),
        ["/projects/p1/"]
    );
    for i in 2..=4 {
        add(i, "pinned: true");
    }
    let home = request(&app, "/", None, 200).await;
    assert_eq!(
        cards(&home),
        [
            "/projects/p4/",
            "/projects/p3/",
            "/projects/p2/",
            "/projects/p1/"
        ]
    );
    let listing = request(&app, "/projects/", None, 200).await;
    assert!(listing.find("Item5").unwrap() < listing.find("Item4").unwrap());
    let template = copy_theme();
    fs::write(template.path().join("home.html"),
        r#"{% set selected = collection_preview('projects', 2, pinned=true) %}{{ posts[0].pinned|lower }} {{ collection_preview('projects',1).items[0].title }} {{ selected.items|length }} {{ selected.items[0].pinned|lower }}"#).unwrap();
    let custom = site(root, template.path(), MENU);
    assert_eq!(request(&custom, "/", None, 200).await, "true Item5 2 true");
    for i in 1..=4 {
        add(i, "pinned: false");
    }
    assert_eq!(
        cards(&request(&app, "/", None, 200).await),
        ["/projects/p5/", "/projects/p4/", "/projects/p3/"]
    );
    add(1, "pinned: not-a-boolean");
    assert!(posts::Catalog::check(root, true, &sections::Sections::default()).is_err());
}

// B165. A selected cover cannot publish an unreferenced attachment or a hidden link.
#[tokio::test]
async fn b165_attachment_covers_respect_article_access() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let assets = root.join("projects/demo.assets");
    fs::create_dir_all(&assets).unwrap();
    for name in ["z.gif", "a.png", "unused.png", "hidden.jpg"] {
        fs::write(assets.join(name), name).unwrap();
    }
    write(
        root,
        "secret.md",
        "title: Unlisted\nvisibility: private",
        "PrivateBody",
    );
    let save = |extra: &str| {
        write(
            root,
            "projects/demo.md",
            &format!(
                "id: e3fe69ee-f8c8-41b3-99cb-837ec784f62d\ntitle: Demo\npinned: true\nvisibility: public\n{extra}"
            ),
            "[![Hidden](demo.assets/hidden.jpg)](/blog/secret/)\n\n![](demo.assets/missing.gif)\n\n![](demo.assets/z.gif)\n\nVisible text\n\n![Other](demo.assets/a.png)\n\n![External](https://example.org/no.gif)",
        )
    };
    save("");
    let app = site(root, Path::new("themes/sidewalk"), "");
    let home = request(&app, "/", None, 200).await;
    let url = image_url(&home);
    assert!(url.ends_with("/z.gif") && home.contains("Visible text"));
    absent(
        &home,
        &[
            "hidden.jpg",
            "External",
            "no.gif",
            "unused.png",
            "missing.gif",
            "a.png",
        ],
    );
    assert_eq!(image_bytes(&app, url, "", 200).await, b"z.gif");
    let unused = url.replace("z.gif", "unused.png");
    image_bytes(&app, &unused, "", 404).await;
    save("cover_image: a.png");
    let updated = request(&app, "/", None, 200).await;
    assert!(image_url(&updated).ends_with("/a.png"));
    fs::remove_file(assets.join("a.png")).unwrap();
    assert_eq!(image_url(&request(&app, "/", None, 200).await), url);
    for cover in [
        "unused.png",
        "../secret.md",
        "https://example.org/no.gif",
        "hidden.jpg",
    ] {
        save(&format!("cover_image: {cover}"));
        assert_eq!(image_url(&request(&app, "/", None, 200).await), url);
    }
    save("protected: true");
    absent(
        &request(&app, "/", None, 200).await,
        &["demo/", "project-card", url],
    );
    image_bytes(&app, url, "", 404).await;
    let locked = "/projects/demo/";
    for (pw, status) in [(None, 200), (Some("bad"), 403)] {
        absent(
            &request(&app, locked, pw, status).await,
            &["Visible text", "z.gif"],
        );
    }
    let (unlocked, cookie) = image_page(&app, locked, Some("P@ssw0rd")).await;
    assert!(unlocked.contains("Visible text"));
    let protected_url = image_url(&unlocked);
    image_bytes(&app, protected_url, "", 404).await;
    assert_eq!(
        image_bytes(&app, protected_url, &cookie, 200).await,
        b"z.gif"
    );
    save("");
    write(root, "projects/_index.md", "visibility: private", "");
    for path in ["/", "/projects/", "/blog/", "/rss.xml"] {
        absent(
            &request(&app, path, None, 200).await,
            &["Demo", "Visible text", "z.gif", url],
        );
    }
    image_bytes(&app, url, "", 404).await;
    let (private, _) = image_page(&app, locked, None).await;
    assert!(private.contains("noindex") && private.contains("Visible text"));
    write(root, "projects/_index.md", "visibility: draft", "");
    request(&app, locked, None, 404).await;
    image_bytes(&app, url, "", 404).await;
}
