use super::*;

fn ordered(page: &str, values: &[&str]) {
    let mut rest = page;
    for value in values {
        rest = rest
            .split_once(value)
            .unwrap_or_else(|| panic!("missing or out of order: {value}"))
            .1;
    }
}

#[tokio::test]
async fn b161_folder_menu_order_listing_links_and_search() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for (path, title, weight) in [
        ("a", "Alpha", 20),
        ("z", "Zulu", 1),
        ("z/first", "Zulu / Sub", 1),
        ("z/other", "Beta", 2),
        ("z/mirror", "Beta", 2),
        ("unused", "EmptyHidden", 1),
        ("projects", "Outside", 1),
    ] {
        write(
            root,
            &format!("{path}/_index.md"),
            &format!("title: {title}\nweight: {weight}"),
            "NeverIndexedNotes",
        );
    }
    let file = root.join("z/first/_index.md");
    let metadata = "---\ntitle: Zulu / Sub\nweight: 1\ndescription: 'Review <script> & learn'\naliases: [Old/Section]\n---\nNeverIndexedNotes";
    fs::write(&file, metadata).unwrap();
    for (path, title, date) in [
        ("a/intro.md", "AlphaArticle", "2026-01-06"),
        ("z/own.md", "DirectOld", "2026-01-01"),
        ("z/new/index.md", "DirectNew", "2026-01-03"),
        ("z/first/child.md", "NestedArticle", "2026-01-07"),
        ("z/other/sub.md", "SiblingOne", "2026-01-05"),
        ("z/mirror/sub.md", "SiblingTwo", "2026-01-05"),
        ("default-name/post.md", "NoConfig", "2026-02-01"),
    ] {
        write(
            root,
            path,
            &format!(
                "title: {title}\ndate: {date}\ncategory: Obsolete\ntags: [Common]\nvisibility: public"
            ),
            "FolderQuery",
        );
    }
    write(
        root,
        "projects/link.md",
        "title: Linked\nvisibility: public",
        "[OldLink](/blog/?category=Old%2FSection) [NewLink](/blog/?folder=z%2Ffirst)",
    );
    let router = app(root, Path::new("themes/sidewalk"));
    let page = request(&router, "/blog/", None, 200).await;
    let nav = page
        .split_once("<aside>")
        .unwrap()
        .1
        .split_once("</aside>")
        .unwrap()
        .0;
    ordered(
        nav,
        &[
            "?folder=z\"",
            "?folder=z%2Ffirst\"",
            "?folder=z%2Fmirror\"",
            "?folder=z%2Fother\"",
            "?folder=a\"",
            "?folder=default%2Dname\"",
        ],
    );
    assert!(nav.contains("<span>Zulu</span><b>5</b>"));
    // B167. Sidewalk starts folded, but a folder link or post reveals its path.
    assert_eq!(nav.matches("<details>").count(), 1);
    assert!(!nav.contains("<details open>"));
    absent(
        &page,
        &[
            "Obsolete",
            "Unused",
            "EmptyHidden",
            "Outside",
            "NeverIndexedNotes",
            "_index.md",
        ],
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), metadata);
    let z = request(&router, "/blog/?folder=z", None, 200).await;
    assert_eq!(z.matches("<details open>").count(), 1);
    let main = z.split_once("<main").unwrap().1;
    ordered(
        main,
        &[
            "?folder=z%2Ffirst",
            "?folder=z%2Fmirror",
            "?folder=z%2Fother",
            "DirectNew",
            "DirectOld",
        ],
    );
    absent(
        main,
        &["NestedArticle", "AlphaArticle", "SiblingOne", "SiblingTwo"],
    );
    let child = request(&router, "/blog/?folder=z%2Ffirst", None, 200).await;
    assert!(child.contains("NestedArticle") && child.contains("Review &lt;script&gt; &amp; learn"));
    assert!(
        child.contains("name=\"folder\" value=\"z&#x2f;first\"")
            || child.contains("name=\"folder\" value=\"z/first\"")
    );
    let selected = request(&router, "/blog/z/first/child/", None, 200).await;
    assert_eq!(selected.matches("<details open>").count(), 1);
    assert!(selected.contains("?folder=z%2Ffirst\" aria-current=\"page\""));
    let results = request(&router, "/blog/?folder=z&q=FolderQuery", None, 200).await;
    assert_eq!(results.matches("class=\"post-link\"").count(), 5);
    absent(&results, &["AlphaArticle", "class=\"subfolders\""]);
    let links = request(&router, "/projects/link/", None, 200).await;
    assert!(links.contains("OldLink") && links.contains("NewLink"));
    assert!(
        request(&router, "/blog/?category=Old%2FSection", None, 200)
            .await
            .contains("NestedArticle")
    );
    for url in [
        "/blog/z/first/_index/",
        "/blog/?folder=unused",
        "/blog/?folder=z&tag=Common",
        "/blog/?folder=z&page=3",
        "/blog/?folder=projects",
        "/blog/?folder=..",
    ] {
        request(&router, url, None, 404).await;
    }
    for url in ["/rss.xml", "/sitemap.xml", "/blog/?q=NeverIndexedNotes"] {
        let res = request(&router, url, None, 200).await;
        absent(&res, &["_index.md", "EmptyHidden", "Review &lt;script&gt;"]);
    }
    write(root, "z/_index.md", "title: LastFolder\nweight: 55", "");
    let fresh = request(&router, "/blog/", None, 200).await;
    ordered(&fresh, &["?folder=a\"", "LastFolder"]);
}

#[tokio::test]
async fn b161_empty_parent_and_paging() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    for i in 0..14 {
        write(
            root,
            &format!("root/sub/post{i:02}.md"),
            &format!("title: Sample{i:02}\nvisibility: public"),
            "Body",
        );
    }
    let router = app(root, Path::new("themes/sidewalk"));
    let page = request(&router, "/blog/?folder=root", None, 200).await;
    assert!(page.contains("class=\"subfolders\""));
    absent(&page, &["아직 공개된 글이 없습니다", "Sample01"]);
    let page = request(&router, "/blog/?folder=root%2Fsub", None, 200).await;
    assert_eq!(page.matches("class=\"post-link\"").count(), 10);
    assert!(page.contains("?folder=root%2Fsub&amp;page=2"));
    let page = request(&router, "/blog/?folder=root%2Fsub&page=2", None, 200).await;
    assert_eq!(page.matches("class=\"post-link\"").count(), 4);
    assert!(page.contains("Sample13"));
    assert!(
        request(&router, "/blog/?folder=root&q=Sample&page=2", None, 200)
            .await
            .contains("Sample13")
    );
}

#[tokio::test]
async fn b162_parent_visibility_applies_before_publication_and_image_caching() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let policy = |value: &str| {
        write(
            root,
            "vault/_index.md",
            &format!("title: RestrictedTree\nvisibility: {value}\naliases: [Former]"),
            "",
        )
    };
    write(
        root,
        "vault/leaf/_index.md",
        "title: RestrictedLeaf\nvisibility: public\naliases: [Former/Leaf]",
        "",
    );
    write(
        root,
        "vault/leaf/shown.md",
        "title: ChildPublic\nvisibility: public\ntags: [HiddenTag]\nseries: HiddenSeries",
        "ChildContent\n\n![image](shown.assets/pic.png)",
    );
    fs::create_dir_all(root.join("vault/leaf/shown.assets")).unwrap();
    fs::write(root.join("vault/leaf/shown.assets/pic.png"), b"image body").unwrap();
    write(
        root,
        "vault/leaf/locked.md",
        &format!(
            "title: ChildLock\nvisibility: public\npassword_hash: {}",
            hash()
        ),
        "ChildProtectedBody",
    );
    write(
        root,
        "vault/leaf/own.md",
        "title: OwnPrivate\nvisibility: private",
        "OwnBody",
    );
    write(
        root,
        "vault/leaf/draft.md",
        "title: OwnDraft\nvisibility: draft",
        "DraftBody",
    );
    write(
        root,
        "outside.md",
        "title: KeepThis\nvisibility: public",
        "[FolderTarget](/blog/?folder=vault%2Fleaf) [AliasTarget](/blog/?category=Former%2FLeaf) [OutsideTarget](https://example.org/blog/?folder=vault) [InnerTarget](vault/leaf/shown.md)",
    );
    let router = app(root, Path::new("themes/sidewalk"));
    let shown = "/blog/vault/leaf/shown/";
    let locked = "/blog/vault/leaf/locked/";
    let first = request(&router, shown, None, 200).await;
    let image = image_url(&first);
    image_bytes(&router, image, "", 200).await;
    let unchanged = fs::read(root.join("vault/leaf/shown.md")).unwrap();
    assert!(
        request(&router, "/blog/outside/", None, 200)
            .await
            .contains("FolderTarget")
    );
    assert!(
        request(&router, "/rss.xml", None, 200)
            .await
            .contains("ChildPublic")
    );

    // Start with a cached public image and no parent metadata. Request the image
    // first after the change so no HTML load can mask an authorization bug.
    policy("private");
    image_bytes(&router, image, "", 404).await;
    for url in [
        "/",
        "/blog/",
        "/blog/?q=Child",
        "/rss.xml",
        "/sitemap.xml",
        "/blog/outside/",
    ] {
        let page = request(&router, url, None, 200).await;
        absent(
            &page,
            &[
                "RestrictedTree",
                "RestrictedLeaf",
                "ChildPublic",
                "ChildContent",
                "HiddenTag",
                "HiddenSeries",
                "ChildLock",
                "OwnPrivate",
                "OwnDraft",
                "FolderTarget",
                "AliasTarget",
                "OutsideTarget",
                "InnerTarget",
                "vault",
                "Former",
            ],
        );
    }
    for url in [
        "/blog/?folder=vault",
        "/blog/?folder=vault%2Fleaf",
        "/blog/?category=Former%2FLeaf",
        "/blog/?category=vault",
        "/blog/?series=HiddenSeries",
        "/blog/?tag=HiddenTag",
        "/blog/vault/leaf/draft/",
    ] {
        request(&router, url, None, 404).await;
    }
    let (direct, cookie) = image_page(&router, shown, None).await;
    assert!(direct.contains("ChildContent") && direct.contains("noindex"));
    let private = image_url(&direct);
    assert_ne!(image, private);
    image_bytes(&router, private, "", 404).await;
    image_bytes(&router, private, &cookie, 200).await;
    let form = request(&router, locked, None, 200).await;
    assert!(form.contains("name=\"password\"") && form.contains("noindex"));
    absent(&form, &["ChildProtectedBody"]);
    absent(
        &request(&router, locked, Some("wrong"), 403).await,
        &["ChildProtectedBody"],
    );
    let opened = request(&router, locked, Some("P@ssw0rd"), 200).await;
    assert!(opened.contains("ChildProtectedBody") && opened.contains("noindex"));
    policy("draft");
    image_bytes(&router, private, &cookie, 404).await;
    for path in [shown, locked, "/blog/vault/leaf/own/"] {
        request(&router, path, None, 404).await;
    }
    policy("privatee");
    request(&router, shown, None, 404).await;
    assert!(posts::Catalog::check(root, false, &sections::Sections::default()).is_err());
    assert!(
        request(&router, "/blog/", None, 200)
            .await
            .contains("KeepThis")
    );

    policy("public");
    let visible = request(&router, "/blog/", None, 200).await;
    assert!(visible.contains("ChildPublic") && visible.contains("ChildLock"));
    absent(&visible, &["OwnPrivate", "OwnDraft"]);
    request(&router, "/blog/vault/leaf/draft/", None, 404).await;
    assert!(
        request(&router, "/blog/vault/leaf/own/", None, 200)
            .await
            .contains("noindex")
    );
    assert_eq!(
        fs::read(root.join("vault/leaf/shown.md")).unwrap(),
        unchanged
    );
    assert!(
        request(&router, "/blog/?category=Former%2FLeaf", None, 200)
            .await
            .contains("ChildPublic")
    );
    assert!(
        request(&router, "/blog/outside/", None, 200)
            .await
            .contains("AliasTarget")
    );
}

#[tokio::test]
async fn b162_project_folder_and_index_bundle_follow_parent_scope() {
    let (d, router) = fixture();
    let root = d.path();
    write(
        root,
        "projects/demos/show.md",
        "title: BuriedProject\nvisibility: public",
        "ProjectBody",
    );
    write(root, "projects/demos/_index.md", "visibility: private", "");
    write(
        root,
        "bundle/index.md",
        "title: BundleHidden\nvisibility: public",
        "BundleBody",
    );
    write(root, "bundle/_index.md", "visibility: private", "");
    for url in ["/", "/blog/", "/projects/", "/sitemap.xml", "/rss.xml"] {
        absent(
            &request(&router, url, None, 200).await,
            &["BuriedProject", "BundleHidden", "/bundle/", "/demos/"],
        );
    }
    for url in ["/blog/bundle/", "/projects/demos/show/"] {
        assert!(request(&router, url, None, 200).await.contains("noindex"));
    }
}

#[tokio::test]
async fn b161_duplicate_alias_does_not_break_public_folders() {
    let dir = tempfile::tempdir().unwrap();
    for path in ["a", "b"] {
        write(
            dir.path(),
            &format!("{path}/_index.md"),
            "aliases: [Legacy]",
            "",
        );
        write(
            dir.path(),
            &format!("{path}/post.md"),
            "title: Article\nvisibility: public",
            "body",
        );
    }
    let router = app(dir.path(), Path::new("themes/sidewalk"));
    request(&router, "/blog/?category=Legacy", None, 404).await;
    request(&router, "/blog/?folder=a", None, 200).await;
    request(&router, "/blog/?folder=b", None, 200).await;
    let err = posts::Catalog::check(dir.path(), false, &sections::Sections::default()).unwrap_err();
    assert!(err.to_string().contains("Legacy"));
}
