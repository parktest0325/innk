//! B187. Change storage roots independently of URLs, menu and access rules.
use super::*;

const THREE: &str = r#"
sections = [
 { id="blog", label="Journal", folder="blog", url="/blog/", layout="blog" },
 { id="projects", label="Portfolio", folder="projects", url="/projects/", layout="cards" },
 { id="archive", label="InvisibleNav", folder="archive", url="/blog/archive/", layout="blog", menu=false },
]"#;

#[tokio::test]
async fn b187_move_preserves_links_ids_folder_order_images_and_access() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let mut ids = vec![];
    for (file, title, scope, body) in [
        ("index.md", "RootArticle", "public", "IndexContent"),
        ("project/_index.md", "OriginalFolder", "public", ""),
        (
            "project/one.md",
            "OriginalPost",
            "public",
            "![Screenshot](one.assets/image.png)",
        ),
        ("projects/one.md", "CardPost", "public", "CardContent"),
        ("archive/_index.md", "HiddenFolder", "private", ""),
        (
            "archive/snapshot/index.md",
            "SavedTitle",
            "public",
            "SnapshotContent",
        ),
        ("archive/future.md", "DraftTitle", "draft", "FutureText"),
        (
            "project/locked.md",
            "LockedTitle",
            "public\nprotected: true",
            "LockedBody",
        ),
    ] {
        let id = uuid::Uuid::new_v4();
        let ident = if file.ends_with("_index.md") {
            String::new()
        } else {
            ids.push(id);
            format!("id: {id}\n")
        };
        write(
            dir,
            file,
            &format!("{ident}title: {title}\nvisibility: {scope}"),
            body,
        );
    }
    fs::create_dir_all(dir.join("project/one.assets")).unwrap();
    fs::write(dir.join("project/one.assets/image.png"), b"immutable").unwrap();
    let before = posts::Catalog::load(dir).unwrap();
    let initial = site(dir, Path::new("themes/sidewalk"), "");
    let image = image_url(&request(&initial, "/blog/project/one/", None, 200).await).to_owned();
    let saved = before.legacy_topics().clone();
    assert_eq!(saved[&ids[3]], "/archive/snapshot/");
    fs::create_dir(dir.join("blog")).unwrap();
    for name in ["project", "index.md"] {
        fs::rename(dir.join(name), dir.join("blog").join(name)).unwrap();
    }
    let sections = config(THREE).unwrap().sections;
    assert_eq!(posts::Catalog::check(dir, true, &sections).unwrap(), 5);
    let after = posts::Catalog::load_sections(dir, &sections).unwrap();
    assert_eq!(after.legacy_topics(), &saved);
    assert_eq!(
        after.unlisted("blog/archive/snapshot/").unwrap().blog_id(),
        Some(ids[3])
    );
    assert_eq!(after.get("blog/index/").unwrap().blog_id(), Some(ids[0]));
    assert!(after.has_folder("project"));
    assert!(!after.has_folder("blog/project"));
    for theme in ["themes/default", "themes/sidewalk"] {
        let app = site(dir, Path::new(theme), THREE);
        for url in [
            "/",
            "/blog/",
            "/blog/?q=Saved",
            "/projects/",
            "/rss.xml",
            "/sitemap.xml",
        ] {
            let text = request(&app, url, None, 200).await;
            absent(
                &text,
                &[
                    "InvisibleNav",
                    "HiddenFolder",
                    "SavedTitle",
                    "SnapshotContent",
                    "FutureText",
                    "DraftTitle",
                    "/blog/archive/",
                    "LockedBody",
                    "/blog/blog/",
                ],
            );
        }
        let list = request(&app, "/blog/", None, 200).await;
        assert!(list.contains("/blog/index/") && list.contains("/blog/project/one/"));
        let blog = request(&app, "/blog/index/", None, 200).await;
        assert!(blog.contains("IndexContent"));
        let article = request(&app, "/blog/project/one/", None, 200).await;
        assert_eq!(image_url(&article), image);
        assert!(
            request(&app, "/projects/one/", None, 200)
                .await
                .contains("CardContent")
        );
        let private = request(&app, "/blog/archive/snapshot/", None, 200).await;
        assert!(private.contains("SnapshotContent") && private.contains("noindex"));
        for url in [
            "/blog/archive/",
            "/blog/archive/future/",
            "/archive/snapshot/",
            "/blog/blog/index/",
        ] {
            request(&app, url, None, 404).await;
        }
        for (pw, status) in [(None, 200), (Some("no"), 403), (Some("P@ssw0rd"), 200)] {
            let html = request(&app, "/blog/project/locked/", pw, status).await;
            assert_eq!(html.contains("LockedBody"), pw == Some("P@ssw0rd"));
        }
    }
}

#[tokio::test]
async fn b187_custom_roots_nested_folder_and_search_and_redirects() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let menu = r#"sections=[
        {id="library",label="Shelf",folder="쓰는 글/보관",url="/personal/notes/read/",layout="blog",menu=false},
        {id="blog",label="Notes",folder="쓰는 글/공개",url="/personal/notes/"},
        {id="works",label="Books",folder="작업",url="/all/work/",layout="list"}
    ]"#;
    write(
        dir,
        "쓰는 글/공개/a.md",
        "title: EntryA\nvisibility: public\ntags: [News]\nseries: Bundle",
        "[B](../보관/b.md) [Link](/personal/notes/?tag=News)",
    );
    write(
        dir,
        "쓰는 글/보관/_index.md",
        "title: ShelfTitle\naliases: [Previous]",
        "",
    );
    write(
        dir,
        "쓰는 글/보관/b.md",
        "title: EntryB\nvisibility: public\nseries: Bundle",
        "UniqueBody",
    );
    write(
        dir,
        "작업/thing.md",
        "title: MyWork\nvisibility: public",
        "EntryBody",
    );
    let app = site(dir, Path::new("themes/sidewalk"), menu);
    for url in [
        "/",
        "/personal/notes/",
        "/personal/notes/a/",
        "/personal/notes/read/b/",
        "/all/work/",
        "/all/work/thing/",
    ] {
        let page = request(&app, url, None, 200).await;
        absent(&page, &["/blog/", "/library/", "/works/", "쓰는 글"]);
        assert!(page.contains("/personal/notes/") && page.contains("/all/work/"));
    }
    let contents = request(&app, "/personal/notes/", None, 200).await;
    for link in [
        "/personal/notes/?tag=News",
        "/personal/notes/?folder=read",
        "/personal/notes/read/b/",
        "ShelfTitle",
    ] {
        assert!(contents.contains(link), "{link}");
    }
    for url in [
        "/personal/notes/?folder=read",
        "/personal/notes/?q=UniqueBody",
        "/personal/notes/?category=Previous",
    ] {
        let list = request(&app, url, None, 200).await;
        assert!(list.contains("EntryB"), "{url}");
        absent(&list, &["EntryA"]);
    }
    let articles = request(&app, "/personal/notes/a/", None, 200).await;
    assert!(articles.contains("/personal/notes/read/b/"));
    assert!(
        request(&app, "/rss.xml", None, 200)
            .await
            .contains("https://example.org/personal/notes/read/b/")
    );
    for (url, target) in [
        ("/personal/notes/read/", "/personal/notes/?folder=read"),
        ("/?tag=News", "/personal/notes/?tag=News"),
    ] {
        let result = app
            .clone()
            .oneshot(Request::builder().uri(url).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert!(result.status().is_redirection());
        assert_eq!(result.headers()[header::LOCATION], target);
    }
}

#[tokio::test]
async fn b187_archive_uses_physical_subpaths_without_overrides() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let paths = ["log", "memo", "tool", "programming", "pwnable"];
    for folder in paths {
        write(
            root,
            &format!("blog/archive/{folder}/entry.md"),
            &format!("title: Entry-{folder}\nvisibility: public"),
            "ArchiveBody",
        );
    }
    write(
        root,
        "blog/links.md",
        "title: Links\nvisibility: public",
        "[Entry](/blog/archive/log/entry/)",
    );
    let app = site(root, Path::new("themes/sidewalk"), THREE);
    let feed = request(&app, "/rss.xml", None, 200).await;
    let sitemap = request(&app, "/sitemap.xml", None, 200).await;
    let links = request(&app, "/blog/links/", None, 200).await;
    assert!(links.contains("href=\"/blog/archive/log/entry/\""));
    for folder in paths {
        let current = format!("/blog/archive/{folder}/entry/");
        let old = format!("/blog/{folder}/entry/");
        let article = request(&app, &current, None, 200).await;
        assert!(article.contains("ArchiveBody"));
        let listing = request(
            &app,
            &format!("/blog/?folder=archive%2F{folder}"),
            None,
            200,
        )
        .await;
        let search = request(&app, &format!("/blog/?q=Entry-{folder}"), None, 200).await;
        for surface in [&article, &listing, &search, &feed, &sitemap] {
            assert!(surface.contains(&current), "expected {current}");
            assert!(!surface.contains(&old), "stale link to {old}");
        }
        request(&app, &old, None, 404).await;
        request(&app, &old, Some("P@ssw0rd"), 404).await;
        request(&app, &format!("/blog/?folder={folder}"), None, 404).await;
    }
}

#[tokio::test]
async fn b187_two_archives_share_no_files_and_old_addresses_are_access_checked() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let sections = THREE.replace(
        "layout=\"blog\" }",
        r#"layout="blog", paths = [
      {folder="archive/log",url="/blog/log/",alias="/blog/archive/log/"},
      {folder="archive/tool",url="/blog/archive/tool/",alias="/blog/tool/"}
    ] }"#,
    );
    write(
        root,
        "archive/_index.md",
        "title: OtherRoot\nvisibility: private",
        "",
    );
    write(
        root,
        "archive/web/page/index.md",
        "title: Wayback\nvisibility: public",
        "SnapshotContent",
    );
    write(
        root,
        "blog/archive/_index.md",
        "title: OlderPosts\nweight: 20",
        "",
    );
    write(
        root,
        "blog/archive/log/_index.md",
        "title: Logs\naliases: [Log]",
        "",
    );
    write(
        root,
        "blog/archive/log/hello.md",
        "title: Day1\nvisibility: public",
        "ReadLog",
    );
    write(
        root,
        "blog/archive/log/private.md",
        "title: SecretTitle\nvisibility: private",
        "PrivateText",
    );
    write(
        root,
        "blog/archive/tool/a/index.md",
        "title: Tools\nvisibility: public\nprotected: true",
        "ToolText",
    );
    write(
        root,
        "blog/archive/log/future.md",
        "title: Tomorrow\nvisibility: draft",
        "NotPublished",
    );
    write(
        root,
        "blog/article.md",
        "title: Normal\nvisibility: public",
        "[Previous](/blog/archive/log/hello/) [Private](/blog/archive/log/private/) [Draft](https://example.org/blog/archive/log/future/)",
    );
    let conf = config(&sections).unwrap();
    assert_eq!(
        posts::Catalog::check(root, true, &conf.sections).unwrap(),
        5
    );
    let catalog = posts::Catalog::load_sections(root, &conf.sections).unwrap();
    assert_eq!(
        catalog.get("blog/archive/log/hello/").unwrap().blog_id(),
        catalog.get("blog/log/hello/").unwrap().blog_id()
    );
    assert!(catalog.has_folder("archive/log"));
    assert!(!catalog.has_folder("archive/web"));
    let app = site(root, Path::new("themes/sidewalk"), &sections);
    for url in ["/blog/log/hello/", "/blog/archive/log/hello/"] {
        let html = request(&app, url, None, 200).await;
        assert!(html.contains("ReadLog") && html.contains("https://example.org/blog/log/hello/"));
        assert!(html.contains("OlderPosts"));
        absent(
            &html,
            &["OtherRoot", "Wayback", "SecretTitle", "NotPublished"],
        );
    }
    for url in [
        "/blog/log/private/",
        "/blog/archive/log/private/",
        "/blog/archive/web/page/",
    ] {
        let html = request(&app, url, None, 200).await;
        assert!(html.contains("noindex"));
        assert!(html.contains(if url.contains("/web/") {
            "SnapshotContent"
        } else {
            "PrivateText"
        }));
    }
    for url in ["/blog/tool/a/", "/blog/archive/tool/a/"] {
        absent(&request(&app, url, None, 200).await, &["ToolText"]);
        absent(&request(&app, url, Some("bad"), 403).await, &["ToolText"]);
        assert!(
            request(&app, url, Some("P@ssw0rd"), 200)
                .await
                .contains("ToolText")
        );
    }
    for url in ["/blog/log/future/", "/blog/archive/log/future/"] {
        request(&app, url, None, 404).await;
        request(&app, url, Some("P@ssw0rd"), 404).await;
    }
    for url in [
        "/blog/",
        "/blog/?folder=archive%2Flog",
        "/blog/article/",
        "/rss.xml",
        "/sitemap.xml",
    ] {
        let html = request(&app, url, None, 200).await;
        assert!(html.contains("/blog/log/hello/"), "{url}");
        absent(
            &html,
            &[
                "/blog/archive/log/hello/",
                "/private/",
                "/future/",
                "/web/page/",
                "SecretTitle",
                "Tomorrow",
                "Wayback",
            ],
        );
    }
    let old = request(&app, "/blog/?folder=log", None, 200).await;
    let current = request(&app, "/blog/?folder=archive%2Flog", None, 200).await;
    assert_eq!(old, current);
    assert!(old.contains("Day1"));
    request(&app, "/blog/?folder=tool", None, 404).await;
    write(
        root,
        "blog/archive/loose.md",
        "title: OneOff\nvisibility: public",
        "MyLooseNote",
    );
    let later = site(root, Path::new("themes/sidewalk"), &sections);
    assert!(
        request(&later, "/blog/archive/loose/", None, 200)
            .await
            .contains("MyLooseNote")
    );
    write(
        root,
        "archive/loose/index.md",
        "title: Duplicate\nvisibility: draft",
        "DoNotTakeOver",
    );
    assert!(posts::Catalog::check(root, true, &conf.sections).is_err());
    fs::remove_file(root.join("archive/loose/index.md")).unwrap();
    for file in ["blog/log/hello.md", "archive/log/hello.md"] {
        write(root, file, "title: Collision\nvisibility: public", "Text");
        assert!(
            posts::Catalog::check(root, true, &conf.sections).is_err(),
            "{file}"
        );
        fs::remove_file(root.join(file)).unwrap();
    }
}

// B191. Only directory components gained the underscore prefix. Verify both
// published content and policy changes against an already warm catalog.
#[tokio::test]
async fn b191_underscore_folders_follow_the_same_policy_and_reload_rules() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    for path in [
        "blog/_notes/_scratch.md",
        "blog/_notes/.hidden/post.md",
        "blog/_notes/_cache.assets/ignored.md",
        "blog/_notes/__deep/_index-copy.md",
        "blog/_notes/__deep/.hidden.md",
    ] {
        write(
            dir,
            path,
            "title: IgnoredFile\nvisibility: public",
            "IgnoredBody",
        );
    }
    let app = site(dir, Path::new("themes/sidewalk"), THREE);
    let url = "/blog/_notes/__deep/page/";
    let locked = "/blog/_notes/__deep/locked/";
    request(&app, url, None, 404).await;
    write(
        dir,
        "blog/_notes/_index.md",
        "title: NamedFolder\nweight: -3",
        "",
    );
    write(
        dir,
        "blog/_notes/__deep/page.md",
        "title: NestedEntry\nvisibility: public",
        "VisibleBody",
    );
    write(
        dir,
        "blog/_notes/__deep/locked.md",
        "title: LockedEntry\nvisibility: public\nprotected: true",
        "LockedBody",
    );
    let list = request(&app, "/blog/", None, 200).await;
    assert!(list.contains("NamedFolder") && list.contains(url));
    for path in ["/blog/?q=Nested", "/rss.xml", "/sitemap.xml"] {
        let data = request(&app, path, None, 200).await;
        assert!(data.contains(url), "{path}");
        absent(&data, &["IgnoredFile", "IgnoredBody", "LockedBody"]);
    }
    let file = dir.join("blog/_notes/__deep/page.md");
    let first = fs::read_to_string(&file).unwrap();
    assert!(first.contains("id: "));
    fs::write(&file, first.replace("VisibleBody", "EditedNestedBody")).unwrap();
    assert!(
        request(&app, url, None, 200)
            .await
            .contains("EditedNestedBody")
    );
    for path in [
        "/blog/_notes/_scratch/",
        "/blog/_notes/_index/",
        "/blog/_notes/__deep/_index-copy/",
        "/blog/_notes/.hidden/post/",
    ] {
        request(&app, path, None, 404).await;
    }
    assert!(
        !fs::read_to_string(dir.join("blog/_notes/_scratch.md"))
            .unwrap()
            .contains("id: ")
    );
    assert_eq!(
        posts::Catalog::check(dir, true, &config(THREE).unwrap().sections).unwrap(),
        2
    );
    for scope in ["private", "draft", "public"] {
        write(
            dir,
            "blog/_notes/_index.md",
            &format!("title: NamedFolder\nvisibility: {scope}"),
            "",
        );
        for path in ["/", "/blog/", "/blog/?q=Nested", "/rss.xml", "/sitemap.xml"] {
            let data = request(&app, path, None, 200).await;
            absent(&data, &["IgnoredFile", "IgnoredBody", "LockedBody"]);
            if scope == "public" {
                if path != "/" {
                    assert!(data.contains(url), "{path}");
                }
            } else {
                absent(
                    &data,
                    &["NamedFolder", "NestedEntry", "LockedEntry", url, locked],
                );
            }
        }
        let draft = scope == "draft";
        let page = request(&app, url, None, if draft { 404 } else { 200 }).await;
        assert_eq!(page.contains("EditedNestedBody"), !draft);
        if scope == "private" {
            assert!(page.contains("noindex"));
        }
        for (pw, normal) in [(None, 200), (Some("bad"), 403), (Some("P@ssw0rd"), 200)] {
            let response = request(&app, locked, pw, if draft { 404 } else { normal }).await;
            assert_eq!(
                response.contains("LockedBody"),
                !draft && pw == Some("P@ssw0rd")
            );
        }
    }
    fs::remove_file(file).unwrap();
    request(&app, url, None, 404).await;
    absent(
        &request(&app, "/rss.xml", None, 200).await,
        &[url, "NestedEntry"],
    );
}

#[tokio::test]
async fn b191_underscore_section_root_subpath_and_default_blog() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    write(
        dir,
        "_work/_one/index.md",
        "title: Bundle\nvisibility: public",
        "NestedBundle",
    );
    write(
        dir,
        "_work/_two/story.md",
        "title: Story\nvisibility: public",
        "SecondBody",
    );
    let app = site(dir, Path::new("themes/default"), "");
    assert!(
        request(&app, "/blog/_work/_one/", None, 200)
            .await
            .contains("NestedBundle")
    );
    let menu = r#"sections=[{id="blog", label="Blog", folder="_work", paths=[
        {folder="_two",url="/blog/notes/"}
    ]}]"#;
    let app = site(dir, Path::new("themes/default"), menu);
    for (url, body) in [
        ("/blog/_one/", "NestedBundle"),
        ("/blog/notes/story/", "SecondBody"),
    ] {
        assert!(request(&app, url, None, 200).await.contains(body));
    }
    request(&app, "/blog/_work/_one/", None, 404).await;
}

#[test]
fn b187_reject_unsafe_ambiguous_or_unassigned_content() {
    for bad in [
        "folder='.'",
        "folder='../escape'",
        "folder='foo//bar'",
        "folder='Test.assets'",
        "folder='.hidden'",
        "folder='team/_index.md'",
        "folder='_archive.assets'",
        "url='/guestbook/hi/'",
        "url='//example.org/'",
        "url='/a/b'",
        "url='/invalid?a/'",
        "url='/blog/'",
        "url='/a/../'",
        "folder='x',layout='blog',url='/notes/'",
        "folder='docs/x'",
        "folder='docs'",
        "folder='DOCS'",
        "menu='off'",
    ] {
        assert!(
            config(&format!(
                "sections=[{{id='blog',label='Blog',folder='docs'}},{{id='x',label='X',{bad}}}]"
            ))
            .is_err(),
            "{bad}"
        );
    }
    let sections = config(THREE).unwrap().sections;
    for file in [
        "orphan.md",
        "other/text.md",
        "blog/archive.md",
        "projects/index.md",
    ] {
        let root = tempfile::tempdir().unwrap();
        write(
            root.path(),
            file,
            "title: NotPublished\nvisibility: public",
            "Text",
        );
        let original = fs::read(root.path().join(file)).unwrap();
        assert!(
            posts::Catalog::check(root.path(), true, &sections).is_err(),
            "{file}"
        );
        let catalog = posts::Catalog::load_sections(root.path(), &sections).unwrap();
        assert!(catalog.entries().is_empty());
        assert_eq!(fs::read(root.path().join(file)).unwrap(), original);
    }
}
