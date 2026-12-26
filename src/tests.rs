mod content_sections;
mod folders;
mod referrer;
mod visit_proxy;
mod world_meter;

use super::*;
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, header},
};
use std::{path::Path, sync::OnceLock};
use tempfile::TempDir;
use tower::ServiceExt;

fn write(root: &Path, file: &str, meta: &str, body: &str) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("---\r\n{meta}\r\n---\r\n{body}")).unwrap();
}

fn app(root: &Path, theme_dir: &Path) -> Router {
    app_with_shared_hash(root, theme_dir, None)
}

fn app_with_shared_hash(
    root: &Path,
    theme_dir: &Path,
    post_password_hash: Option<String>,
) -> Router {
    let config = Config {
        source: None,
        content_dir: root.to_owned(),
        sections: Default::default(),
        site_title: "A & B".into(),
        base_url: "https://example.org".into(),
        listen: String::new(),
        theme: String::new(),
        post_password_hash,
        hot_reload: false,
        database: None,
        geoip_db: None,
        visit_details: None,
        visit_details_days: None,
        visit_user_agent: Default::default(),
        visit_referrer: Default::default(),
        visit_map_auto: false,
        visit_proxy: None,
        telegram: None,
        world: Default::default(),
        management_port: None,
        features: storage::Features::default(),
    };
    web::routers(config, theme::Theme::load(theme_dir).unwrap())
        .unwrap()
        .0
}

fn fixture() -> (TempDir, Router) {
    let dir = tempfile::tempdir().unwrap();
    let router = app(dir.path(), Path::new("themes/default"));
    (dir, router)
}

fn hash() -> &'static str {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| auth::hash_password("P@ssw0rd").unwrap())
}

async fn request(app: &Router, url: &str, password: Option<&str>, status: u16) -> String {
    let builder = Request::builder().uri(url);
    let request = match password {
        None => builder.body(Body::empty()),
        Some(pw) => builder
            .method("POST")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(format!("password={pw}"))),
    };
    let response = app.clone().oneshot(request.unwrap()).await.unwrap();
    assert_eq!(response.status().as_u16(), status, "{url}");
    assert_eq!(
        response.headers()[header::CACHE_CONTROL],
        "private, no-store"
    );
    assert!(!response.headers().contains_key(header::SET_COOKIE));
    let body = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    String::from_utf8(body.to_vec()).unwrap()
}

fn absent(page: &str, forbidden: &[&str]) {
    for token in forbidden {
        assert!(
            !page.contains(token),
            "unexpected content in response: {token}"
        );
    }
}

// B81. Test real responses, including already cached search excerpts after a publication change.
#[tokio::test]
async fn public_links_follow_visibility_without_title_or_url_leaks() {
    let (dir, router) = fixture();
    let root = dir.path();
    let id = uuid::Uuid::new_v4();
    let target = |state: &str, protection: &str| {
        write(
            root,
            "secret-route.md",
            &format!(
                "id: {id}\ntitle: FormerHeadline\nvisibility: {state}\ncategory: HiddenClass\ntags: [SecretTag]\nseries: HiddenSeries\n{protection}"
            ),
            "FormerParagraph",
        )
    };
    target("public", "");
    write(
        root,
        "ref.md",
        "title: LinkedFromHere\nvisibility: public\nog_image: https://example.org/blog/secret-route/",
        r#"VisibleText [SecretRelative](secret-route.md) [SecretRoot](/blog/secret-route/)
[SecretAbsolute](https://example.org/blog/secret-route/?src=x#note)
[SecretEncoded](https://EXAMPLE.org/blog/%73ecret-route/)
[SecretLegacy](http://example.org/secret-route/)
[SecretSource](https://example.org/secret-route.md)
[External](https://elsewhere.example/blog/allowed/)
[Invitation](https://example.org/_share/#NeverPrintThisLink)
![SecretImage](https://example.org/blog/secret-route/)
## Topic [SecretHeading](https://example.org/blog/secret-route/)"#,
    );
    let source = request(&router, "/blog/ref/", None, 200).await;
    assert!(source.contains("SecretAbsolute") && source.contains("SecretRelative"));
    absent(&source, &["Invitation", "NeverPrintThisLink"]);
    assert!(
        request(&router, "/blog/?q=SecretAbsolute", None, 200)
            .await
            .contains("LinkedFromHere")
    );
    for state in ["private", "draft"] {
        target(state, "");
        for route in [
            "/",
            "/blog/",
            "/blog/?q=VisibleText",
            "/blog/ref/",
            "/projects/",
            "/rss.xml",
            "/sitemap.xml",
            "/robots.txt",
            "/blog/?q=FormerPar",
        ] {
            let page = request(&router, route, None, 200).await;
            absent(
                &page,
                &[
                    "FormerHeadline",
                    "FormerParagraph",
                    "HiddenClass",
                    "HiddenSeries",
                    "SecretTag",
                    "secret-route",
                    "SecretRelative",
                    "SecretRoot",
                    "SecretAbsolute",
                    "SecretEncoded",
                    "SecretLegacy",
                    "SecretSource",
                    "SecretHeading",
                    "SecretImage",
                ],
            );
            if route == "/blog/ref/" {
                assert!(
                    page.contains("VisibleText")
                        && page.contains("elsewhere.example/blog/allowed/")
                );
            }
        }
        for needle in ["SecretAbsolute", "SecretLegacy", "SecretHeading"] {
            let query = format!("/blog/?q={needle}");
            absent(
                &request(&router, &query, None, 200).await,
                &["LinkedFromHere"],
            );
        }
        request(&router, "/secret-route/", None, 404).await;
        let reply = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/blog/secret-route/")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reply.headers()[header::CACHE_CONTROL], "private, no-store");
        if state == "private" {
            assert_eq!(reply.status(), 200);
            assert_eq!(reply.headers()["x-robots-tag"], "noindex, nofollow");
            assert!(
                request(&router, "/blog/secret-route/", None, 200)
                    .await
                    .contains("FormerParagraph")
            );
        } else {
            assert_eq!(reply.status(), 404);
            request(&router, "/blog/secret-route/", Some("P@ssw0rd"), 404).await;
        }
    }
    for state in ["public", "private"] {
        target(state, &format!("password_hash: '{}'", hash()));
        for route in [
            "/blog/",
            "/rss.xml",
            "/blog/ref/",
            "/blog/?q=FormerPar",
            "/sitemap.xml",
        ] {
            let page = request(&router, route, None, 200).await;
            absent(
                &page,
                &[
                    "FormerParagraph",
                    "SecretTag",
                    "HiddenClass",
                    "HiddenSeries",
                    "$argon2",
                ],
            );
            if state == "private" {
                absent(
                    &page,
                    &[
                        "FormerHeadline",
                        "secret-route",
                        "SecretAbsolute",
                        "SecretRoot",
                    ],
                );
            }
        }
        let direct = "/blog/secret-route/";
        absent(
            &request(&router, direct, None, 200).await,
            &["FormerParagraph"],
        );
        absent(
            &request(&router, direct, Some("wrong"), 403).await,
            &["FormerParagraph"],
        );
        assert!(
            request(&router, direct, Some("P@ssw0rd"), 200)
                .await
                .contains("FormerParagraph")
        );
        absent(
            &request(&router, direct, None, 200).await,
            &["FormerParagraph"],
        );
    }
}

// B43. 편집기에서 이미 만든 ID는 초안 열람과 파일 이동 후에도 유지한다.
#[tokio::test]
async fn innk_editor_workspace() {
    let (dir, router) = fixture();
    let root = dir.path();
    let id = uuid::Uuid::new_v4();
    let meta = format!(
        "id: {id}\ntitle: \"Editor: first\"\ndate: 2026-12-13\nvisibility: draft\ntags: [\"Rust\",\"서버\"]"
    );
    write(root, "draft.md", &meta, "EditorBody");
    let draft = root.join("draft.md");
    let original = fs::read_to_string(&draft).unwrap();
    request(&router, "/blog/draft/", None, 404).await;
    assert_eq!(fs::read_to_string(&draft).unwrap(), original);
    let folder = root.join("notes");
    fs::create_dir(&folder).unwrap();
    let moved = folder.join("guide.md");
    fs::rename(draft, &moved).unwrap();
    let published = original.replace("visibility: draft", "visibility: \"public\"");
    fs::write(&moved, &published).unwrap();
    let page = request(&router, "/blog/notes/guide/", None, 200).await;
    assert!(page.contains("Editor: first") && page.contains("EditorBody"));
    let catalog = posts::Catalog::load(root).unwrap();
    assert_eq!(catalog.get("blog/notes/guide/").unwrap().id, Some(id));
    assert_eq!(fs::read_to_string(moved).unwrap(), published);
    let feed = request(&router, "/rss.xml", None, 200).await;
    let xml = quick_xml::escape::unescape(&feed).unwrap();
    assert!(xml.contains("<link>https://example.org/blog/notes/guide/</link>"));
}

// B01–B187. 문서 복사본에서 검사해 테스트가 원본에 ID를 기록하지 않도록 한다.
#[tokio::test]
async fn documentation_preview() {
    let mut config = Config::load("docs/preview.toml").unwrap();
    config.database = None;
    config.geoip_db = None;
    assert_eq!(config.content_dir, Path::new("docs/implementation"));
    let docs = tempfile::tempdir().unwrap();
    fn copy_docs(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let dest = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_docs(&entry.path(), &dest);
            } else if entry.file_type().unwrap().is_file() {
                fs::copy(entry.path(), dest).unwrap();
            }
        }
    }
    copy_docs(&config.content_dir, docs.path());
    config.content_dir = docs.path().to_owned();
    let theme = theme::Theme::load(&Path::new("themes").join(&config.theme)).unwrap();
    let app = web::routers(config, theme).unwrap().0;
    let mut blog = String::new();
    let mut url = String::from("/blog/");
    for number in 1.. {
        let html = request(&app, &url, None, 200).await;
        blog.push_str(&html);
        let Some((_, next)) = html.split_once("rel=\"next\" href=\"") else {
            break;
        };
        url = quick_xml::escape::unescape(next.split_once('"').unwrap().0)
            .unwrap()
            .into_owned();
        assert_eq!(url, format!("/blog/?page={}", number + 1));
    }
    let feed = request(&app, "/rss.xml", None, 200).await;
    let features = include_str!("../docs/features.md");
    let mut count = 0;
    for row in features.lines().filter(|line| line.starts_with("| [B")) {
        let id = row.split_once('[').unwrap().1.split_once(']').unwrap().0;
        let slug = id.to_ascii_lowercase();
        assert!(row.contains(&format!("(implementation/{slug}.md)")));
        let page = request(&app, &format!("/blog/{slug}/"), None, 200).await;
        for html in [&blog, &feed, &page] {
            assert!(html.contains(&format!("{id} ·")), "missing {id}");
        }
        count += 1;
    }
    assert!(count >= 187);
    // B45–B187. The published guide must describe the same operations as the feature index.
    for (path, marker) in [
        ("/blog/b43/", "buildImageDecorations"),
        ("/blog/b45/", "remember_workspace"),
        ("/blog/b46/", "Workspace::search"),
        ("/blog/b47/", "onNodePointerDown"),
        ("/blog/b48/", "BlogEngine::page_url"),
        ("/blog/b49/", "toggleProperties"),
        ("/blog/b49/", "handlePaste"),
        ("/blog/b49/", "saveContent"),
        ("/blog/b50/", "cycleTheme"),
        ("/blog/b51/", "createFindPanel"),
        ("/blog/b51/", "openReplacePanel"),
        ("/blog/b52/", "fenceLayout"),
        ("/blog/b52/", "dispatchWithFences"),
        ("/blog/b52/", "foldedOffset"),
        ("/blog/b52/", "check_code_fences"),
        ("/blog/b53/", "inn-agent"),
        ("/blog/b53/", "save_edits"),
        ("/blog/b53/", "encodeChanges"),
        ("/blog/b53/", "loopback_agent.py"),
        ("/blog/b54/", "BlogEngine"),
        ("/blog/b54/", "Storage"),
        ("/blog/b54/", "ContentTree"),
        ("/blog/b54/", "WorkspaceCapabilities"),
        ("/blog/b54/", "with_tool"),
        ("/blog/b54/", "windows_capabilities.py"),
        ("/blog/b55/", "CronScheduler"),
        ("/blog/b55/", "run_job.py"),
        ("/blog/b55/", "windows_plugins.py"),
        ("/blog/b56/", "series_previous"),
        ("/blog/b56/", "series_next"),
        ("/blog/b56/", "catalog.html"),
        ("/blog/b57/", "LocalPlugins::run"),
        ("/blog/b57/", "INN_PLUGIN_DATA"),
        ("/blog/b57/", "windows_local_plugins.py"),
        ("/blog/b58/", "HugoMove::commit"),
        ("/blog/b58/", "ImageLayout::link"),
        ("/blog/b59/", "imageMarkdown"),
        ("/blog/b59/", "data-align=\"center\""),
        ("/blog/b59/", "<img src=\"/images/"),
        ("/blog/b60/", "characterCompletions"),
        ("/blog/b60/", "inn.characters.v1"),
        ("/blog/b60/", "check_favorites"),
        ("/blog/b61/", "minimapLayout"),
        ("/blog/b61/", "paintMinimap"),
        ("/blog/b61/", "check_navigation"),
        ("/blog/b61/", "<img src=\"/images/"),
        ("/blog/b62/", "deploy.py"),
        ("/blog/b62/", "check_sites.py"),
        ("/blog/b62/", "check_editor.py"),
        ("/blog/b62/", "inn-remote-test"),
        ("/blog/b62/", "verify_site"),
        ("/blog/b63/", "remote_site_dir"),
        ("/blog/b63/", "site_directory"),
        ("/blog/b63/", "INN.local.client.json"),
        ("/blog/b63/", "windows_multisite.py"),
        ("/blog/b63/", "<img src=\"/images/"),
        ("/blog/b64/", "coordsAtPos"),
        ("/blog/b64/", "EditorView.scrollIntoView"),
        ("/blog/b64/", "windows_dialogs.py"),
        ("/blog/b64/", "<img src=\"/images/"),
        ("/blog/b65/", "confirmLeave"),
        ("/blog/b65/", "finishDecision"),
        ("/blog/b65/", "cancelDecision"),
        ("/blog/b65/", "confirmDelete"),
        ("/blog/b65/", "windows_dialogs.py"),
        ("/blog/b65/", "<img src=\"/images/"),
        ("/blog/b66/", "initialCharacterCategory"),
        ("/blog/b66/", "previewCharacter"),
        ("/blog/b66/", "characterPreview"),
        ("/blog/b66/", "check_preview"),
        ("/blog/b66/", "late_image"),
        ("/blog/b66/", "<img src=\"/images/"),
        ("/blog/b67/", "createToolTabs"),
        ("/blog/b67/", "stopTerminal"),
        ("/blog/b67/", "windows_capabilities.py"),
        ("/blog/b68/", "inspect_site"),
        ("/blog/b68/", "close_site_preview"),
        ("/blog/b68/", "inspect_without_detaching"),
        ("/blog/b69/", "togglePublication"),
        ("/blog/b69/", "editor_entries"),
        ("/blog/b69/", "windows_visibility.py"),
        ("/blog/b69/", "visibility"),
        ("/blog/b70/", "server_restart"),
        ("/blog/b70/", "PreviewServers"),
        ("/blog/b70/", "restart_service"),
        ("/blog/b70/", "windows_restart.py"),
        ("/blog/b71/", "sync_key"),
        ("/blog/b71/", "prepareSync"),
        ("/blog/b71/", "check_sync.py"),
        ("/blog/b72/", "Deploy Theme"),
        ("/blog/b72/", "validate_innk"),
        ("/blog/b72/", "validate_hugo"),
        ("/blog/b72/", "windows_deploy_theme.py"),
        ("/blog/b73/", "Archive URL"),
        ("/blog/b73/", "Manage Archives"),
        ("/blog/b73/", "Snapshot::open"),
        ("/blog/b73/", "snapshot.html"),
        ("/blog/b74/", "visitor_report"),
        ("/blog/b74/", "visit_details = true"),
        ("/blog/b74/", "최근 24시간"),
        ("/blog/b74/", "만료 없이"),
        ("/blog/b74/", "visit_log"),
        ("/blog/b74/", "region_views"),
        ("/blog/b74/", "Natural Earth"),
        ("/blog/b74/", "windows_visits.py"),
        ("/blog/b75/", "visit_map_auto"),
        ("/blog/b75/", "visit_destination"),
        ("/blog/b75/", "서버 IP로 복원"),
        ("/blog/b75/", "visit-map.test.mjs"),
        ("/blog/b75/", "<img src=\"/images/"),
        ("/blog/b76/", "npm run build:debug"),
        ("/blog/b76/", "standalone-debug/im_not_notion.exe"),
        ("/blog/b76/", "debug.ico"),
        ("/blog/b76/", "invader_open.svg"),
        ("/blog/b76/", "windows_icons.py"),
        ("/blog/b76/", "<img src=\"/images/"),
        ("/blog/b77/", "onFileClick"),
        ("/blog/b77/", "selectNode"),
        ("/blog/b77/", "같은 폴더를 다시 누르면 접힙니다"),
        ("/blog/b77/", "check_section_folder"),
        ("/blog/b78/", "inBackground"),
        ("/blog/b78/", "background-tab"),
        ("/blog/b78/", "check_tool_markers"),
        ("/blog/b78/", "<img src=\"/images/"),
        ("/blog/b79/", "workspace_hash_post_password"),
        ("/blog/b79/", "setProtection"),
        ("/blog/b79/", "windows_visibility.py"),
        ("/blog/b79/", "<img src=\"/images/"),
        ("/blog/b80/", "togglePublication"),
        ("/blog/b80/", "mergeSavedHeader"),
        ("/blog/b80/", "<img src=\"/images/"),
        ("/blog/b81/", "visible_absolute"),
        ("/blog/b81/", "noindex, nofollow"),
        ("/blog/b82/", "matching_protected"),
        ("/blog/b82/", "share_keys"),
        ("/blog/b82/", "<img src=\"/images/"),
        ("/blog/b83/", "공개 → 숨김 → 초안 → 공개"),
        ("/blog/b83/", "PostAction"),
        ("/blog/b83/", "PostLabel"),
        ("/blog/b83/", "search_closed_folder"),
        ("/blog/b83/", "<img src=\"/images/"),
        ("/blog/b84/", "Snapshot::open"),
        ("/blog/b84/", "48 KiB"),
        ("/blog/b84/", "b84_large_snapshot_stream"),
        ("/blog/b85/", "LIBSSH2_ECDSA_WINCNG"),
        ("/blog/b85/", "open_session"),
        ("/blog/b85/", "b85_windows_ssh_supports_ecdh"),
        (
            "/blog/b86/",
            "b86_markdown_category_links_follow_public_menu",
        ),
        ("/blog/b87/", "b87_file_images_follow_the_current_article"),
        ("/blog/b88/", "b88_upload_move_replace_undo_and_delete"),
        ("/blog/b89/", "b89_unreadable_password_is_isolated"),
        ("/blog/b90/", "windows_selection.py"),
        ("/blog/b91/", "tools/test_daemon.py"),
        ("/blog/b92/", "windows_community.py"),
        ("/blog/b93/", "community_management_json"),
        ("/blog/b94/", "b94_project_revalidation"),
        ("/blog/b95/", "check_find_and_images"),
        ("/blog/b96/", "b96_theme_assets"),
        ("/blog/b97/", "b97_room_state"),
        ("/blog/b98/", "b98_theme_rules"),
        ("/blog/b99/", "test_world.py"),
        ("/blog/b100/", "benchmark_world.py"),
        ("/blog/b101/", "innk.world.v2"),
        ("/blog/b101/", "test_world_schema.py"),
        ("/blog/b101/", "b101_sidewalk_idle_rejoin"),
        ("/blog/b102/", "themes/sidewalk/server/world.lua"),
        ("/blog/b102/", "test_sidewalk.py"),
        ("/blog/b102/", "--idle-seconds"),
        ("/blog/b103/", "interior.js"),
        ("/blog/b104/", "vehicle.js"),
        ("/blog/b105/", "minimap.js"),
        ("/blog/b106/", "gait.js"),
        ("/blog/b106/", "test_walk.py"),
        ("/blog/b107/", "b107"),
        ("/blog/b107/", "text_limit"),
        ("/blog/b108/", "cutaway"),
        ("/blog/b109/", "clockRate"),
        ("/blog/b110/", "groundWeather"),
        ("/blog/b110/", "test_atmosphere.py"),
        ("/blog/b111/", "countOf"),
        ("/blog/b112/", "drawInfected"),
        ("/blog/b113/", "recoil"),
        ("/blog/b114/", "recoverAt"),
        ("/blog/b115/", "finishWave"),
        ("/blog/b116/", "benchmark_sidewalk_browser.py"),
        ("/blog/b117/", "trigger"),
        ("/blog/b118/", "rainDamping"),
        ("/blog/b119/", "createRally"),
        ("/blog/b120/", "findPath"),
        ("/blog/b121/", "deliver"),
        ("/blog/b122/", "weaponRig"),
        ("/blog/b123/", "healthPanel"),
        ("/blog/b124/", "care.cure"),
        ("/blog/b125/", "paintWindow"),
        ("/blog/b126/", "topple"),
        ("/blog/b126/", "test_realism.py"),
        ("/blog/b127/", "encounter.attack"),
        ("/blog/b128/", "hunt.closest"),
        ("/blog/b129/", "crossPlayer"),
        ("/blog/b130/", "hunt.turn"),
        ("/blog/b130/", "world.max_entities"),
        ("/blog/b131/", "survival.drag"),
        ("/blog/b132/", "movementSpeed"),
        ("/blog/b133/", "wanderOffset"),
        ("/blog/b134/", "breach.door"),
        ("/blog/b134/", "test_street.py"),
        ("/blog/b135/", "elevations"),
        ("/blog/b135/", "paintWindow"),
        ("/blog/b136/", "depthAt"),
        ("/blog/b136/", "test_depth.py"),
        ("/blog/b137/", "gaze"),
        ("/blog/b137/", "visible"),
        ("/blog/b138/", "care.injure"),
        ("/blog/b138/", "5%"),
        ("/blog/b139/", "fallPose"),
        ("/blog/b139/", "floorHit"),
        ("/blog/b140/", "paintContact"),
        ("/blog/b140/", "test_predation.py"),
        ("/blog/b146/", "최근 24시간"),
        ("/blog/b146/", "countryView"),
        ("/blog/b147/", "Referer"),
        ("/blog/b147/", "visit_log"),
        ("/blog/b148/", "protected_read"),
        ("/blog/b148/", "INNK_TELEGRAM_BOT_TOKEN"),
        ("/blog/b149/", "서버 접속"),
        ("/blog/b149/", "b149_manual_join"),
        ("/blog/b150/", "townsInView"),
        ("/blog/b151/", "notifications.json"),
        ("/blog/b151/", "저장 필요"),
        ("/blog/b151/", "테스트는 왔는데 방문 알림이 오지 않을 때"),
        ("/blog/b151/", "{{message}}"),
        ("/blog/b152/", "Rule::matches"),
        ("/blog/b152/", "{{activity}}"),
        ("/blog/b153/", "innk_visit"),
        ("/blog/b153/", "Openings::receipt"),
        ("/blog/b154/", "password_failed"),
        ("/blog/b154/", "activity_filters"),
        ("/blog/b155/", "include_ip"),
        ("/blog/b155/", "203.0.113.42"),
        ("/blog/b155/", "include_location"),
        ("/blog/b155/", "record_with_location"),
        ("/blog/b155/", "{{ip}}"),
        ("/blog/b155/", "{{location}}"),
        ("/blog/b155/", "{{country}}"),
        ("/blog/b155/", "{{region}}"),
        ("/blog/b155/", "{{city}}"),
        ("/blog/b156/", "content_sections"),
        ("/blog/b156/", "Sections::for_path"),
        ("/blog/b156/", "windows_sections.py"),
        ("/blog/b157/", "client_name"),
        ("/blog/b157/", "Googlebot"),
        ("/blog/b157/", "windows_activity.py"),
        ("/blog/b158/", "visit_user_agent"),
        ("/blog/b158/", "userAgentHint"),
        ("/blog/b158/", "UserAgentLog::recorded"),
        ("/blog/b159/", "visit_referrer"),
        ("/blog/b159/", "referrer_domain"),
        ("/blog/b159/", "latestReferrerHint"),
        ("/blog/b159/", "<img src=\"/images/"),
        ("/blog/b160/", "필터 제외"),
        ("/blog/b160/", "exclude_visits"),
        ("/blog/b160/", "windows_visit_filters.py"),
        ("/blog/b160/", "<img src=\"/images/"),
        ("/blog/b161/", "Index::resolve_aliases"),
        ("/blog/b161/", "folder_navigation"),
        ("/blog/b161/", "<img src=\"/images/"),
        ("/blog/b162/", "CatalogCache::for_image"),
        ("/blog/b162/", "visibility: private"),
        ("/blog/b162/", "b162_"),
        ("/blog/b163/", "폴더 속성"),
        ("/blog/b163/", "Workspace::save_folder"),
        ("/blog/b163/", "<img src=\"/images/"),
        ("/blog/b164/", "collection_preview"),
        ("/blog/b164/", "b164_project_cards"),
        ("/blog/b164/", "<img src=\"/images/"),
        ("/blog/b165/", "card_preview"),
        ("/blog/b165/", "b165_project_images"),
        ("/blog/b166/", "pinned: true"),
        ("/blog/b166/", "windows_project_cards.py"),
        ("/blog/b166/", "<img src=\"/images/"),
        ("/blog/b167/", "category_default_open = false"),
        ("/blog/b167/", "b167_folder_menu"),
        ("/blog/b168/", "Workspace::order_menu_folders"),
        ("/blog/b168/", "folder_order"),
        ("/blog/b168/", "windows_folders.py"),
        ("/blog/b169/", "googleSearch"),
        ("/blog/b169/", "IPinfo"),
        ("/blog/b169/", "windows_visit_actions.py"),
        ("/blog/b169/", "<img src=\"/images/"),
        ("/blog/b170/", "visit_filters"),
        ("/blog/b170/", "INN.local.client.json"),
        ("/blog/b170/", "windows_visit_preferences.py"),
        ("/blog/b170/", "<img src=\"/images/"),
        ("/blog/b171/", "fenceDecorations"),
        ("/blog/b171/", "sourceRow"),
        ("/blog/b171/", "windows_code_blocks.py"),
        ("/blog/b171/", "<img src=\"/images/"),
        ("/blog/b172/", "Ctrl+F"),
        ("/blog/b172/", "focusSearch"),
        ("/blog/b172/", "findInDocument"),
        ("/blog/b172/", "check_find_scope"),
        ("/blog/b173/", ":wq"),
        ("/blog/b173/", "runFileCommand"),
        ("/blog/b173/", "check_pending_save"),
        ("/blog/b173/", "<img src=\"/images/"),
        ("/blog/b174/", "defaultOwner"),
        ("/blog/b174/", "routeKey"),
        ("/blog/b174/", "check_priorities"),
        ("/blog/b174/", "<img src=\"/images/"),
        ("/blog/b175/", "Ctrl+W"),
        ("/blog/b175/", "closeTab"),
        ("/blog/b175/", "check_tabs"),
        ("/blog/b175/", "<img src=\"/images/"),
        ("/blog/b176/", ":42"),
        ("/blog/b176/", "buildCodeBlockDecorations"),
        ("/blog/b176/", "check_line_numbers"),
        ("/blog/b176/", "<img src=\"/images/"),
        ("/blog/b177/", "READ"),
        ("/blog/b177/", "editFromCursor"),
        ("/blog/b177/", "windows_vim_reader.py"),
        ("/blog/b177/", "<img src=\"/images/"),
        ("/blog/b178/", "VISUAL BLOCK"),
        ("/blog/b178/", "motionRange"),
        ("/blog/b178/", "blockPut"),
        ("/blog/b178/", "windows_vim_selection.py"),
        ("/blog/b178/", "<img src=\"/images/"),
        ("/blog/b179/", "toggleVim"),
        ("/blog/b179/", "applyVimSettings"),
        ("/blog/b179/", "INSERT"),
        ("/blog/b179/", "windows_vim_switch.py"),
        ("/blog/b179/", "<img src=\"/images/"),
        ("/blog/b180/", "explorer_sections"),
        ("/blog/b180/", "createContentTree"),
        ("/blog/b180/", "windows_archives.py"),
        ("/blog/b180/", "<img src=\"/images/"),
        ("/blog/b181/", "web_images.collect"),
        ("/blog/b181/", "original_copy"),
        ("/blog/b181/", "windows_wayback.py"),
        ("/blog/b181/", "<img src=\"/images/"),
        ("/blog/b182/", "Vault.transfer"),
        ("/blog/b182/", "archive-git"),
        ("/blog/b182/", "test_git_archive.py"),
        ("/blog/b182/", "<img src=\"/images/"),
        ("/blog/b183/", "local::prepare"),
        ("/blog/b183/", "prepare_on_pc"),
        ("/blog/b183/", "test_b183_pc_capture_and_offline_publish"),
        ("/blog/b183/", "<img src=\"/images/"),
        // B184. A masked one-use request, including the PC-to-Hugo confirmation path.
        ("/blog/b184/", "SessionHeaders"),
        ("/blog/b184/", "authenticated: true"),
        ("/blog/b184/", "로그인한 페이지 공개 보관"),
        (
            "/blog/b184/",
            "test_b184_pc_curl_then_publish_offline_both_engines",
        ),
        ("/blog/b184/", "<img src=\"/images/"),
        // B185. Document tabs use saved titles and restore source line anchors.
        ("/blog/b185/", "document_title"),
        ("/blog/b185/", "documentLabels"),
        ("/blog/b185/", "restoreReadingPosition"),
        ("/blog/b185/", "windows_tabs.py"),
        ("/blog/b185/", "<img src=\"/images/"),
        // B186. Explorer layout and the public routing table have independent settings.
        ("/blog/b186/", "explorer_root"),
        ("/blog/b186/", "folderSections"),
        ("/blog/b186/", "hugoSections"),
        ("/blog/b186/", "windows_explorer.py"),
        ("/blog/b186/", "<img src=\"/images/"),
        // B187. Storage, public routes and INN views are independently configurable.
        ("/blog/b187/", "Sections::article"),
        ("/blog/b187/", "explorer_folders_only"),
        ("/blog/b187/", "blog/archive/log"),
        ("/blog/b187/", "windows_section_paths.py"),
        ("/blog/b187/", "<img src=\"/images/"),
    ] {
        assert!(
            request(&app, path, None, 200).await.contains(marker),
            "{path} is missing {marker}"
        );
    }
    let locked = "/blog/examples/locked/";
    for page in [
        blog,
        feed,
        request(&app, locked, None, 200).await,
        request(&app, locked, Some("incorrect"), 403).await,
    ] {
        assert!(page.contains("비밀번호로 보호된 글"));
        absent(
            &page,
            &[
                "비밀번호 확인을 통과했습니다",
                "비공개 예시의",
                "$argon2id$",
            ],
        );
    }
    let article = request(&app, locked, Some("P@ssw0rd"), 200).await;
    assert!(article.contains("비밀번호 확인을 통과했습니다"));
    assert!(
        request(&app, "/blog/examples/private/", None, 200)
            .await
            .contains("비공개 예시의 숨은 본문")
    );
    for path in ["/blog/examples/locked.md", "/preview.toml"] {
        request(&app, path, None, 404).await;
    }
}

// B31, B32, B33. 코드 원문과 이미지가 허용된 본문에만 들어간다.
#[tokio::test]
async fn article_tools() {
    let (dir, router) = fixture();
    let body = "```rust\nfn main() { let a = 42; }\n```\n\n```python\nprint('ok')\n```\n\n```java\nclass App {}\n```\n\n```unknown\n<script>never</script>\n```\n\n![pic](p.png)";
    write(
        dir.path(),
        "assets/index.md",
        "title: Code\nvisibility: public",
        body,
    );
    fs::write(dir.path().join("assets/p.png"), b"test").unwrap();
    let html = request(&router, "/blog/assets/", None, 200).await;
    for token in [
        "syn-rust",
        "syn-python",
        "syn-java",
        "&lt;script&gt;",
        "<img src=\"/images/",
        "src=\"/article.js\"",
    ] {
        assert!(html.contains(token), "{token}");
    }
    absent(&html, &["<script>never", "style=\"color:"]);
    let js = request(&router, "/article.js", None, 200).await;
    assert!(js.contains("clipboard.writeText") && js.contains("showModal()"));
    write(
        dir.path(),
        "assets/index.md",
        &format!("title: Code\nvisibility: public\npassword_hash: {}", hash()),
        body,
    );
    let lock = request(&router, "/blog/assets/", None, 200).await;
    absent(&lock, &["/article.js", "syn-rust", "dGVzdA==", "never"]);
    let (opened, _) = image_page(&router, "/blog/assets/", Some("P@ssw0rd")).await;
    assert!(opened.contains("syn-rust") && opened.contains("/article.js"));
}

// B34, B35. 비공개 글과 보호 글은 공유 정보와 사이트맵에서 항상 제외한다.
#[tokio::test]
async fn discovery_and_sharing() {
    let (dir, router) = fixture();
    let root = dir.path();
    write(
        root,
        "public.md",
        "title: 'A & B'\nvisibility: public\ndescription: 'Brief <tips>'\nog_image: https://example.org/image.png",
        "Body",
    );
    write(
        root,
        "summary.md",
        "title: Summary\nvisibility: public\nog_image: 'data:text/plain,No'",
        "First **sentence**. [Omit](private.md)\n\nSecond.",
    );
    write(
        root,
        "projects/tool.md",
        "title: Tool\nvisibility: public",
        "ToolBody",
    );
    for (name, state) in [
        ("private", "private"),
        ("draft", "draft"),
        ("lock", "public"),
    ] {
        let password = if name == "lock" {
            format!("\npassword_hash: {}", hash())
        } else {
            String::new()
        };
        write(
            root,
            &format!("{name}.md"),
            &format!(
                "title: {name}\nvisibility: {state}\ndescription: HiddenDesc\nog_image: https://example.org/HiddenImage{password}"
            ),
            "HiddenBody",
        );
    }
    let robots = request(&router, "/robots.txt", None, 200).await;
    assert!(robots.contains("Sitemap: https://example.org/sitemap.xml"));
    let map = request(&router, "/sitemap.xml", None, 200).await;
    let mut xml = quick_xml::Reader::from_str(&map);
    while !matches!(xml.read_event().unwrap(), quick_xml::events::Event::Eof) {}
    assert!(map.contains("https://example.org/blog/public/") && map.contains("/projects/tool/"));
    absent(&map, &["private", "draft", "/blog/lock/", "Hidden"]);
    for path in ["/", "/blog/", "/rss.xml", "/blog/lock/", "/blog/private/"] {
        let html = request(&router, path, None, 200).await;
        absent(&html, &["HiddenDesc", "HiddenImage", hash()]);
    }
    for (url, password) in [
        ("/blog/lock/", None),
        ("/blog/lock/", Some("P@ssw0rd")),
        ("/blog/private/", None),
        ("/blog/?q=body", None),
    ] {
        let html = request(&router, url, password, 200).await;
        assert!(html.contains("noindex, nofollow"));
        absent(&html, &["og:", "canonical", "HiddenDesc", "HiddenImage"]);
    }
    let html = request(&router, "/blog/public/", None, 200).await;
    assert!(html.contains("A &amp; B") && html.contains("Brief &lt;tips&gt;"));
    let decoded = quick_xml::escape::unescape(&html).unwrap();
    for token in [
        "rel=\"canonical\" href=\"https://example.org/blog/public/\"",
        "property=\"og:image\" content=\"https://example.org/image.png\"",
        "property=\"og:type\" content=\"article\"",
    ] {
        assert!(decoded.contains(token), "{token}");
    }
    let html = request(&router, "/blog/summary/", None, 200).await;
    assert!(html.contains("content=\"First sentence.\"") && html.contains("share.png"));
    absent(&html, &["Omit", "data:text/plain"]);
    let png = router
        .oneshot(Request::get("/share.png").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(png.headers()[header::CONTENT_TYPE], "image/png");
    assert!(
        to_bytes(png.into_body(), 1024 * 1024)
            .await
            .unwrap()
            .starts_with(b"\x89PNG")
    );
}

// B08
#[tokio::test]
async fn written_date() {
    let (dir, app) = fixture();
    let root = dir.path();
    write(root, "a.md", "title: Undated\nvisibility: public", "body");
    write(
        root,
        "b.md",
        "title: LeapDay\nvisibility: public\ndate: 2024-02-29",
        "body",
    );
    write(
        root,
        "c.md",
        "title: InvalidDay\nvisibility: public\ndate: 2025-02-29",
        "body",
    );
    write(
        root,
        "d.md",
        "title: Hidden\nvisibility: private\ndate: 2024-03-02",
        "body",
    );
    write(
        root,
        "e.md",
        &format!(
            "title: Locked\nvisibility: public\ndate: 2024-03-01\npassword_hash: {}",
            hash()
        ),
        "private text",
    );

    let list = request(&app, "/", None, 200).await;
    assert!(list.find("Locked").unwrap() < list.find("LeapDay").unwrap());
    assert!(list.find("LeapDay").unwrap() < list.find("Undated").unwrap());
    assert_eq!(list.matches("작성일").count(), 2);
    absent(&list, &["2024-03-02", "InvalidDay"]);
    absent(
        &request(&app, "/blog/a/", None, 200).await,
        &["<time", "작성일"],
    );
    for (url, date) in [("/blog/b/", "2024-02-29"), ("/blog/e/", "2024-03-01")] {
        let page = request(&app, url, None, 200).await;
        for html in [&list, &page] {
            assert!(html.contains(&format!("datetime=\"{date}\">작성일")));
            assert!(html.contains(&format!(">{date}</span>")));
            absent(html, &["private text"]);
        }
    }
    let rss = request(&app, "/rss.xml", None, 200).await;
    assert_eq!(rss.matches("<pubDate>").count(), 2);
    assert!(rss.contains("Thu, 29 Feb 2024 00:00:00 +0000"));
    assert!(rss.contains("Fri, 01 Mar 2024 00:00:00 +0000"));
}

fn copy_theme() -> TempDir {
    let theme = tempfile::tempdir().unwrap();
    for file in fs::read_dir("themes/default").unwrap() {
        let file = file.unwrap();
        fs::copy(file.path(), theme.path().join(file.file_name())).unwrap();
    }
    theme
}

// B17
#[tokio::test]
async fn hot_reload() {
    use tokio::time::{Duration, timeout};
    async fn wait_for_change(app: &Router, url: &str) -> String {
        timeout(Duration::from_secs(5), async {
            loop {
                let req = Request::get(url).body(Body::empty()).unwrap();
                let res = app.clone().oneshot(req).await.unwrap();
                if res.status() == 204 {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                }
                assert_eq!(res.status(), 200);
                return String::from_utf8(to_bytes(res.into_body(), 256).await.unwrap().to_vec())
                    .unwrap();
            }
        })
        .await
        .expect("변경 감지 시간 초과")
    }
    let dir = tempfile::tempdir().unwrap();
    let theme = copy_theme();
    let disabled = app(dir.path(), theme.path());
    for path in ["/_reload", "/_reload.js"] {
        request(&disabled, path, None, 404).await;
    }
    absent(&request(&disabled, "/", None, 200).await, &["/_reload.js"]);

    let mut config = Config::load("docs/preview.toml").unwrap();
    config.content_dir = dir.path().into();
    config.features = storage::Features::default();
    config.database = None;
    config.hot_reload = true;
    config.listen = "0.0.0.0:8081".into();
    assert!(
        reload::start(
            &config,
            theme::Theme::load(theme.path()).unwrap(),
            Default::default()
        )
        .is_err()
    );
    config.listen = "127.0.0.1:8081".into();
    let (app, _) = web::routers(config, theme::Theme::load(theme.path()).unwrap()).unwrap();
    let page = request(&app, "/", None, 200).await;
    assert!(page.contains("/_reload.js"));
    let attribute = |key| page.split_once(key).unwrap().1.split('"').next().unwrap();
    let version = attribute("data-page=\"");
    let style = attribute("data-style=\"");
    let url = format!("/_reload?page={version}&style={style}");
    request(&app, "/_reload.js", None, 200).await;
    // B06, B17. 여러 탭에서 같은 버전으로 확인해도 변경을 기다리며 연결을 붙들지 않는다.
    timeout(Duration::from_secs(1), async {
        for _ in 0..6 {
            assert!(request(&app, &url, None, 204).await.is_empty());
        }
    })
    .await
    .expect("변화가 없는 핫리로드 요청은 즉시 끝나야 합니다");
    fs::write(theme.path().join("style.css"), "body { color: olive }").unwrap();
    let new_style = wait_for_change(&app, &url).await;
    assert_ne!(new_style, style);
    uuid::Uuid::parse_str(&new_style).unwrap();
    assert!(
        request(&app, "/style.css", None, 200)
            .await
            .contains("olive")
    );
    let url = format!("/_reload?page={version}&style={new_style}");
    fs::write(theme.path().join("home.html"), "<body>Updated</body>").unwrap();
    assert_eq!(wait_for_change(&app, &url).await, "page");
    let home = request(&app, "/", None, 200).await;
    assert!(home.contains("Updated"));
    let version = home
        .split_once("data-page=\"")
        .unwrap()
        .1
        .split('"')
        .next()
        .unwrap();
    let url = format!("/_reload?page={version}&style={new_style}");
    write(
        dir.path(),
        "secret.md",
        &format!(
            "title: Locked\nvisibility: public\npassword_hash: {}",
            hash()
        ),
        "PrivateBody",
    );
    assert_eq!(wait_for_change(&app, &url).await, "page");
    let opened = request(&app, "/blog/secret/", Some("P@ssw0rd"), 200).await;
    assert!(opened.contains("PrivateBody"));
    absent(&opened, &["/_reload.js"]);
    absent(
        &request(&app, "/rss.xml", None, 200).await,
        &["/_reload.js", "PrivateBody"],
    );
}

// B86. Imported project links must work before and after a domain switch.
#[tokio::test]
async fn b86_markdown_category_links_follow_public_menu() {
    let (dir, router) = fixture();
    let root = dir.path();
    let body = r#"Intro [RelatedLabel](/blog/?category=dev%2FC%2B%2B+%26+Rust#part)
[ParentLabel](/blog/?category=dev)
[AbsoluteLabel](https://example.org/blog/?category=dev)
[ExternalLabel](https://elsewhere.org/blog/?category=other)
[UnknownLabel](/blog/?category=unknown)
[DuplicateLabel](/blog/?category=dev&category=unknown)
[WrongLabel](/blog/hidden/?category=dev)"#;
    write(
        root,
        "ref.md",
        "title: ReferencingPage\nvisibility: public",
        body,
    );
    write(
        root,
        "projects/demo.md",
        "title: Demo\nvisibility: public",
        body,
    );
    let id = uuid::Uuid::new_v4();
    let publish = |meta: &str| {
        write(
            root,
            "guide.md",
            &format!("id: {id}\ntitle: Guide\ncategory: dev/C++ & Rust\n{meta}"),
            "guide contents",
        )
    };
    publish("visibility: public");
    let category = "/blog/?category=dev%2FC%2B%2B+%26+Rust";
    assert!(
        request(&router, category, None, 200)
            .await
            .contains("Guide")
    );
    for path in ["/blog/ref/", "/projects/", "/projects/demo/"] {
        let page = request(&router, path, None, 200).await;
        assert!(page.contains(&format!(r#"href="{category}#part">RelatedLabel</a>"#)));
        assert!(page.contains(r#"href="/blog/?category=dev">ParentLabel</a>"#));
        assert!(page.contains("AbsoluteLabel") && page.contains("ExternalLabel"));
        absent(&page, &["UnknownLabel", "DuplicateLabel", "WrongLabel"]);
    }
    let query = "/blog/?q=RelatedLabel";
    assert!(
        request(&router, query, None, 200)
            .await
            .contains("ReferencingPage")
    );
    for meta in [
        "visibility: private",
        "visibility: draft",
        &format!("visibility: public\npassword_hash: {}", hash()),
    ] {
        publish(meta);
        request(&router, category, None, 404).await;
        for path in ["/blog/ref/", "/projects/", "/projects/demo/"] {
            let page = request(&router, path, None, 200).await;
            assert!(page.contains("ExternalLabel"));
            absent(
                &page,
                &["RelatedLabel", "ParentLabel", "AbsoluteLabel", category],
            );
        }
        absent(
            &request(&router, query, None, 200).await,
            &["ReferencingPage"],
        );
    }
}

// B14
#[tokio::test]
async fn category_folding() {
    let dir = tempfile::tempdir().unwrap();
    for file in ["dev/rust/io/guide.md", "device/hardware/chip.md"] {
        write(
            dir.path(),
            file,
            "title: Example\nvisibility: public",
            "body",
        );
    }
    let theme = copy_theme();
    let settings = theme.path().join("theme.toml");
    for (options, controls, open) in [
        ("", 3, 3),
        ("category_default_open = false", 3, 0),
        (
            "category_collapsible = false\ncategory_default_open = false",
            0,
            0,
        ),
        ("category_depth = 2", 2, 2),
        ("category_depth = 1", 0, 0),
    ] {
        fs::write(&settings, options).unwrap();
        let router = app(dir.path(), theme.path());
        let html = request(&router, "/blog/", None, 200).await;
        assert_eq!(html.matches("<summary ").count(), controls, "{options}");
        assert_eq!(html.matches("<details open>").count(), open, "{options}");
        if options.contains("category_collapsible = false") {
            assert!(html.contains("<span>io</span>"));
        }
    }
    fs::write(settings, "category_default_open = false").unwrap();
    let router = app(dir.path(), theme.path());
    for (url, open) in [
        ("/blog/?category=dev%2Frust%2Fio", 2),
        ("/blog/dev/rust/io/guide/", 2),
        ("/blog/?category=device", 1),
        ("/blog/device/hardware/chip/", 1),
    ] {
        let html = request(&router, url, None, 200).await;
        assert_eq!(html.matches("<details open>").count(), open, "{url}");
        assert_eq!(html.matches("<details").count(), 3);
        let nav = html
            .split_once("<aside>")
            .unwrap()
            .1
            .split_once("</aside>")
            .unwrap()
            .0;
        assert_eq!(nav.matches("aria-current=\"page\"").count(), 1, "{url}");
    }
}

// B06
#[tokio::test]
async fn category_tree_and_theme_depth() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "dev/rust/async/io/index.md",
        "title: Bundle\nvisibility: public",
        "body",
    );
    write(
        root,
        "dev/intro.md",
        "title: Intro\nvisibility: public",
        "body",
    );
    write(
        root,
        "other.md",
        "title: Moved\nvisibility: public\ncategory: dev/rust/async",
        "body",
    );
    write(
        root,
        "device/rust/topic.md",
        "title: Unrelated\nvisibility: public",
        "body",
    );
    let theme = copy_theme();
    for (depth, expected) in [(1, 2), (2, 4), (3, 5), (0, 5)] {
        fs::write(
            theme.path().join("theme.toml"),
            format!("category_depth = {depth}"),
        )
        .unwrap();
        let app = app(root, theme.path());
        let html = request(&app, "/blog/?category=dev", None, 200).await;
        let nav = html
            .split_once("<aside>")
            .unwrap()
            .1
            .split_once("</aside>")
            .unwrap()
            .0;
        assert_eq!(nav.matches("?category=").count(), expected);
        assert!(nav.contains("<span>dev</span><b>3</b>"));
        assert!(!nav.contains("<span>io</span>"));
        for title in ["Intro", "Bundle", "Moved"] {
            assert!(html.contains(title));
        }
        absent(&html, &["Unrelated"]);
        let nested = request(&app, "/blog/?category=dev%2Frust%2Fasync", None, 200).await;
        assert!(nested.contains("Moved") && nested.contains("Bundle"));
        absent(&nested, &["Unrelated", "Intro"]);
        // B06. 이름이 같은 다른 가지와 구별하고 메뉴 깊이까지만 선택한다.
        let page = request(&app, "/blog/dev/rust/async/io/", None, 200).await;
        let selected = match depth {
            1 => "dev",
            2 => "dev%2Frust",
            _ => "dev%2Frust%2Fasync",
        };
        let menu = page
            .split_once("<aside>")
            .unwrap()
            .1
            .split_once("</aside>")
            .unwrap()
            .0;
        assert_eq!(menu.matches("aria-current=\"page\"").count(), 1);
        assert!(
            menu.contains(&format!("?category={selected}\" aria-current=\"page\"")),
            "depth {depth}, selected {:?}",
            menu.lines().find(|line| line.contains("aria-current"))
        );
    }
}

// B29. 필터와 검색을 먼저 적용하고, 메뉴와 RSS는 모든 공개 글로 계산한다.
#[tokio::test]
async fn pagination() {
    let dir = tempfile::tempdir().unwrap();
    let theme = copy_theme();
    let settings = theme.path().join("theme.toml");
    fs::write(&settings, "posts_per_page = 2").unwrap();
    let router = app(dir.path(), theme.path());
    let empty = request(&router, "/blog/", None, 200).await;
    absent(&empty, &["class=\"pagination\""]);
    for i in 1..=5 {
        write(
            dir.path(),
            &format!("dev/part{i}.md"),
            &format!(
                "title: Part{i}\nvisibility: public\ntags: [C++]\nseries: Guide\nseries_order: {i}\ndate: 2026-01-0{i}"
            ),
            &format!("Rust & SQLite body{i}"),
        );
    }
    write(
        dir.path(),
        "other.md",
        "title: Other\nvisibility: public",
        "other",
    );
    write(
        dir.path(),
        "draft.md",
        "title: Draft\nvisibility: draft",
        "hidden",
    );
    write(
        dir.path(),
        "private.md",
        "title: Hidden\nvisibility: private",
        "hidden",
    );
    let first = request(&router, "/blog/", None, 200).await;
    assert_eq!(first.matches("class=\"post-link\"").count(), 2);
    assert!(first.contains("Part5") && first.contains("Part4") && first.contains("?page=2"));
    absent(&first, &["rel=\"prev\"", "Part3", "Hidden", "Draft"]);
    let page = request(&router, "/blog/?tag=C%2B%2B&q=Rust+%26&page=2", None, 200).await;
    let decoded = quick_xml::escape::unescape(&page).unwrap();
    assert!(decoded.contains("href=\"/blog/?tag=C%2B%2B&q=Rust+%26&page=3\""));
    assert!(decoded.contains("href=\"/blog/?tag=C%2B%2B&q=Rust+%26\""));
    assert!(page.contains("body3") && page.contains("body2"));
    assert!(page.contains("class=\"count\">5</span>") && page.contains("전체 글</span><b>6</b>"));
    absent(&page, &["Part1", "body4", "Hidden", "Other"]);
    let last = request(&router, "/blog/?category=dev&page=3", None, 200).await;
    assert!(last.contains("Part1") && last.contains("rel=\"prev\""));
    absent(&last, &["rel=\"next\"", "Other"]);
    let series = request(&router, "/blog/?series=Guide&page=2", None, 200).await;
    assert!(series.find("Part3").unwrap() < series.find("Part4").unwrap());
    assert_eq!(
        request(&router, "/rss.xml", None, 200)
            .await
            .matches("<item>")
            .count(),
        6
    );
    for page in ["0", "4", "18446744073709551615"] {
        request(&router, &format!("/blog/?page={page}"), None, 404).await;
    }
    request(&router, "/blog/?page=abc", None, 400).await;
    request(&router, "/blog/?q=other&page=2", None, 404).await;
    fs::write(&settings, "posts_per_page = 0").unwrap();
    let all = request(&app(dir.path(), theme.path()), "/blog/", None, 200).await;
    assert_eq!(all.matches("class=\"post-link\"").count(), 6);
    absent(&all, &["class=\"pagination\""]);
    fs::write(settings, "posts_per_page = 1").unwrap();
    for i in 6..=10 {
        write(
            dir.path(),
            &format!("p{i}.md"),
            "title: More\nvisibility: public",
            "body",
        );
    }
    let middle = request(&app(dir.path(), theme.path()), "/blog/?page=6", None, 200).await;
    assert_eq!(middle.matches("class=\"gap\"").count(), 2);
    assert!(
        middle.contains("aria-label=\"1페이지\"") && middle.contains("aria-label=\"11페이지\"")
    );
}

// B30. 접힌 태그를 선택해도 링크가 한 번만 나오며 항상 처음 보이는 영역에 남는다.
#[tokio::test]
async fn tag_folding() {
    let dir = tempfile::tempdir().unwrap();
    let theme = copy_theme();
    write(
        dir.path(),
        "one.md",
        "title: One\nvisibility: public\ntags: [Alpha, Beta, Gamma, Zulu]",
        "body",
    );
    write(
        dir.path(),
        "hidden.md",
        "title: Hidden\nvisibility: private\ntags: [Secret]",
        "body",
    );
    for limit in [0, 1, 2, 4, 5] {
        fs::write(
            theme.path().join("theme.toml"),
            format!("tag_limit = {limit}"),
        )
        .unwrap();
        let router = app(dir.path(), theme.path());
        for path in [
            "/blog/",
            "/blog/?tag=Zulu",
            "/blog/?tag=Alpha",
            "/blog/one/",
        ] {
            let page = request(&router, path, None, 200).await;
            let menu = page
                .split_once("<aside>")
                .unwrap()
                .1
                .split_once("</aside>")
                .unwrap()
                .0;
            absent(menu, &["Secret"]);
            for name in ["Alpha", "Beta", "Gamma", "Zulu"] {
                assert_eq!(menu.matches(&format!("#{name} ")).count(), 1);
            }
            if (1..4).contains(&limit) {
                let (initial, extra) = menu.split_once("<details class=\"tag-more\">").unwrap();
                assert_eq!(initial.matches("?tag=").count(), limit);
                assert!(extra.contains(&format!("+ {}개 더보기", 4 - limit)));
                if let Some((_, name)) = path.split_once("?tag=") {
                    assert!(initial.contains(&format!("aria-current=\"page\">#{name} ")));
                }
            } else {
                absent(menu, &["tag-more"]);
            }
        }
    }
}

// B07
#[tokio::test]
async fn tag_filter_and_visibility() {
    let (dir, app) = fixture();
    let root = dir.path();
    write(
        root,
        "one.md",
        "title: First\nvisibility: public\ntags: [' C++ ', C++, ' ', 보안, Rust]",
        "body",
    );
    write(
        root,
        "two.md",
        "title: Second\nvisibility: public\ntags: [rust, 보안]",
        "body",
    );
    write(
        root,
        "private.md",
        "title: PrivateTitle\nvisibility: private\ncategory: HiddenCategory\ntags: [HiddenTag, C++]",
        "hidden",
    );
    write(
        root,
        "locked.md",
        &format!(
            "title: ProtectedTitle\nvisibility: public\npassword_hash: {}\ncategory: LockedCategory\ntags: [LockedTag, C++]",
            hash()
        ),
        "hidden",
    );
    let home = request(&app, "/blog/", None, 200).await;
    assert!(home.contains("#C++ <b>1</b>") && home.contains("#보안 <b>2</b>"));
    assert_eq!(home.matches("?tag=C%2B%2B").count(), 2);
    assert!(home.contains("ProtectedTitle"));
    for path in ["/blog/?tag=C%2B%2B", "/blog/?tag=Rust"] {
        let page = request(&app, path, None, 200).await;
        assert!(page.contains("First"));
        absent(&page, &["Second", "ProtectedTitle"]);
    }
    let both = request(&app, "/blog/?tag=%EB%B3%B4%EC%95%88", None, 200).await;
    assert!(both.contains("First") && both.contains("Second"));
    for path in [
        "/",
        "/blog/one/",
        "/blog/?tag=Rust",
        "/rss.xml",
        "/blog/locked/",
    ] {
        absent(
            &request(&app, path, None, 200).await,
            &[
                "HiddenTag",
                "HiddenCategory",
                "PrivateTitle",
                "LockedTag",
                "LockedCategory",
            ],
        );
    }
    for path in [
        "/blog/?category=HiddenCategory",
        "/blog/?category=LockedCategory",
        "/blog/?tag=HiddenTag",
        "/blog/?tag=LockedTag",
        "/blog/?tag=unknown",
    ] {
        request(&app, path, None, 404).await;
    }
    absent(
        &request(&app, "/rss.xml", None, 200).await,
        &["C++", "보안", "?tag="],
    );
}

// B26. 한글, 여러 검색어, 코드, 분류와 빈 결과를 실제 응답으로 검사한다.
#[tokio::test]
async fn blog_search() {
    let (dir, app) = fixture();
    let root = dir.path();
    write(
        root,
        "dev/rust/글.md",
        "title: 소유권 정리\nvisibility: public\ntags: [Rust, C++]\nseries: Guide\nseries_order: 2",
        "한글과 **Markdown** 문법을 함께 씁니다.\n\n```rust\nlet v = Vec::<u8>::new();\n```",
    );
    write(
        root,
        "dev/second.md",
        "title: Second\nvisibility: public\nseries: Guide\nseries_order: 1",
        "Markdown",
    );
    write(
        root,
        "more.md",
        "title: Other\nvisibility: public",
        "Markdown",
    );
    for q in [
        "%EC%86%8C%EC%9C%A0%EA%B6%8C",
        "C%2B%2B",
        "RuSt+markDOWN",
        "vec%3A%3A",
    ] {
        let html = request(&app, &format!("/blog/?q={q}"), None, 200).await;
        assert!(html.contains("소유권 정리") && html.contains("검색 결과"));
        assert_eq!(html.matches("class=\"post-link\"").count(), 1);
        absent(&html, &["Second", "Other", "<u8>"]);
    }
    let scoped = request(&app, "/blog/?category=dev%2Frust&q=++markdown+", None, 200).await;
    assert!(scoped.contains("한글과 Markdown 문법") && scoped.contains("value=\"markdown\""));
    assert!(scoped.contains("name=\"category\""));
    let clear_link = scoped
        .split_once("class=\"clear-search\"")
        .unwrap()
        .1
        .split_once('>')
        .unwrap()
        .0;
    assert!(
        clear_link.ends_with("?category=dev%2Frust\""),
        "{clear_link}"
    );
    absent(&scoped, &["Other", "Second", "**Markdown**"]);
    let series = request(&app, "/blog/?series=Guide&q=mark", None, 200).await;
    assert!(series.find("Second").unwrap() < series.find("소유권 정리").unwrap());
    absent(&series, &["Other"]);
    let empty = request(&app, "/blog/?tag=Rust&q=other", None, 200).await;
    assert!(empty.contains("일치하는 글이 없습니다") && empty.contains("name=\"tag\""));
    request(&app, "/blog/?tag=missing&q=other", None, 404).await;
    let blank = request(&app, "/blog/?q=++", None, 200).await;
    assert_eq!(blank.matches("class=\"post-link\"").count(), 3);
    let special = request(&app, "/blog/?q=%22%3Cscript%3E", None, 200).await;
    absent(&special, &["<script>"]);
    request(&app, &format!("/blog/?q={}", "a".repeat(101)), None, 400).await;
}

// B26. 제목 외에는 보호 글의 존재도 검색 결과로 유추할 수 없어야 한다.
#[tokio::test]
async fn search_visibility() {
    let (dir, app) = fixture();
    let root = dir.path();
    write(
        root,
        "locked.md",
        &format!(
            "title: VisibleLock\nvisibility: public\ntags: [SecretTag]\npassword_hash: {}",
            hash()
        ),
        "SecretBody",
    );
    write(
        root,
        "hidden.md",
        "title: SecretTitle\nvisibility: private",
        "SecretBody",
    );
    write(
        root,
        "draft.md",
        "title: SecretDraft\nvisibility: draft",
        "SecretBody",
    );
    write(
        root,
        "projects/tool.md",
        "title: SecretProject\nvisibility: public",
        "SecretBody",
    );
    write(
        root,
        "open.md",
        "title: OpenPage\nvisibility: public",
        "FindThis [SecretLink](hidden.md) ![image](SecretImage.png)\n\n<!-- SecretComment -->",
    );
    for q in ["secret", "VisibleLock+SecretBody", "argon2id"] {
        let page = request(&app, &format!("/blog/?q={q}"), None, 200).await;
        assert!(page.contains("일치하는 글이 없습니다"));
        absent(
            &page,
            &[
                "class=\"post-link\"",
                "SecretTitle",
                "SecretDraft",
                "SecretProject",
            ],
        );
    }
    let locked = request(&app, "/blog/?q=visible", None, 200).await;
    assert!(locked.contains("VisibleLock") && locked.contains("보호 글"));
    absent(&locked, &["Secret", "class=\"excerpt\"", hash()]);
    let page = request(&app, "/blog/?q=findthis", None, 200).await;
    assert!(page.contains("OpenPage") && page.contains("FindThis"));
    absent(&page, &["Secret", "hidden.md"]);
    write(
        root,
        "open.md",
        "title: OpenPage\nvisibility: private",
        "FindThis",
    );
    assert!(
        request(&app, "/blog/?q=findthis", None, 200)
            .await
            .contains("일치하는 글이 없습니다")
    );
}

// B16
#[test]
fn post_identity() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("sample.md");
    let original = "\u{feff}---\r\ntitle: '제목' # 유지\r\nvisibility: public\r\n---\r\n\r\n본문";
    fs::write(&path, original).unwrap();
    let ids: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    posts::Catalog::load(root)
                        .unwrap()
                        .get("blog/sample/")
                        .unwrap()
                        .id
                        .unwrap()
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let id = ids[0];
    assert!(ids.iter().all(|other| *other == id));
    assert_eq!(id.get_version_num(), 4);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        original.replacen("\r\n", &format!("\r\nid: {id}\r\n"), 1)
    );
    for (file, value) in [("bad.md", "wrong"), ("empty.md", ""), ("null.md", "null")] {
        write(
            root,
            file,
            &format!("id: {value}\ntitle: Bad\nvisibility: public"),
            "bad",
        );
    }
    let catalog = posts::Catalog::load(root).unwrap();
    assert_eq!(catalog.entries().len(), 1);
    write(
        root,
        "copy.md",
        &format!("id: {id}\ntitle: Copy\nvisibility: private"),
        "private",
    );
    assert!(
        posts::Catalog::load(root)
            .err()
            .unwrap()
            .to_string()
            .contains("ID 중복")
    );
}

// B87. File URLs are visible only after the corresponding article was authorized.
fn image_url(html: &str) -> &str {
    absent(html, &["data:image/", "dGVzdA=="]);
    let src = html
        .split_once("<img src=\"")
        .unwrap()
        .1
        .split('"')
        .next()
        .unwrap();
    assert!(src.starts_with("/images/"));
    src
}

async fn image_page(app: &Router, url: &str, password: Option<&str>) -> (String, String) {
    let builder = Request::builder().uri(url);
    let req = match password {
        Some(pw) => builder
            .method("POST")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(format!("password={pw}"))),
        None => builder.body(Body::empty()),
    }
    .unwrap();
    let response = app.clone().oneshot(req).await.unwrap();
    assert_eq!(response.status(), 200);
    let cookie = response.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .to_owned();
    let body = String::from_utf8(
        to_bytes(response.into_body(), 1024 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    let scope = image_url(&body).split('/').nth(2).unwrap();
    assert!(cookie.starts_with("blog_443_images="));
    assert!(cookie.ends_with(&format!(
        "; Path=/images/{scope}/; Max-Age=1800; HttpOnly; SameSite=Strict; Secure"
    )));
    (body, cookie.split(';').next().unwrap().to_owned())
}

async fn image_bytes(app: &Router, url: &str, cookie: &str, code: u16) -> Vec<u8> {
    let req = Request::builder()
        .uri(url)
        .header(header::COOKIE, cookie)
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(req).await.unwrap();
    assert_eq!(response.status(), code, "{url}");
    let public = code == 200 && cookie.is_empty();
    assert_eq!(
        response.headers()[header::CACHE_CONTROL],
        if public {
            "private, no-cache, must-revalidate"
        } else {
            "private, no-store"
        }
    );
    assert_eq!(response.headers().contains_key(header::ETAG), public);
    if code == 200 && cookie.contains("_images=") {
        let refreshed = response.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(refreshed.starts_with(cookie) && refreshed.contains("Max-Age=1800;"));
    } else {
        assert!(!response.headers().contains_key(header::SET_COOKIE));
    }
    if code == 200 {
        let mime = response.headers()[header::CONTENT_TYPE].to_str().unwrap();
        assert!(mime.starts_with("image/"));
        assert_eq!(
            response.headers()[header::X_CONTENT_TYPE_OPTIONS],
            "nosniff"
        );
        assert_eq!(response.headers()["x-robots-tag"], "noindex, nofollow");
        if mime == "image/svg+xml" {
            assert!(
                response.headers()[header::CONTENT_SECURITY_POLICY]
                    .to_str()
                    .unwrap()
                    .contains("sandbox")
            );
        }
    }
    let data = to_bytes(response.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    if code != 200 {
        assert!(data.is_empty());
    }
    data.to_vec()
}

#[tokio::test]
async fn b87_file_images_follow_the_current_article() {
    let (dir, router) = fixture();
    let root = dir.path();
    let id = uuid::Uuid::new_v4();
    let pic = "![pic](./guide.assets/a%20b.png){width=70%}";
    let publish = |meta: &str, body: &str| {
        write(
            root,
            "guide.md",
            &format!("id: {id}\ntitle: Guide\n{meta}"),
            body,
        );
    };
    let assets = root.join("guide.assets");
    fs::create_dir(&assets).unwrap();
    let original = vec![5; 153_211];
    fs::write(assets.join("a b.png"), &original).unwrap();
    fs::write(assets.join("unlisted.png"), b"unreferenced").unwrap();
    publish("visibility: public", pic);
    let html = request(&router, "/blog/guide/", None, 200).await;
    assert!(html.contains("data-width=\"70%\"") && html.len() < 25_000);
    let url = image_url(&html);
    assert!(!url.contains(&id.to_string()));
    assert_eq!(image_bytes(&router, url, "", 200).await, original);
    let restarted = app(root, Path::new("themes/default"));
    assert_eq!(image_bytes(&restarted, url, "", 200).await, original);
    let base = url.rsplit_once('/').unwrap().0;
    for name in [
        "unlisted.png",
        "guide.md",
        "%2e%2e%2fguide.md",
        "%2e%2e/guide.assets/unlisted.png",
    ] {
        image_bytes(&router, &format!("{base}/{name}"), "", 404).await;
    }
    // No intermediate page request to refresh the catalog.
    publish("visibility: private", pic);
    image_bytes(&router, url, "", 404).await;
    let (private, ticket) = image_page(&router, "/blog/guide/", None).await;
    let hidden = image_url(&private);
    assert_ne!(url, hidden);
    image_bytes(&router, hidden, "", 404).await;
    assert_eq!(image_bytes(&router, hidden, &ticket, 200).await, original);
    publish("visibility: draft", pic);
    image_bytes(&router, hidden, &ticket, 404).await;
    request(&router, "/blog/guide/", None, 404).await;
    let lock = format!("visibility: public\npassword_hash: {}", hash());
    publish(&lock, pic);
    let (opened, cookie) = image_page(&router, "/blog/guide/", Some("P@ssw0rd")).await;
    let locked = image_url(&opened);
    image_bytes(&router, locked, "", 404).await;
    image_bytes(&router, locked, &ticket, 404).await;
    assert_eq!(image_bytes(&router, locked, &cookie, 200).await, original);
    let get = Request::builder()
        .uri("/blog/guide/")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let page = router.clone().oneshot(get).await.unwrap();
    let bytes = to_bytes(page.into_body(), 1024 * 1024).await.unwrap();
    absent(std::str::from_utf8(&bytes).unwrap(), &[locked, "a%20b.png"]);
    publish(&lock, &format!("{pic}\n\nedited"));
    image_bytes(&router, locked, &cookie, 404).await;
    publish("visibility: public", pic);
    request(&router, "/blog/guide/", None, 200).await;
    fs::rename(&assets, root.join("other.assets")).unwrap();
    fs::rename(root.join("guide.md"), root.join("other.md")).unwrap();
    write(
        root,
        "other.md",
        &format!("id: {id}\ntitle: New\nvisibility: public"),
        &pic.replace("guide.assets", "other.assets"),
    );
    assert_eq!(image_bytes(&router, url, "", 200).await, original);
    assert_eq!(
        image_url(&request(&router, "/blog/other/", None, 200).await),
        url
    );
    write(
        root,
        "other.md",
        &format!("id: {id}\ntitle: New\nvisibility: public"),
        "no images",
    );
    image_bytes(&router, url, "", 404).await;
}

// B19, B21
#[tokio::test]
async fn images_and_toc() {
    let (dir, app) = fixture();
    let root = dir.path();
    for (file, image, url) in [
        ("bundle/index.md", "images/a b.png", "/blog/bundle/"),
        ("single.md", "single.assets/a b.png", "/blog/single/"),
    ] {
        let path = root.join(file).parent().unwrap().join(image);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"test").unwrap();
        let md = format!(
            "## 한글 **제목**\n\n![photo](./{})\n\n### 한글 제목\n\n```\n# code\n```\n\n![denied](../single.assets/a%20b.png)",
            image.replace(' ', "%20")
        );
        write(root, file, "title: Guide\nvisibility: public", &md);
        let html = request(&app, url, None, 200).await;
        assert_eq!(html.matches("<img src=\"/images/").count(), 1);
        assert!(image_url(&html).ends_with("/a%20b.png"));
        assert_eq!(image_bytes(&app, image_url(&html), "", 200).await, b"test");
        assert!(html.contains("id=\"section-1\"") && html.contains("id=\"section-2\""));
        assert_eq!(html.matches(">한글 제목</a>").count(), 2);
        absent(&html, &["section-3", "denied"]);
    }
    write(
        root,
        "bundle/index.md",
        &format!(
            "title: Locked\nvisibility: public\npassword_hash: {}",
            hash()
        ),
        "## PrivateHeading\n\n![photo](images/a%20b.png \"PrivateCaption\"){max-width=420px align=left}",
    );
    let url = "/blog/bundle/";
    for html in [
        request(&app, url, None, 200).await,
        request(&app, url, Some("wrong"), 403).await,
        request(&app, "/rss.xml", None, 200).await,
    ] {
        absent(
            &html,
            &[
                "PrivateHeading",
                "PrivateCaption",
                "dGVzdA==",
                "data-max-width",
                "data-align",
            ],
        );
    }
    let (unlocked, cookie) = image_page(&app, url, Some("P@ssw0rd")).await;
    assert!(unlocked.contains("PrivateHeading"));
    let image = image_url(&unlocked);
    image_bytes(&app, image, "", 404).await;
    assert_eq!(image_bytes(&app, image, &cookie, 200).await, b"test");
    assert!(unlocked.contains("data-max-width=\"420px\""));
    assert!(unlocked.contains("data-align=\"left\"") && unlocked.contains("PrivateCaption"));
    request(&app, "/blog/bundle/images/a%20b.png", None, 404).await;
}

// B39, B59. 같은 이미지의 각 사용처에만 크기를 적용하고 허용한 값만 내보낸다.
#[tokio::test]
async fn image_widths() {
    let (dir, app) = fixture();
    write(
        dir.path(),
        "sizes/index.md",
        "title: Sizes\nvisibility: public",
        r#"
![A & B](test.png "A & B"){width=75% max-width=480px align=right}

![middle](test.png "중앙 <caption>"){align=center}

앞 ![inline](test.png "inline title"){align=left} 뒤

[![linked](test.png){max-width=50%}](https://example.org/)

![plain](test.png)

![remote](https://example.org/test.png?q=1&n=2){width=320}

![ignored](test.png){width=0 max-width=101% align=side}

![ignored](test.png){width="50%; color:red" max-width=-1px style=bad onclick=bad align="left; color:red"}

![denied](../test.png){width=66%}

`![sample](test.png){width=25%}`
"#,
    );
    fs::write(dir.path().join("sizes/test.png"), b"test").unwrap();
    let page = request(&app, "/blog/sizes/", None, 200).await;
    assert!(
        page.contains(
            r#"alt="A &amp; B" title="A &amp; B" data-width="75%" data-max-width="480px" data-align="right""#
        )
    );
    assert!(page.contains(
        r#"data-align="center" /><span class="image-caption">중앙 &lt;caption&gt;</span>"#
    ));
    assert!(page.contains(r#"data-align="left" /> 뒤"#));
    assert_eq!(page.matches("class=\"image-caption\"").count(), 2);
    assert!(page.contains(r#"alt="linked" data-max-width="50%" /></a>"#));
    assert!(page.contains(r#"alt="plain" />"#));
    assert!(page.contains(
        r#"src="https://example.org/test.png?q=1&amp;n=2" alt="remote" data-width="320px""#
    ));
    assert_eq!(page.matches(r#"alt="ignored" />"#).count(), 2);
    assert!(page.contains("![sample](test.png){width=25%}"));
    absent(
        &page,
        &[
            "denied",
            "onclick=",
            "style=bad",
            "color:red",
            "width=75%",
            "width=66%",
        ],
    );
    let search = request(&app, "/blog/?q=480px", None, 200).await;
    absent(&search, &["class=\"post-link\""]);
}

// B20
#[tokio::test]
async fn series_order_and_visibility() {
    let (dir, app) = fixture();
    for (file, title, order, fields) in [
        ("a/one.md", "Second", 2, "visibility: public".to_owned()),
        ("b/two.md", "First", 1, "visibility: public".to_owned()),
        ("hidden.md", "Hidden", 3, "visibility: private".to_owned()),
        (
            "locked.md",
            "Locked",
            4,
            format!("visibility: public\npassword_hash: {}", hash()),
        ),
    ] {
        write(
            dir.path(),
            file,
            &format!("title: {title}\nseries: Guide\nseries_order: {order}\n{fields}"),
            "body",
        );
    }
    let list = request(&app, "/blog/?series=Guide", None, 200).await;
    assert!(list.find("First").unwrap() < list.find("Second").unwrap());
    let page = request(&app, "/blog/a/one/", None, 200).await;
    assert!(page.contains("First") && page.contains("Second"));
    for html in [list, page] {
        absent(&html, &["Hidden", "Locked"]);
    }
    request(&app, "/blog/?series=Unknown", None, 404).await;
    request(&app, "/blog/?series=Guide&category=a", None, 404).await;
}

// B15
#[tokio::test]
async fn blog_post_urls() {
    let (dir, app) = fixture();
    let meta = "title: Guide\nvisibility: public";
    write(
        dir.path(),
        "dev/rust/index.md",
        meta,
        "[old](/dev/rust/#old) [new](/blog/dev/rust/#new)",
    );
    write(
        dir.path(),
        "draft.md",
        "title: Draft\nvisibility: draft",
        "hidden",
    );
    let page = request(&app, "/blog/dev/rust/", None, 200).await;
    for target in ["/blog/dev/rust/#old", "/blog/dev/rust/#new"] {
        assert!(page.contains(target));
    }
    let catalog = posts::Catalog::load(dir.path()).unwrap();
    let entry = &catalog.get("blog/dev/rust/").unwrap().entry;
    assert_eq!(entry.url, "/blog/dev/rust/");
    assert_eq!(entry.category.len(), 1);
    assert_eq!(entry.category[0].value, "dev");
    let feed = request(&app, "/rss.xml", None, 200).await;
    let xml = quick_xml::escape::unescape(&feed).unwrap();
    assert!(xml.contains("<link>https://example.org/blog/dev/rust/</link>"));
    assert!(xml.contains("<guid>https://example.org/blog/dev/rust/</guid>"));
    let old = Request::get("/dev/rust/").body(Body::empty()).unwrap();
    let redirect = app.clone().oneshot(old).await.unwrap();
    assert_eq!(redirect.status(), 308);
    assert_eq!(redirect.headers()[header::LOCATION], "/blog/dev/rust/");
    request(&app, "/dev/rust/", Some("unused"), 404).await;
    for url in ["/draft/", "/blog/draft/", "/blog/blog/dev/rust/"] {
        request(&app, url, None, 404).await;
    }
}

// B01
#[tokio::test]
async fn markdown_and_links() {
    let (dir, app) = fixture();
    let root = dir.path();
    write(
        root,
        "한 글/index.md",
        "title: '<Title>'\nvisibility: public\ndate: 2026-06-07",
        "**Hello** [next](../next.md) [PRIVATE_LABEL](../hush.md)\n\n<script>alert(1)</script>",
    );
    write(
        root,
        "next.md",
        "title: Next\nvisibility: public\ndate: 2025-12-12",
        "second",
    );
    write(
        root,
        "hush.md",
        "title: Hush\nvisibility: private",
        "private",
    );
    let list = request(&app, "/", None, 200).await;
    assert!(list.find("&lt;Title&gt;").unwrap() < list.find("Next").unwrap());
    assert!(list.contains("%ED%95%9C%20%EA%B8%80"));
    let html = request(&app, "/blog/%ED%95%9C%20%EA%B8%80/", None, 200).await;
    assert!(html.contains("<strong>Hello</strong>"));
    assert!(html.contains("href=\"/blog/next/\""));
    absent(
        &html,
        &[
            "PRIVATE_LABEL",
            "hush",
            "<script>",
            "<Title>",
            "visibility:",
        ],
    );
}

// B56. Only a server that predates both adjacent fields needs a display fallback.
#[test]
fn theme_series_compatibility() {
    use minijinja::context;
    let root = tempfile::tempdir().unwrap();
    for (index, name) in [(1, "First"), (2, "Middle"), (3, "Last")] {
        write(
            root.path(),
            &format!("{name}.md"),
            &format!("title: {name}\nvisibility: public\nseries: Guide\nseries_order: {index}"),
            "Text",
        );
    }
    let catalog = posts::Catalog::load(root.path()).unwrap();
    let post = &catalog.get("blog/Middle/").unwrap().entry;
    let series_posts = catalog.series(post).posts;
    let folder = copy_theme();
    fs::write(
        folder.path().join("base.html"),
        "{% block main %}{% endblock %}",
    )
    .unwrap();
    let theme = theme::Theme::load(folder.path()).unwrap();
    let common =
        context! {post, series_posts, body => "Text", toc => false, comments_enabled => false};
    let legacy = theme.render("post.html", common.clone()).unwrap();
    assert!(legacy.contains("rel=\"prev\"") && legacy.contains("rel=\"next\""));
    let current = theme
        .render(
            "post.html",
            context! {series_previous => (), series_next => (), ..common},
        )
        .unwrap();
    absent(&current, &["series-nav", "rel=\"prev\"", "rel=\"next\""]);
}

// B56. A replacement theme gets navigation from the server and no protected content before unlock.
#[tokio::test]
async fn theme_public_data() {
    let dir = tempfile::tempdir().unwrap();
    let theme = copy_theme();
    for (file, title, fields) in [
        ("a", "First", "visibility: public"),
        ("b", "Middle", "visibility: public"),
        ("c", "Last", "visibility: public"),
        ("d", "Unlisted", "visibility: private"),
        ("e", "Draft", "visibility: draft"),
        ("f", "Locked", "visibility: public\nprotected: true"),
        (
            "projects/p",
            "Locked project",
            "visibility: public\nprotected: true",
        ),
    ] {
        write(
            dir.path(),
            &format!("{file}.md"),
            &format!("title: {title}\nseries: Test\n{fields}"),
            &format!("## Body{file}"),
        );
    }
    for (file, template) in [
        (
            "post.html",
            "{{ series_previous.title if series_previous else '-' }}/{{ post.title }}/{{ series_next.title if series_next else '-' }}|{% for p in series_posts %}{{ p.title }}{% endfor %}|{{ body }}",
        ),
        (
            "unlock.html",
            "{{ post.title }}{% if body is defined or toc is defined or series_posts is defined or series_next is defined or series_previous is defined or messages is defined or post.password_hash is defined or post.markdown is defined or post.series %}LEAK{% endif %}",
        ),
        (
            "index.html",
            "{% for p in posts %}{{ p.title }}{% if p.markdown is defined or p.body is defined or p.password_hash is defined %}LEAK{% endif %}{% endfor %}",
        ),
        (
            "projects.html",
            "{% for p in projects %}{{ p.entry.title }}{% if p.body or p.entry.markdown is defined or p.entry.password_hash is defined %}LEAK{% endif %}{% endfor %}",
        ),
    ] {
        fs::write(theme.path().join(file), template).unwrap();
    }
    let app = app_with_shared_hash(dir.path(), theme.path(), Some(hash().into()));
    for (url, expected) in [
        ("/blog/", "FirstMiddleLastLocked"),
        ("/blog/?q=Bodyf", ""),
        ("/projects/", "Locked project"),
        ("/blog/f/", "Locked"),
        ("/projects/p/", "Locked project"),
    ] {
        assert_eq!(request(&app, url, None, 200).await, expected);
    }
    for (file, prefix) in [
        ("a", "-/First/Middle|FirstMiddleLast|"),
        ("b", "First/Middle/Last|FirstMiddleLast|"),
        ("c", "Middle/Last/-|FirstMiddleLast|"),
        ("d", "-/Unlisted/-||"),
    ] {
        let page = request(&app, &format!("/blog/{file}/"), None, 200).await;
        assert!(page.starts_with(prefix), "{page}");
    }
    request(&app, "/blog/e/", None, 404).await;
    let locked = "/blog/f/";
    assert_eq!(request(&app, locked, Some("wrong"), 403).await, "Locked");
    let page = request(&app, locked, Some("P@ssw0rd"), 200).await;
    assert!(page.starts_with("-/Locked/-||") && page.contains("Bodyf"));
    assert_eq!(request(&app, locked, None, 200).await, "Locked");
    for url in ["/rss.xml", "/sitemap.xml"] {
        let text = request(&app, url, None, 200).await;
        absent(
            &text,
            &["Unlisted", "Draft", "Bodyf", "Bodyprojects", "$argon2"],
        );
    }
}

// B02
#[tokio::test]
async fn separate_theme() {
    let dir = tempfile::tempdir().unwrap();
    let theme = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "entry.md",
        "title: One\nvisibility: public",
        "text",
    );
    write(
        dir.path(),
        "locked.md",
        &format!("title: Two\nvisibility: public\npassword_hash: {}", hash()),
        "HIDDEN",
    );
    for (name, text) in [
        ("home.html", "test home"),
        (
            "index.html",
            "test list {% for p in posts %}{{ p.title }}{% endfor %}",
        ),
        ("post.html", "article {{ body|safe }}"),
        (
            "unlock.html",
            "lock {{ post.title }} {% if body is defined or post.password_hash is defined or post.markdown is defined %}LEAK{% endif %}",
        ),
        ("style.css", "body { color: purple }"),
        ("private.txt", "never publish"),
    ] {
        fs::write(theme.path().join(name), text).unwrap();
    }
    let app = app(dir.path(), theme.path());
    assert_eq!(request(&app, "/", None, 200).await, "test home");
    assert_eq!(request(&app, "/blog/", None, 200).await, "test list OneTwo");
    assert_eq!(
        request(&app, "/blog/entry/", None, 200).await.trim(),
        "article <p>text</p>"
    );
    assert_eq!(
        request(&app, "/blog/locked/", None, 200).await.trim(),
        "lock Two"
    );
    assert!(
        request(&app, "/style.css", None, 200)
            .await
            .contains("purple")
    );
    request(&app, "/private.txt", None, 404).await;
}

// B03, B22
#[tokio::test]
async fn private_by_direct_link_only() {
    let (dir, app) = fixture();
    let root = dir.path();
    for (name, meta) in [
        ("unpublished", "visibility: draft"),
        ("missing", ""),
        ("old", "visibility: local"),
        ("draft", "visibility: public\ndraft: true"),
        ("unlisted", "visibility: public\nlist: false"),
        ("legacy", "visibility: public\ndraft: false\nlist: true"),
        ("tags", "visibility: public\ntags: invalid"),
        ("summary", "visibility: public\nsummary: test"),
        ("menu", "visibility: public\nmenu: true"),
        ("weight", "visibility: public\nweight: 1"),
        ("typo", "visibility: public\npassword_has: wrong"),
        ("bad", "visibility: public\npassword_hash: wrong"),
        ("empty", "visibility: public\npassword_hash:"),
        ("null", "visibility: public\npassword_hash: null"),
        ("dup", "visibility: private\nvisibility: public"),
        ("typo2", "visibility: pubic"),
    ] {
        write(
            root,
            &format!("{name}.md"),
            &format!("title: HiddenTitle\n{meta}"),
            "HiddenBody",
        );
        request(&app, &format!("/blog/{name}/"), None, 404).await;
    }
    write(
        root,
        "vault/index.md",
        &format!(
            "title: HiddenTitle\nvisibility: private\npassword_hash: {}",
            hash()
        ),
        "HiddenBody",
    );
    write(
        root,
        "hidden.md",
        "title: HiddenTitle\nvisibility: private",
        "HiddenBody",
    );
    let direct = request(&app, "/blog/hidden/", None, 200).await;
    assert!(direct.contains("HiddenBody") && direct.contains("<article>"));
    absent(
        &request(&app, "/blog/vault/", None, 200).await,
        &["HiddenBody"],
    );
    absent(
        &request(&app, "/blog/vault/", Some("wrong"), 403).await,
        &["HiddenBody"],
    );
    assert!(
        request(&app, "/blog/vault/", Some("P@ssw0rd"), 200)
            .await
            .contains("HiddenBody")
    );
    for url in [
        "/vault/",
        "/blog/vault/index.md",
        "/blog/vault/pic.png",
        "/content/vault/index.md",
        "/hidden/",
    ] {
        for password in [None, Some("P@ssw0rd")] {
            let page = request(&app, url, password, 404).await;
            assert!(page.is_empty());
        }
    }
    for url in ["/", "/blog/", "/rss.xml"] {
        absent(
            &request(&app, url, None, 200).await,
            &["HiddenTitle", "HiddenBody", "vault", hash()],
        );
    }
}

// B40. 변경이 없을 때만 메뉴와 검색용 텍스트를 포함한 목록을 재사용한다.
#[test]
fn catalog_cache() {
    use std::sync::Arc;
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let cache = reload::CatalogCache::default();
    let meta = format!(
        "id: {}\ntitle: Cache\nvisibility: public",
        uuid::Uuid::new_v4()
    );
    write(dir, "post.md", &meta, "before");
    let initial = cache.current(dir).unwrap();
    assert!(Arc::ptr_eq(&initial, &cache.current(dir).unwrap()));
    let excerpts = |catalog: &crate::posts::Catalog, term: &str| {
        let mut filter = crate::navigation::Filter::default();
        filter.q = term.into();
        catalog.page(&filter, 10).unwrap().excerpts.len()
    };
    assert_eq!(excerpts(&initial, "before"), 1);
    write(dir, "post.md", &meta, "changed body");
    let updated = cache.current(dir).unwrap();
    assert!(!Arc::ptr_eq(&initial, &updated));
    assert_eq!(excerpts(&updated, "before"), 0);
    assert_eq!(excerpts(&updated, "changed"), 1);
    write(dir, "duplicate.md", &meta, "conflict");
    assert!(cache.current(dir).is_err());
    fs::remove_file(dir.join("duplicate.md")).unwrap();
    fs::rename(dir.join("post.md"), dir.join("moved.md")).unwrap();
    let moved = cache.current(dir).unwrap();
    assert!(moved.get("blog/post/").is_none());
    assert!(moved.get("blog/moved/").is_some());
    fs::remove_file(dir.join("moved.md")).unwrap();
    assert!(cache.current(dir).unwrap().entries().is_empty());
    assert!(cache.current(&dir.join("missing")).is_err());
}

// B41. 운영 예시 검사에서 ID, 디렉터리, DB를 생성하지 않는다.
#[test]
fn deployment_check() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let mut config = Config::load("deploy/config.production.example.toml").unwrap();
    config.content_dir = dir.to_owned();
    config.database = Some(dir.join("data/test.sqlite3"));
    config.features.comments = false;
    config.features.guestbook = false;
    write(dir, "post.md", "title: Check\nvisibility: public", "body");
    let original = fs::read(dir.join("post.md")).unwrap();
    assert_eq!(config.check(true).unwrap(), 1);
    assert_eq!(fs::read(dir.join("post.md")).unwrap(), original);
    assert!(!dir.join("data").exists());
    config.hot_reload = true;
    assert!(config.check(true).is_err());
    assert_eq!(config.check(false).unwrap(), 1);
    config.hot_reload = false;
    config.base_url = "http://127.0.0.1".into();
    assert!(config.check(true).is_err());
    config.management_port = Some(8080);
    assert!(config.check(false).is_err());
    config.management_port = None;
    write(dir, "bad.md", "title: Check\nvisibility: unknown", "body");
    assert!(
        config
            .check(false)
            .unwrap_err()
            .to_string()
            .contains("bad.md")
    );
    assert!(!dir.join("data").exists());
}

// B03, B40
#[tokio::test]
async fn publication_changes_on_next_request() {
    let (dir, app) = fixture();
    let root = dir.path();
    write(root, "a.md", "title: One\nvisibility: public", "CONTENT");
    assert!(
        request(&app, "/blog/a/", None, 200)
            .await
            .contains("CONTENT")
    );
    write(
        root,
        "a.md",
        &format!("title: One\nvisibility: public\npassword_hash: {}", hash()),
        "CONTENT",
    );
    absent(&request(&app, "/blog/a/", None, 200).await, &["CONTENT"]);
    write(root, "a.md", "title: One\nvisibility: private", "CONTENT");
    assert!(
        request(&app, "/blog/a/", None, 200)
            .await
            .contains("CONTENT")
    );
    for url in ["/", "/blog/", "/rss.xml"] {
        absent(&request(&app, url, None, 200).await, &["One", "CONTENT"]);
    }
}

// B04
#[tokio::test]
async fn password_only_opens_one_response() {
    let (dir, app) = fixture();
    write(
        dir.path(),
        "safe/index.md",
        &format!(
            "title: LockedTitle\nvisibility: public\npassword_hash: {}",
            hash()
        ),
        "**SECRET_BODY**\n\n![photo](pic.png)\n\nSECRET_END",
    );
    fs::write(dir.path().join("safe/pic.png"), b"test").unwrap();
    let secrets = ["SECRET_BODY", "SECRET_END", hash(), "dGVzdA==", "pic.png"];
    for url in [
        "/",
        "/blog/",
        "/blog/safe/",
        "/blog/safe/?password=P@ssw0rd",
        "/rss.xml",
    ] {
        let page = request(&app, url, None, 200).await;
        assert!(page.contains("LockedTitle"));
        absent(&page, &secrets);
    }
    for url in [
        "/blog/safe/index.md",
        "/blog/safe/pic.png",
        "/blog/safe/",
        "/content/safe/index.md",
        "/static/safe/pic.png",
    ] {
        let status = if url == "/blog/safe/" { 403 } else { 404 };
        absent(&request(&app, url, Some("wrong"), status).await, &secrets);
    }
    request(&app, "/blog/safe/pic.png", None, 404).await;
    let (page, cookie) = image_page(&app, "/blog/safe/", Some("P@ssw0rd")).await;
    assert!(page.contains("<strong>SECRET_BODY</strong>"));
    assert_eq!(
        image_bytes(&app, image_url(&page), &cookie, 200).await,
        b"test"
    );
    assert!(page.contains("SECRET_END"));
    absent(&page, &[hash(), "P@ssw0rd"]);
    absent(&request(&app, "/blog/safe/", None, 200).await, &secrets);
    absent(&request(&app, "/rss.xml", None, 200).await, &secrets);
}

// B42. 서로 다른 비밀번호를 사용해 공통·개별 검증이 섞이지 않는지 확인한다.
#[tokio::test]
async fn shared_post_password() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let theme = Path::new("themes/default");
    let shared = auth::hash_password("shared-test").unwrap();
    write(
        dir,
        "a/index.md",
        "title: SharedTitle\nvisibility: public\nprotected: true\ntags: [HiddenTag]",
        "OnlySharedBody\n\n![pic](image.png)",
    );
    fs::write(dir.join("a/image.png"), b"test").unwrap();
    write(
        dir,
        "b.md",
        "title: PrivateShared\nvisibility: private\nprotected: true",
        "PrivateContent",
    );
    write(
        dir,
        "projects/demo.md",
        "title: SharedProject\nvisibility: public\nprotected: true",
        "ProjectContent",
    );
    write(
        dir,
        "custom.md",
        &format!(
            "title: Individual\nvisibility: public\nprotected: true\npassword_hash: {}",
            hash()
        ),
        "OnlyIndividualBody",
    );
    write(
        dir,
        "plain.md",
        "title: Plain\nvisibility: public\nprotected: false",
        "PlainBody",
    );
    let app = app_with_shared_hash(dir, theme, Some(shared.clone()));
    let secrets = [
        "OnlySharedBody",
        "PrivateShared",
        "PrivateContent",
        "ProjectContent",
        "OnlyIndividualBody",
        "HiddenTag",
        "dGVzdA==",
        &shared,
        hash(),
    ];
    for url in [
        "/",
        "/blog/",
        "/blog/?q=OnlyShared",
        "/rss.xml",
        "/sitemap.xml",
        "/projects/",
        "/blog/a/",
    ] {
        absent(&request(&app, url, None, 200).await, &secrets);
    }
    assert!(
        request(&app, "/blog/plain/", None, 200)
            .await
            .contains("PlainBody")
    );
    for (url, content) in [
        ("/blog/a/", "OnlySharedBody"),
        ("/blog/b/", "PrivateContent"),
        ("/projects/demo/", "ProjectContent"),
    ] {
        let opened = if url == "/blog/a/" {
            let (html, cookie) = image_page(&app, url, Some("shared-test")).await;
            assert_eq!(
                image_bytes(&app, image_url(&html), &cookie, 200).await,
                b"test"
            );
            html
        } else {
            request(&app, url, Some("shared-test"), 200).await
        };
        assert!(opened.contains(content));
        absent(&opened, &[&shared, hash(), "shared-test"]);
        absent(&request(&app, url, None, 200).await, &[content, "dGVzdA=="]);
    }
    absent(
        &request(&app, "/blog/a/", Some("P@ssw0rd"), 403).await,
        &secrets,
    );
    absent(
        &request(&app, "/blog/custom/", Some("shared-test"), 403).await,
        &secrets,
    );
    assert!(
        request(&app, "/blog/custom/", Some("P@ssw0rd"), 200)
            .await
            .contains("OnlyIndividualBody")
    );
    let rotated = app_with_shared_hash(dir, theme, Some(hash().to_owned()));
    absent(
        &request(&rotated, "/blog/a/", Some("shared-test"), 403).await,
        &secrets,
    );
    assert!(
        image_page(&rotated, "/blog/a/", Some("P@ssw0rd"))
            .await
            .0
            .contains("OnlySharedBody")
    );
}

// B42. 공통 해시 누락, 잘못된 설정, YAML 오류가 보호 해제로 이어지지 않는다.
#[tokio::test]
async fn shared_password_config() {
    let (root, router) = fixture();
    let dir = root.path();
    write(
        dir,
        "shared.md",
        "title: Locked\nvisibility: public\nprotected: true",
        "MissingHashBody",
    );
    for (pw, status) in [(None, 200), (Some("P@ssw0rd"), 403)] {
        absent(
            &request(&router, "/blog/shared/", pw, status).await,
            &["MissingHashBody"],
        );
    }
    let file = dir.join("test.toml");
    let base = "site_title='Test'\nlisten='127.0.0.1:8101'\nbase_url='http://127.0.0.1:8101'\ntheme='default'\ncontent_dir='content'\n";
    let load = |value: &str| {
        fs::write(&file, format!("{base}{value}")).unwrap();
        Config::load(file.to_str().unwrap()).map(|mut config| {
            config.content_dir = dir.into();
            config
        })
    };
    assert!(
        load("")
            .unwrap()
            .check(false)
            .unwrap_err()
            .to_string()
            .contains("post_password_hash")
    );
    for value in ["", "invalid", "$argon2id$v=19$m=19456,t=2,p=1"] {
        assert!(load(&format!("post_password_hash = '{value}'")).is_err());
    }
    assert_eq!(
        load(&format!("post_password_hash = '{}'", hash()))
            .unwrap()
            .check(false)
            .unwrap(),
        1
    );
    let configured =
        app_with_shared_hash(dir, Path::new("themes/default"), Some(hash().to_owned()));
    for flags in [
        "protected: null",
        "protected: typo",
        "protected: true\npassword_hash: invalid",
    ] {
        write(
            dir,
            "bad.md",
            &format!("title: Bad\nvisibility: public\n{flags}"),
            "BadContent",
        );
        request(&configured, "/blog/bad/", Some("P@ssw0rd"), 404).await;
    }
}

// B05
#[tokio::test]
async fn rss_and_only_requested_routes() {
    let (dir, app) = fixture();
    write(
        dir.path(),
        "hello.md",
        "title: 'A < B & C'\ndate: 2026-01-01\nvisibility: public",
        "POST",
    );
    write(
        dir.path(),
        "safe.md",
        &format!(
            "title: Locked\nvisibility: public\npassword_hash: {}",
            hash()
        ),
        "PROTECTED",
    );
    write(
        dir.path(),
        "private.md",
        "title: HIDDEN\nvisibility: private",
        "SECRET",
    );
    let xml = request(&app, "/rss.xml", None, 200).await;
    let mut reader = quick_xml::Reader::from_str(&xml);
    while !matches!(reader.read_event().unwrap(), quick_xml::events::Event::Eof) {}
    assert_eq!(xml.matches("<item>").count(), 2);
    assert!(xml.contains("A &lt; B &amp; C"));
    assert!(xml.contains("<title>Locked</title>"));
    assert!(xml.contains("Thu, 01 Jan 2026 00:00:00 +0000"));
    absent(
        &xml,
        &["POST", "PROTECTED", "HIDDEN", "SECRET", "private", hash()],
    );
    for path in [
        "/admin",
        "/admin/",
        "/admin/api/points",
        "/admin/assets/admin.js",
        "/page/1",
        "/tags/demo",
        "/archive",
        "/tags",
        "/posts",
        "/graph.json",
        "/feed.json",
        "/search",
        "/comments/hello",
        "/_livereload",
        "/_livereload.js",
        "/config.toml",
        "/content/hello.md",
        "/static/theme.js",
    ] {
        request(&app, path, None, 404).await;
    }
    for path in [
        "/admin/block",
        "/admin/unblock",
        "/admin/comments/approve",
        "/admin/comments/delete",
        "/comments/hello",
    ] {
        request(&app, path, Some(""), 404).await;
    }
}

mod community {
    mod notifications;
    mod telegram;
    use super::*;
    use axum::extract::ConnectInfo;
    use std::net::SocketAddr;

    fn site(root: &Path) -> (Router, Router) {
        site_with_accounts(
            root,
            login::Accounts::new("http://127.0.0.1:8080", "/blog/"),
        )
    }

    fn site_with_accounts(
        root: &Path,
        accounts: std::sync::Arc<login::Accounts>,
    ) -> (Router, Router) {
        let mut config = Config::load("config.example.toml").unwrap();
        config.content_dir = root.into();
        config.database = Some(root.join("test.sqlite3"));
        config.geoip_db = None;
        config.management_port = Some(8090);
        config.features = storage::Features {
            comments: true,
            guestbook: true,
            visits: true,
        };
        web::routers_with_accounts(
            config,
            theme::Theme::load(Path::new("themes/default")).unwrap(),
            accounts,
        )
        .unwrap()
    }

    async fn call(app: &Router, url: &str, form: Option<&str>, status: u16) -> String {
        as_user(app, url, form, status, "").await
    }

    async fn as_user(
        app: &Router,
        url: &str,
        form: Option<&str>,
        status: u16,
        cookie: &str,
    ) -> String {
        let res = response_as(app, url, form, status, cookie).await;
        String::from_utf8(
            to_bytes(res.into_body(), 1024 * 1024)
                .await
                .unwrap()
                .to_vec(),
        )
        .unwrap()
    }

    async fn response_as(
        app: &Router,
        url: &str,
        form: Option<&str>,
        status: u16,
        cookie: &str,
    ) -> axum::response::Response {
        let builder = Request::builder()
            .uri(url)
            .header("cookie", cookie)
            .header("host", "127.0.0.1:8090")
            .extension(ConnectInfo(
                "127.0.0.1:22222".parse::<SocketAddr>().unwrap(),
            ));
        let req = match form {
            Some(data) => builder
                .method("POST")
                .header("origin", "http://127.0.0.1:8090")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(data.to_string())),
            None => builder.body(Body::empty()),
        }
        .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status().as_u16(), status, "{url}");
        res
    }

    // B82. A link covers the exact set of current public, password-matched documents.
    #[tokio::test]
    async fn shared_read_is_scoped_and_revocable() {
        let root = tempfile::tempdir().unwrap();
        let make = |name: &str, visibility: &str, lock: &str| {
            write(
                root.path(),
                &format!("{name}.md"),
                &format!("title: Title-{name}\nvisibility: {visibility}\n{lock}"),
                &format!("Body-{name}"),
            );
        };
        let independent = format!(
            "password_hash: {}",
            auth::hash_password("P@ssw0rd").unwrap()
        );
        let other = format!(
            "password_hash: {}",
            auth::hash_password("different").unwrap()
        );
        make("common", "public", "protected: true");
        // B87. Revocation also cancels permission to fetch detached image files.
        write(
            root.path(),
            "projects/portfolio.md",
            "title: Title-projects/portfolio\nvisibility: public\nprotected: true",
            "Body-projects/portfolio\n\n![demo](portfolio.assets/example.png)",
        );
        fs::create_dir_all(root.path().join("projects/portfolio.assets")).unwrap();
        fs::write(
            root.path().join("projects/portfolio.assets/example.png"),
            b"grant",
        )
        .unwrap();
        make("individual", "public", &independent);
        make("other", "public", &other);
        make("hidden", "private", "protected: true");
        make("unwritten", "draft", "protected: true");
        let make_site = || {
            let mut config = Config::load("config.example.toml").unwrap();
            config.content_dir = root.path().to_owned();
            config.base_url = "https://example.org".into();
            config.database = Some(root.path().join("shares.sqlite3"));
            config.features = storage::Features::default();
            config.management_port = Some(8090);
            config.post_password_hash = Some(hash().into());
            web::routers(
                config,
                theme::Theme::load(Path::new("themes/default")).unwrap(),
            )
            .unwrap()
        };
        let (app, management) = make_site();
        let form = "label=Company&days=30&password=P%40ssw0rd";
        let target = "/blog/common/";
        call(&app, "/shares/", None, 404).await;
        call(
            &management,
            "/shares/",
            Some("label=A&days=0&password=x"),
            400,
        )
        .await;
        call(
            &management,
            "/shares/",
            Some("label=A&days=30&password=bad"),
            400,
        )
        .await;
        let created = call(&management, "/shares/", Some(form), 200).await;
        let created = created.replace("&#x2f;", "/").replace("&#x2F;", "/");
        assert!(
            created.contains("Title-common")
                && created.contains("Title-individual")
                && created.contains("portfolio")
        );
        absent(
            &created,
            &[
                "P@ssw0rd",
                "$argon2",
                "Title-hidden",
                "Title-unwritten",
                "Title-other",
            ],
        );
        let token = created
            .split_once("/_share/#")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap();
        assert_eq!(token.len(), 64);
        let saved_list = call(&management, "/shares/", None, 200).await;
        assert!(saved_list.contains("Company"));
        absent(&saved_list, &[token]);
        let db = fs::read(root.path().join("shares.sqlite3")).unwrap();
        absent(
            &String::from_utf8_lossy(&db),
            &[token, "P@ssw0rd", "$argon2"],
        );
        let data = format!("token={token}");
        call(&app, "/_share/", Some("token=bad"), 403).await;
        let redeem = response_as(&app, "/_share/", Some(&data), 303, "").await;
        assert_eq!(redeem.headers()[header::LOCATION], "/blog/");
        assert_eq!(redeem.headers()["x-robots-tag"], "noindex, nofollow");
        let header = redeem.headers()[header::SET_COOKIE].to_str().unwrap();
        for key in [
            "blog_443_share=",
            "HttpOnly",
            "Secure",
            "SameSite=Lax",
            "Max-Age=28800",
        ] {
            assert!(header.contains(key));
        }
        absent(header, &[token, "P@ssw0rd", "$argon2"]);
        let cookie = header.split(';').next().unwrap();
        make("added", "public", "protected: true");
        for (url, body) in [
            (target, "Body-common"),
            ("/blog/individual/", "Body-individual"),
            ("/projects/portfolio/", "Body-projects/portfolio"),
        ] {
            let granted = as_user(&app, url, None, 200, cookie).await;
            assert!(granted.contains(body) && granted.contains("공유 열람 종료"));
            absent(&granted, &[token, "P@ssw0rd", "$argon2"]);
            absent(&call(&app, url, None, 200).await, &[body]);
        }
        for (path, body) in [
            ("other", "Body-other"),
            ("hidden", "Body-hidden"),
            ("added", "Body-added"),
        ] {
            absent(
                &as_user(&app, &format!("/blog/{path}/"), None, 200, cookie).await,
                &[body],
            );
        }
        as_user(&app, "/blog/unwritten/", None, 404, cookie).await;
        as_user(&app, target, Some("password=wrong"), 403, cookie).await;
        let listing = as_user(&app, "/blog/", None, 200, cookie).await;
        assert!(listing.contains("공유받은 글 3개"));
        for url in [
            "/",
            "/blog/",
            "/blog/?q=Body",
            "/rss.xml",
            "/sitemap.xml",
            "/projects/",
        ] {
            let page = as_user(&app, url, None, 200, cookie).await;
            absent(
                &page,
                &[
                    token,
                    "P@ssw0rd",
                    "$argon2",
                    "Body-",
                    "Title-hidden",
                    "Title-unwritten",
                ],
            );
        }
        absent(
            &call(&app, "/blog/common/?pw=P%40ssw0rd", None, 200).await,
            &["Body-common"],
        );
        // Keep the ID so the hash and publication checks are each independently necessary.
        let change = |name: &str, from: &str, to: &str| {
            let file = root.path().join(format!("{name}.md"));
            fs::write(&file, fs::read_to_string(&file).unwrap().replace(from, to)).unwrap();
        };
        change("individual", &independent, &other);
        absent(
            &as_user(&app, "/blog/individual/", None, 200, cookie).await,
            &["Body-individual"],
        );
        change("common", "visibility: public", "visibility: private");
        absent(
            &as_user(&app, target, None, 200, cookie).await,
            &["Body-common"],
        );
        absent(
            &as_user(&app, "/blog/", None, 200, cookie).await,
            &["Title-common", "/common/"],
        );
        as_user(&app, "/_share/end", Some(""), 303, cookie).await;
        let project = "/projects/portfolio/";
        absent(
            &as_user(&app, project, None, 200, cookie).await,
            &["Body-projects/portfolio"],
        );

        // Only the link persists across restarts. Revocation invalidates current sessions too.
        drop((app, management));
        let (app, management) = make_site();
        let redemption = response_as(&app, "/_share/", Some(&data), 303, "").await;
        let cookie = redemption.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap();
        assert!(
            as_user(&app, project, None, 200, cookie)
                .await
                .contains("Body-projects/portfolio")
        );
        let portfolio = as_user(&app, project, None, 200, cookie).await;
        let picture = image_url(&portfolio);
        image_bytes(&app, picture, "", 404).await;
        assert_eq!(image_bytes(&app, picture, cookie, 200).await, b"grant");
        call(&management, "/shares/1/revoke", Some(""), 303).await;
        image_bytes(&app, picture, cookie, 404).await;
        absent(
            &as_user(&app, project, None, 200, cookie).await,
            &["Body-projects/portfolio"],
        );
        call(&app, "/_share/", Some(&data), 403).await;
    }

    // B25. 댓글과 방명록은 같은 익명 작성 정보를 쓰되 삭제와 글 열람은 별도로 확인한다.
    #[tokio::test]
    async fn guest_writing() {
        let root = tempfile::tempdir().unwrap();
        write(
            root.path(),
            "note.md",
            "title: Note\nvisibility: public",
            "article",
        );
        write(
            root.path(),
            "lock.md",
            &format!(
                "title: Lock\nvisibility: private\npassword_hash: {}",
                hash()
            ),
            "LockedBody",
        );
        let (app, _) = site(root.path());
        let comment = "/comments/blog/note/";
        let lock = "/comments/blog/lock/";
        let book = "/guestbook/";
        for (data, status) in [
            ("message=OnlyName&name=Solo", 303),
            ("message=+&delete_password=erase", 422),
        ] {
            let res = response_as(&app, book, Some(data), status, "").await;
            assert!(!res.headers().contains_key(header::SET_COOKIE));
        }
        let first = "name=Reader&message=First&delete_password=erase";
        let res = response_as(&app, comment, Some(first), 303, "").await;
        let header = res.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(header.starts_with("blog_8080_guest="));
        assert!(
            header.contains("Max-Age=1800")
                && header.contains("HttpOnly")
                && header.contains("SameSite=Lax")
        );
        absent(header, &["Reader", "erase", "argon2"]);
        let cookie = header.split(';').next().unwrap();
        for url in ["/", "/projects/", "/blog/", "/blog/note/", book] {
            let res = response_as(&app, url, None, 200, cookie).await;
            assert_eq!(res.headers()[header::SET_COOKIE], header);
        }
        for (url, status) in [("/style.css", 200), ("/rss.xml", 200), ("/missing/", 404)] {
            let res = response_as(&app, url, None, status, cookie).await;
            assert!(!res.headers().contains_key(header::SET_COOKIE));
        }
        let html = as_user(&app, book, None, 200, cookie).await;
        assert!(html.contains("기억 해제") && html.contains("Reader"));
        absent(
            &html,
            &[
                "id=\"writer\"",
                "id=\"delete-password\"",
                "erase",
                "argon2",
                cookie,
            ],
        );
        assert!(call(&app, book, None, 200).await.contains("id=\"writer\""));
        let data = "message=Second&guest_name=Reader";
        as_user(&app, book, Some(data), 303, cookie).await;
        let html = call(&app, book, None, 200).await;
        assert!(html.contains("Reader") && html.contains("Second"));
        call(&app, book, Some("action=delete&id=3"), 403).await;
        as_user(&app, book, Some("action=delete&id=3"), 303, cookie).await;
        let failed = as_user(&app, lock, Some(data), 403, cookie).await;
        absent(&failed, &["LockedBody", "Reader"]);
        let res = response_as(
            &app,
            "/auth/logout",
            Some("next=%2Fguestbook%2F"),
            303,
            cookie,
        )
        .await;
        assert!(
            res.headers().get_all(header::SET_COOKIE).iter().any(|v| v
                .to_str()
                .unwrap()
                .contains("_guest=")
                && v.to_str().unwrap().contains("Max-Age=0"))
        );
        as_user(&app, book, Some(data), 409, cookie).await;
        as_user(&app, book, Some(data), 409, "").await;
        absent(&call(&app, book, None, 200).await, &["Second"]);

        let res = response_as(
            &app,
            lock,
            Some("message=Third&delete_password=again&password=P@ssw0rd"),
            200,
            "",
        )
        .await;
        assert!(res.headers().contains_key(header::SET_COOKIE));
        let html = String::from_utf8(
            to_bytes(res.into_body(), 1024 * 1024)
                .await
                .unwrap()
                .to_vec(),
        )
        .unwrap();
        assert!(
            html.contains("기억 해제")
                && html.contains("Third")
                && html.contains("comment-password")
        );
        absent(
            &html,
            &[
                "again",
                "P@ssw0rd",
                "argon2",
                "id=\"writer\"",
                "name=\"delete_password\"",
            ],
        );
    }

    // B36. 방명록과 댓글은 같은 요청 한도를 사용하고 삭제는 계속 허용한다.
    #[tokio::test]
    async fn message_spam_limit() {
        let root = tempfile::tempdir().unwrap();
        write(
            root.path(),
            "one.md",
            "title: One\nvisibility: public",
            "body",
        );
        let accounts = login::Accounts::new("http://127.0.0.1:8080", "/blog/");
        let cookie = accounts.test_cookie(login::Author {
            name: "Writer".into(),
            provider: "GitHub",
            subject: "writer".into(),
        });
        let (app, _) = site_with_accounts(root.path(), accounts);
        let book = "/guestbook/";
        let comments = "/comments/blog/one/";
        for url in [book, comments] {
            call(&app, url, Some("website=bot&message=RejectMe"), 400).await;
        }
        for i in 0..12 {
            let url = if i % 2 == 0 { book } else { comments };
            as_user(
                &app,
                url,
                Some(&format!("message=Message{i}")),
                303,
                &cookie,
            )
            .await;
        }
        for url in [comments, book] {
            let res = response_as(&app, url, Some("message=RejectMe"), 429, "").await;
            assert_eq!(res.headers()[header::RETRY_AFTER], "60");
        }
        as_user(&app, book, Some("action=delete&id=1"), 303, &cookie).await;
        for url in [book, "/blog/one/"] {
            absent(&call(&app, url, None, 200).await, &["RejectMe", "Message0"]);
        }
    }

    // B37. 원댓글과 같은 글 및 공개 범위에만 한 단계로 연결한다.
    #[tokio::test]
    async fn comment_replies() {
        let root = tempfile::tempdir().unwrap();
        let accounts = login::Accounts::new("http://127.0.0.1:8080", "/blog/");
        let cookie = accounts.test_cookie(login::Author {
            name: "Writer".into(),
            provider: "GitHub",
            subject: "writer".into(),
        });
        let (app, admin) = site_with_accounts(root.path(), accounts);
        write(
            root.path(),
            "one.md",
            "title: One\nvisibility: public",
            "body",
        );
        write(
            root.path(),
            "two.md",
            "title: Two\nvisibility: public",
            "body",
        );
        write(
            root.path(),
            "lock.md",
            &format!("title: Lock\nvisibility: public\npassword_hash: {}", hash()),
            "SecretBody",
        );
        let target = "/comments/blog/one/";
        call(&app, target, Some("message=Parent"), 303).await;
        call(&app, target, Some("message=Later"), 303).await;
        let reply = "parent_id=1&message=Child";
        let res = response_as(&app, target, Some(reply), 303, &cookie).await;
        assert_eq!(res.headers()[header::LOCATION], "/blog/one/#message-1");
        let page = as_user(&app, "/blog/one/", None, 200, &cookie).await;
        assert!(
            page.find("Later").unwrap() < page.find("Parent").unwrap()
                && page.find("Parent").unwrap() < page.find("Child").unwrap()
        );
        assert_eq!(page.matches("답글 쓰기").count(), 2);
        assert!(page.contains("class=\"reply\"") && page.contains("수정 저장"));
        call(&app, "/guestbook/", Some(reply), 422).await;
        call(&app, "/comments/blog/two/", Some(reply), 422).await;
        call(&app, target, Some("parent_id=3&message=Deep"), 422).await;
        call(&app, target, Some("action=delete&id=3"), 403).await;
        as_user(
            &app,
            target,
            Some("action=edit&id=3&message=Edited"),
            303,
            &cookie,
        )
        .await;
        call(&admin, "/delete/1", Some(""), 303).await;
        let page = call(&app, "/blog/one/", None, 200).await;
        assert!(page.contains("삭제된 댓글의 답글") && page.contains("Edited"));
        call(&app, target, Some(reply), 422).await;
        as_user(&app, target, Some("action=delete&id=3"), 303, &cookie).await;
        let lock = "/comments/blog/lock/";
        call(
            &app,
            lock,
            Some("message=SecretParent&password=P@ssw0rd"),
            200,
        )
        .await;
        call(&app, lock, Some("parent_id=4&message=SecretChild"), 403).await;
        let page = call(
            &app,
            lock,
            Some("parent_id=4&message=SecretChild&password=P@ssw0rd"),
            200,
        )
        .await;
        assert!(page.contains("SecretChild") && page.contains("class=\"reply\""));
        for html in [
            call(&app, "/blog/lock/", None, 200).await,
            call(&admin, "/", None, 200).await,
        ] {
            absent(&html, &["SecretChild", "SecretParent"]);
        }
    }

    // B28. 목록 순서와 같은 양옆 글만 본문과 댓글 사이에 연결한다.
    #[tokio::test]
    async fn series_navigation() {
        let root = tempfile::tempdir().unwrap();
        for (file, title, fields) in [
            ("a/start.md", "Start", "series: Guide\nseries_order: 1"),
            ("b/middle.md", "Middle", "series: Guide\nseries_order: 3"),
            ("c/end.md", "End", "series: Guide"),
            ("solo.md", "Solo", "series: Solo"),
            ("plain.md", "Plain", ""),
        ] {
            write(
                root.path(),
                file,
                &format!("title: {title}\nvisibility: public\n{fields}"),
                "body",
            );
        }
        write(
            root.path(),
            "hidden.md",
            "title: HiddenPart\nvisibility: private\nseries: Guide\nseries_order: 2",
            "hidden",
        );
        write(
            root.path(),
            "lock.md",
            &format!(
                "title: LockedPart\nvisibility: public\nseries: Guide\nseries_order: 4\npassword_hash: {}",
                hash()
            ),
            "locked",
        );
        let (app, _) = site(root.path());
        for (path, prev, next) in [
            ("a/start", None, Some("Middle")),
            ("b/middle", Some("Start"), Some("End")),
            ("c/end", Some("Middle"), None),
        ] {
            let html = call(&app, &format!("/blog/{path}/"), None, 200).await;
            absent(&html, &["← 전체 글", "HiddenPart", "LockedPart"]);
            let after = html.split_once("</article>").unwrap().1;
            let nav = after.split_once("<section id=\"comments\">").unwrap().0;
            assert!(nav.contains("class=\"series-nav\""));
            for (rel, title) in [("prev", prev), ("next", next)] {
                let link = nav.split_once(&format!("rel=\"{rel}\""));
                assert_eq!(link.is_some(), title.is_some());
                if let Some(title) = title {
                    assert!(
                        link.unwrap()
                            .1
                            .split_once("</a>")
                            .unwrap()
                            .0
                            .contains(title)
                    );
                }
            }
        }
        for path in ["solo", "plain", "hidden", "lock"] {
            let html = call(&app, &format!("/blog/{path}/"), None, 200).await;
            absent(&html, &["series-nav", "← 전체 글", "← 글 목록"]);
        }
    }

    // B27. 다른 브라우저가 같은 닉네임과 비밀번호를 지정해도 삭제 권한은 공유되지 않는다.
    #[tokio::test]
    async fn remembered_deletion() {
        let root = tempfile::tempdir().unwrap();
        write(
            root.path(),
            "note.md",
            "title: Note\nvisibility: public",
            "body",
        );
        write(
            root.path(),
            "lock.md",
            &format!("title: Lock\nvisibility: public\npassword_hash: {}", hash()),
            "LockedBody",
        );
        let (app, _) = site(root.path());
        let comment = "/comments/blog/note/";
        let book = "/guestbook/";
        let lock = "/comments/blog/lock/";
        let mut cookies = Vec::new();
        for message in ["Mine", "Other"] {
            let form = format!("message={message}&name=Reader&delete_password=erase");
            let res = response_as(&app, comment, Some(&form), 303, "").await;
            cookies.push(
                res.headers()[header::SET_COOKIE]
                    .to_str()
                    .unwrap()
                    .split(';')
                    .next()
                    .unwrap()
                    .to_owned(),
            );
        }
        let mine = &cookies[0];
        let html = as_user(&app, "/blog/note/", None, 200, mine).await;
        assert_eq!(html.matches("삭제 확인").count(), 2);
        assert_eq!(html.matches("name=\"delete_password\"").count(), 1);
        absent(&html, &["수정 저장", "erase", "argon2", mine]);
        as_user(&app, comment, Some("action=delete&id=1"), 403, &cookies[1]).await;
        as_user(&app, comment, Some("action=delete&id=2"), 403, mine).await;
        as_user(&app, book, Some("action=delete&id=1"), 403, mine).await;
        as_user(
            &app,
            comment,
            Some("action=edit&id=1&message=Oops"),
            403,
            mine,
        )
        .await;
        as_user(
            &app,
            comment,
            Some("action=delete&id=1&delete_password=wrong"),
            403,
            mine,
        )
        .await;
        as_user(&app, comment, Some("action=delete&id=1"), 303, mine).await;
        let html = call(&app, "/blog/note/", None, 200).await;
        assert!(html.contains("Other") && !html.contains("Mine"));

        let html = as_user(
            &app,
            lock,
            Some("message=Protected&password=P@ssw0rd"),
            200,
            mine,
        )
        .await;
        assert!(html.contains("삭제 확인") && html.contains("글 비밀번호"));
        absent(&html, &["name=\"delete_password\"", "argon2"]);
        as_user(&app, lock, Some("action=delete&id=3"), 403, mine).await;
        let html = as_user(
            &app,
            lock,
            Some("action=delete&id=3&password=P@ssw0rd"),
            200,
            mine,
        )
        .await;
        absent(&html, &["Protected", "삭제 확인"]);

        as_user(&app, book, Some("message=BeforeLogout"), 303, mine).await;
        as_user(
            &app,
            "/auth/logout",
            Some("next=%2Fguestbook%2F"),
            303,
            mine,
        )
        .await;
        as_user(&app, book, Some("action=delete&id=4"), 403, mine).await;
        let html = as_user(&app, book, None, 200, mine).await;
        assert!(html.contains("BeforeLogout") && html.contains("autocomplete=\"off\" required"));
        as_user(
            &app,
            book,
            Some("action=delete&id=4&delete_password=erase"),
            303,
            mine,
        )
        .await;
    }

    // B23
    #[tokio::test]
    async fn anonymous_deletion() {
        let root = tempfile::tempdir().unwrap();
        let (app, admin) = site(root.path());
        write(
            root.path(),
            "note.md",
            "title: Note\nvisibility: public",
            "article",
        );
        write(
            root.path(),
            "lock.md",
            &format!(
                "title: Lock\nvisibility: private\npassword_hash: {}",
                hash()
            ),
            "LockedBody",
        );
        let comment = "/comments/blog/note/";
        let lock = "/comments/blog/lock/";
        call(&app, comment, Some("message=KeepMe"), 303).await;
        call(
            &app,
            comment,
            Some("message=Anon&delete_password=erase1"),
            303,
        )
        .await;
        call(
            &app,
            "/guestbook/",
            Some("message=Guest&name=Name&delete_password=erase2"),
            303,
        )
        .await;
        call(
            &app,
            lock,
            Some("message=ProtectedComment&delete_password=erase3&password=P@ssw0rd"),
            200,
        )
        .await;
        let html = call(&app, "/blog/note/", None, 200).await;
        assert_eq!(html.matches("삭제 확인").count(), 1);
        absent(&html, &["erase1", "$argon2", "수정 저장"]);
        let management = call(&admin, "/", None, 200).await;
        absent(
            &management,
            &["erase1", "erase2", "erase3", "$argon2", "ProtectedComment"],
        );
        let db = rusqlite::Connection::open(root.path().join("test.sqlite3")).unwrap();
        let stored: String = db
            .query_row("SELECT delete_hash FROM messages WHERE id=2", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(stored.starts_with("$argon2id$"));
        for form in [
            "action=delete&id=1&delete_password=test",
            "action=delete&id=2",
            "action=delete&id=2&delete_password=wrong",
            "action=edit&id=2&delete_password=erase1&message=Changed",
            "action=delete&id=3&delete_password=erase2",
        ] {
            call(&app, comment, Some(form), 403).await;
        }
        call(
            &app,
            comment,
            Some("action=delete&id=2&delete_password=erase1"),
            303,
        )
        .await;
        call(
            &app,
            "/guestbook/",
            Some("action=delete&id=3&delete_password=erase2"),
            303,
        )
        .await;
        for form in [
            "action=delete&id=4&delete_password=erase3",
            "action=delete&id=4&password=P@ssw0rd&delete_password=bad",
        ] {
            let res = call(&app, lock, Some(form), 403).await;
            absent(&res, &["ProtectedComment", "LockedBody"]);
        }
        let page = call(
            &app,
            lock,
            Some("action=delete&id=4&password=P@ssw0rd&delete_password=erase3"),
            200,
        )
        .await;
        assert!(page.contains("LockedBody"));
        absent(&page, &["ProtectedComment"]);
        let remaining: String = db
            .query_row("SELECT group_concat(message) FROM messages", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(remaining, "KeepMe");
    }

    // B23, B24
    #[tokio::test]
    async fn author_and_admin_permissions() {
        let root = tempfile::tempdir().unwrap();
        let accounts = login::Accounts::new("http://127.0.0.1:8080", "/blog/");
        let user = |provider, subject: &str| {
            accounts.test_cookie(login::Author {
                provider,
                subject: subject.to_owned(),
                name: "SameName".into(),
            })
        };
        let a = user("GitHub", "acct-1");
        let other = user("GitHub", "acct-2");
        let google = user("Google", "acct-1");
        let (app, admin) = site_with_accounts(root.path(), accounts.clone());
        write(
            root.path(),
            "note.md",
            "title: Note\nvisibility: public",
            "article",
        );
        write(
            root.path(),
            "other.md",
            "title: Private\nvisibility: private",
            "private",
        );
        let target = "/comments/blog/note/";
        let page = "/blog/note/";
        let book = "/guestbook/";
        as_user(
            &app,
            target,
            Some("message=Initial&name=WrongName&delete_password=ignored"),
            303,
            &a,
        )
        .await;
        let mine = as_user(&app, page, None, 200, &a).await;
        assert!(mine.contains("수정 저장") && mine.contains("삭제 확인"));
        absent(&mine, &["acct-1", "WrongName", "ignored"]);
        for visitor in [&other[..], &google[..], ""] {
            let html = as_user(&app, page, None, 200, visitor).await;
            absent(&html, &["수정 저장", "삭제 확인", "acct-1"]);
            as_user(
                &app,
                target,
                Some("action=edit&id=1&message=Forged"),
                403,
                visitor,
            )
            .await;
            as_user(&app, target, Some("action=delete&id=1"), 403, visitor).await;
        }
        call(
            &app,
            target,
            Some("action=delete&id=1&delete_password=ignored"),
            403,
        )
        .await;
        as_user(&app, book, Some("action=delete&id=1"), 403, &a).await;
        as_user(
            &app,
            target,
            Some("action=edit&id=1&message=Updated"),
            303,
            &a,
        )
        .await;
        as_user(&app, book, Some("message=BookEntry"), 303, &a).await;
        as_user(
            &app,
            book,
            Some("action=edit&id=2&message=BookEdited"),
            303,
            &a,
        )
        .await;
        as_user(
            &app,
            "/comments/blog/other/",
            Some("message=PrivateEntry"),
            303,
            &a,
        )
        .await;
        as_user(&app, target, Some("message=Another"), 303, &other).await;
        as_user(&app, target, Some("message=OtherProvider"), 303, &google).await;
        call(
            &app,
            target,
            Some("name=SameName&message=AnonymousEntry"),
            303,
        )
        .await;
        let dashboard = call(&admin, "/", None, 200).await;
        assert!(
            dashboard.contains("Updated")
                && dashboard.contains("PrivateEntry")
                && dashboard.contains("BookEdited")
        );
        assert!(dashboard.contains("계정 ID acct-1") && dashboard.contains("비공개"));
        let block = "provider=GitHub&subject=acct-1&operation=block";
        // 공개 서버에는 관리 경로가 없어서 일반 글의 POST 폼 검사에서 거부된다.
        call(&app, "/accounts", Some(block), 422).await;
        assert!(!call(&admin, "/", None, 200).await.contains("차단 해제"));
        call(&admin, "/accounts", Some(block), 303).await;
        drop((app, admin));
        let (app, admin) = site_with_accounts(root.path(), accounts.clone());
        let again = user("GitHub", "acct-1");
        for path in [target, book] {
            as_user(&app, path, Some("message=Blocked"), 403, &again).await;
        }
        as_user(
            &app,
            target,
            Some("action=edit&id=1&message=Blocked"),
            403,
            &again,
        )
        .await;
        as_user(&app, target, Some("action=delete&id=1"), 303, &again).await;
        as_user(&app, target, Some("message=Allowed"), 303, &google).await;
        let purge = "provider=GitHub&subject=acct-1&operation=purge";
        call(&admin, "/accounts", Some(purge), 422).await;
        assert!(call(&app, book, None, 200).await.contains("BookEdited"));
        call(
            &admin,
            "/accounts",
            Some(&format!("{purge}&confirm=yes")),
            303,
        )
        .await;
        let dashboard = call(&admin, "/", None, 200).await;
        absent(&dashboard, &["PrivateEntry", "BookEdited", "Updated"]);
        for s in ["Another", "OtherProvider", "AnonymousEntry", "차단 해제"] {
            assert!(dashboard.contains(s));
        }
        as_user(&app, book, Some("message=Blocked"), 403, &again).await;
        call(
            &admin,
            "/accounts",
            Some("provider=GitHub&subject=acct-1&operation=unblock"),
            303,
        )
        .await;
        as_user(&app, book, Some("message=AllowedAgain"), 303, &again).await;
        assert!(call(&app, book, None, 200).await.contains("AllowedAgain"));
    }

    // B18
    #[tokio::test]
    async fn anonymous_messages() {
        let root = tempfile::tempdir().unwrap();
        write(
            root.path(),
            "note.md",
            "title: Note\nvisibility: public",
            "body",
        );
        let (app, _) = site(root.path());
        for (target, page) in [
            ("/comments/blog/note/", "/blog/note/"),
            ("/guestbook/", "/guestbook/"),
        ] {
            call(
                &app,
                target,
                Some("message=AnonymousTest&provider=GitHub&subject=123"),
                303,
            )
            .await;
            call(&app, target, Some("name=+&message=BlankName"), 303).await;
            call(&app, target, Some("name=Kim&message=NamedTest"), 303).await;
            let html = call(&app, page, None, 200).await;
            assert_eq!(html.matches("<strong>익명</strong>").count(), 2);
            assert!(html.contains("<strong>Kim</strong>"));
            absent(&html, &["class=\"verified\""]);
        }
    }

    // B16
    #[tokio::test]
    async fn comments_follow_post_id() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let meta = "title: Original\nvisibility: public";
        write(dir, "old.md", meta, "body");
        let (public, _) = site(dir);
        call(
            &public,
            "/comments/blog/old/",
            Some("name=Kim&message=FirstComment"),
            303,
        )
        .await;
        fs::create_dir(dir.join("dev")).unwrap();
        fs::rename(dir.join("old.md"), dir.join("dev/new.md")).unwrap();
        write(dir, "old.md", meta, "same content");
        let (public, admin) = site(dir);
        let moved = call(&public, "/blog/dev/new/", None, 200).await;
        assert!(moved.contains("FirstComment"));
        let catalog = posts::Catalog::load(dir).unwrap();
        let id = catalog.get("blog/dev/new/").unwrap().id.unwrap();
        assert_ne!(catalog.get("blog/old/").unwrap().id, Some(id));
        for path in ["/blog/old/", "/blog/", "/rss.xml"] {
            absent(
                &call(&public, path, None, 200).await,
                &["FirstComment", &id.to_string()],
            );
        }
        absent(&moved, &[&id.to_string()]);
        assert!(call(&admin, "/", None, 200).await.contains("FirstComment"));
        fs::remove_file(dir.join("dev/new.md")).unwrap();
        absent(&call(&admin, "/", None, 200).await, &["FirstComment"]);
    }

    // B16
    #[tokio::test]
    async fn legacy_comment_migration() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let db = dir.join("test.sqlite3");
        let store = storage::Store::open(Some(&db), None).unwrap();
        for (topic, message) in [
            ("/one/", "OldComment"),
            ("locked:/two/", "LockedComment"),
            ("/gone/", "Orphan"),
            (storage::GUESTBOOK, "GuestEntry"),
        ] {
            store
                .apply(
                    topic,
                    &storage::Submission {
                        name: "A".into(),
                        message: message.into(),
                        ..Default::default()
                    },
                    None,
                    None,
                )
                .unwrap();
        }
        drop(store);
        write(dir, "one.md", "title: One\nvisibility: public", "one");
        write(
            dir,
            "two.md",
            &format!("title: Two\nvisibility: public\npassword_hash: {}", hash()),
            "two",
        );
        let (public, admin) = site(dir);
        assert!(
            call(&public, "/blog/one/", None, 200)
                .await
                .contains("OldComment")
        );
        absent(
            &call(&public, "/blog/two/", None, 200).await,
            &["LockedComment"],
        );
        assert!(
            call(&public, "/blog/two/", Some("password=P@ssw0rd"), 200)
                .await
                .contains("LockedComment")
        );
        absent(
            &call(&admin, "/", None, 200).await,
            &["LockedComment", "Orphan"],
        );
        assert!(
            call(&public, "/guestbook/", None, 200)
                .await
                .contains("GuestEntry")
        );
        write(dir, "gone.md", "title: New\nvisibility: public", "new");
        let (public, _) = site(dir);
        absent(&call(&public, "/blog/gone/", None, 200).await, &["Orphan"]);
    }

    // B09
    #[tokio::test]
    async fn comment_permissions() {
        let root = tempfile::tempdir().unwrap();
        let (public, admin) = site(root.path());
        let id = uuid::Uuid::new_v4();
        write(
            root.path(),
            "a.md",
            &format!("id: {id}\ntitle: Blog\nvisibility: public"),
            "body",
        );
        let msg = "name=Alice&message=Message42";
        call(&public, "/comments/blog/a/", Some(msg), 303).await;
        assert!(
            call(&public, "/blog/a/", None, 200)
                .await
                .contains("Message42")
        );
        assert!(call(&admin, "/", None, 200).await.contains("Message42"));
        absent(
            &call(&public, "/guestbook/", None, 200).await,
            &["Message42"],
        );
        write(
            root.path(),
            "a.md",
            &format!(
                "id: {id}\ntitle: Blog\nvisibility: public\npassword_hash: {}",
                hash()
            ),
            "body",
        );
        for site in ["/blog/a/", "/rss.xml", "/"] {
            absent(&call(&public, site, None, 200).await, &["Message42"]);
        }
        call(&public, "/comments/blog/a/", Some(msg), 403).await;
        let wrong = call(
            &public,
            "/comments/blog/a/",
            Some("name=Alice&message=Rejected&password=wrong"),
            403,
        )
        .await;
        absent(&wrong, &["Message42", "Rejected"]);
        let ok = call(
            &public,
            "/comments/blog/a/",
            Some("name=Kim&message=Accepted&password=P@ssw0rd"),
            200,
        )
        .await;
        assert!(ok.contains("Accepted"));
        absent(&ok, &["Message42", "Rejected", "P@ssw0rd", hash()]);
        absent(
            &call(&admin, "/", None, 200).await,
            &["Message42", "Accepted"],
        );
        write(
            root.path(),
            "a.md",
            &format!("id: {id}\ntitle: Blog\nvisibility: public"),
            "body",
        );
        let reopened = call(&public, "/blog/a/", None, 200).await;
        assert!(reopened.contains("Message42"));
        absent(&reopened, &["Accepted"]);
        absent(&call(&admin, "/", None, 200).await, &["Accepted"]);
        write(
            root.path(),
            "a.md",
            &format!("id: {id}\ntitle: HiddenTitle\nvisibility: private"),
            "body",
        );
        call(&public, "/comments/blog/a/", Some(msg), 303).await;
        call(&public, "/blog/a/", None, 200).await;
        let page = call(&admin, "/", None, 200).await;
        assert!(
            page.contains("Message42") && page.contains("HiddenTitle") && page.contains("비공개")
        );
        absent(&page, &["Accepted"]);
    }

    // B93. JSON is available only through the loopback management router.
    #[tokio::test]
    async fn community_management_json() {
        let root = tempfile::tempdir().unwrap();
        let (public, admin) = site(root.path());
        call(&public, "/community.json", None, 404).await;
        call(
            &public,
            "/guestbook/",
            Some("name=Alice&message=hello"),
            303,
        )
        .await;
        let db = rusqlite::Connection::open(root.path().join("test.sqlite3")).unwrap();
        db.execute("INSERT INTO messages(topic,name,message) VALUES('locked:unknown','SecretAuthor','HiddenBody')", []).unwrap();
        let body = call(&admin, "/community.json", None, 200).await;
        absent(&body, &["SecretAuthor", "HiddenBody", "delete_hash"]);
        let data: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert!(data["messages"][0]["content"].is_null());
        assert_eq!(data["messages"][1]["guestbook"], true);
        assert_eq!(data["messages"][1]["content"]["message"], "hello");
        call(&admin, "/delete/1", Some(""), 303).await;
        absent(
            &call(&admin, "/community.json", None, 200).await,
            &["hello"],
        );
    }

    // B10
    #[tokio::test]
    async fn guestbook_and_moderation() {
        let root = tempfile::tempdir().unwrap();
        let (public, admin) = site(root.path());
        call(&public, "/guestbook/", Some("name=Bob&message=+"), 422).await;
        call(
            &public,
            "/guestbook/",
            Some(&format!("name=Bob&message={}", "x".repeat(1001))),
            422,
        )
        .await;
        for _ in 0..2 {
            call(
                &public,
                "/guestbook/",
                Some("name=Bob&message=%3Cb%3Enote%3C%2Fb%3E"),
                303,
            )
            .await;
        }
        drop((public, admin));
        let (public, admin) = site(root.path());
        for (app, url) in [(&public, "/guestbook/"), (&admin, "/")] {
            let page = call(app, url, None, 200).await;
            assert_eq!(page.matches("&lt;b&gt;note").count(), 1);
            absent(&page, &["<b>note"]);
        }
        call(&public, "/delete/1", Some("password="), 404).await;
        let bad = Request::post("/delete/1")
            .header("host", "127.0.0.1:8090")
            .header("origin", "http://127.0.0.1:8080")
            .body(Body::empty())
            .unwrap();
        assert_eq!(admin.clone().oneshot(bad).await.unwrap().status(), 403);
        assert!(
            call(&public, "/guestbook/", None, 200)
                .await
                .contains("Bob")
        );
        call(&admin, "/delete/1", Some(""), 303).await;
        absent(&call(&public, "/guestbook/", None, 200).await, &["Bob"]);
    }

    // B38. 같은 주소를 새 글이 사용해도 기존 조회 수는 글 ID를 따라간다.
    #[tokio::test]
    async fn post_views_follow_id() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let meta = "title: Original\nvisibility: public";
        write(dir, "old.md", meta, "body");
        let (public, admin) = site(dir);
        for path in ["/", "/blog/", "/blog/?q=Original"] {
            assert!(call(&public, path, None, 200).await.contains("조회 0회"));
        }
        call(&public, "/old/", None, 308).await;
        let head = Request::head("/blog/old/").body(Body::empty()).unwrap();
        assert_eq!(public.clone().oneshot(head).await.unwrap().status(), 200);
        for n in 1..=2 {
            assert!(
                call(&public, "/blog/old/", None, 200)
                    .await
                    .contains(&format!("조회 {n}회"))
            );
        }
        assert!(
            call(&public, "/blog/", None, 200)
                .await
                .contains("조회 2회")
        );
        drop((public, admin));
        fs::create_dir(dir.join("dev")).unwrap();
        fs::rename(dir.join("old.md"), dir.join("dev/new.md")).unwrap();
        write(
            dir,
            "old.md",
            "title: Replacement\nvisibility: public",
            "body",
        );
        let (public, admin) = site(dir);
        assert!(
            call(&public, "/blog/dev/new/", None, 200)
                .await
                .contains("조회 3회")
        );
        assert!(
            call(&public, "/blog/old/", None, 200)
                .await
                .contains("조회 1회")
        );
        let board = call(&admin, "/", None, 200).await;
        assert!(board.find("Original").unwrap() < board.find("Replacement").unwrap());
        assert!(board.contains("<td>3</td>"));
        fs::remove_file(dir.join("dev/new.md")).unwrap();
        absent(&call(&admin, "/", None, 200).await, &["Original"]);
    }

    // B38. 보호 글은 본문을 연 경우에만 집계한다.
    #[tokio::test]
    async fn post_views_visibility() {
        let (root, disabled) = fixture();
        let dir = root.path();
        write(
            dir,
            "lock.md",
            &format!(
                "title: Locked\nvisibility: public\npassword_hash: {}",
                hash()
            ),
            "SecretText",
        );
        write(
            dir,
            "hidden.md",
            "title: PrivateText\nvisibility: private",
            "hidden",
        );
        write(
            dir,
            "projects/demo.md",
            "title: ProjectPage\nvisibility: public",
            "demo",
        );
        write(
            dir,
            "draft.md",
            "title: DraftText\nvisibility: draft",
            "draft",
        );
        absent(
            &request(&disabled, "/blog/hidden/", None, 200).await,
            &["post-views"],
        );
        let (public, admin) = site(dir);
        let url = "/blog/lock/";
        for page in [
            call(&public, url, None, 200).await,
            call(&public, url, Some("password=wrong"), 403).await,
        ] {
            absent(&page, &["SecretText", "post-views"]);
        }
        let opened = call(&public, url, Some("password=P@ssw0rd"), 200).await;
        assert!(opened.contains("SecretText") && opened.contains("조회 1회"));
        let reply = call(
            &public,
            "/comments/blog/lock/",
            Some("password=P@ssw0rd&message=Test"),
            200,
        )
        .await;
        assert!(reply.contains("조회 1회"));
        assert!(
            call(&public, "/blog/hidden/", None, 200)
                .await
                .contains("조회 1회")
        );
        call(&public, "/blog/draft/", None, 404).await;
        for path in [
            "/",
            "/blog/",
            "/blog/?q=Locked",
            "/projects/demo/",
            "/rss.xml",
            url,
        ] {
            absent(
                &call(&public, path, None, 200).await,
                &["PrivateText", "SecretText", "post-views", "DraftText"],
            );
        }
        let board = call(&admin, "/", None, 200).await;
        assert!(board.contains("PrivateText") && board.contains("Locked"));
        assert_eq!(board.matches("<td>1</td>").count(), 2);
        absent(&board, &["DraftText", "SecretText", "ProjectPage"]);
    }

    // B38. 잘못된 테마로 본문 출력이 실패하면 조회 수가 남지 않는다.
    #[test]
    fn post_views_rollback() {
        let store = storage::Store::open(None, None).unwrap();
        let id = uuid::Uuid::new_v4();
        let result = store.with_post_views(id, true, |_| anyhow::bail!("render failed"));
        assert!(result.is_err());
        assert!(store.post_counts().unwrap().is_empty());
    }

    // B74. A TCP peer, a password form and an authorized read are distinct facts.
    #[tokio::test]
    async fn b74_stored_visit_details() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("test.sqlite3");
        write(
            root.path(),
            "hidden.md",
            "title: HiddenArticle\nvisibility: private",
            "PrivateBody",
        );
        write(
            root.path(),
            "locked.md",
            &format!(
                "title: LockedTitle\nvisibility: public\npassword_hash: {}",
                hash()
            ),
            "LockedBody",
        );
        let mut config = Config::load("config.example.toml").unwrap();
        config.content_dir = root.path().to_owned();
        config.database = Some(file.clone());
        config.base_url = "https://example.org".into();
        config.visit_details = Some(true);
        let (public, admin) = web::routers(
            config,
            theme::Theme::load(Path::new("themes/default")).unwrap(),
        )
        .unwrap();
        let home = public
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/blog/?q=do-not-store")
                    .extension(ConnectInfo(
                        "[::ffff:10.2.3.4]:1234".parse::<SocketAddr>().unwrap(),
                    ))
                    .header("x-forwarded-for", "1.2.3.4")
                    .header("cookie", "sentinel=do-not-store")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(home.status(), 200);
        call(&public, "/blog/hidden/", None, 200).await;
        call(&public, "/blog/locked/", None, 200).await;
        call(&public, "/blog/locked/", Some("password=incorrect"), 403).await;
        call(&public, "/blog/locked/", Some("password=P%40ssw0rd"), 200).await;
        call(&public, "/missing/", None, 404).await;
        call(&public, "/style.css", None, 200).await;
        for route in ["/", "/blog/", "/rss.xml", "/sitemap.xml"] {
            absent(
                &request(&public, route, None, 200).await,
                &[
                    "10.2.3.4",
                    "127.0.0.1",
                    "HiddenArticle",
                    "LockedBody",
                    "do-not-store",
                ],
            );
        }
        for route in [
            "/visit_log",
            "/visit_destination",
            "/visits",
            "/data/test.sqlite3",
        ] {
            call(&public, route, None, 404).await;
        }
        let admin_page = call(&admin, "/", None, 200).await;
        assert!(admin_page.contains("만료 없이"));
        absent(&admin_page, &["10.2.3.4", "127.0.0.1", "do-not-store"]);
        let db = rusqlite::Connection::open(&file).unwrap();
        let summary: (i64, i64, i64, i64) = db
            .query_row(
                "SELECT count(*), count(distinct ip), count(post_id),
             (SELECT sum(views) FROM region_views) FROM visit_log",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(summary, (5, 2, 4, 3));
        let rows: Vec<String> = db.prepare("SELECT ip||','||path||','||kind||','||title||','||country FROM visit_log ORDER BY id")
            .unwrap().query_map([], |r| r.get(0)).unwrap().collect::<Result<_,_>>().unwrap();
        assert_eq!(
            rows,
            [
                "10.2.3.4,/blog/,page,,로컬",
                "127.0.0.1,/blog/hidden/,post,HiddenArticle,로컬",
                "127.0.0.1,/blog/locked/,locked,LockedTitle,로컬",
                "127.0.0.1,/blog/locked/,locked,LockedTitle,로컬", // B152. Failed form, no extra view.
                "127.0.0.1,/blog/locked/,unlock,LockedTitle,로컬"
            ]
        );
        db.execute("UPDATE visit_log SET visited_at=1", []).unwrap();
        call(&public, "/blog/", None, 200).await;
        storage::Store::open(Some(&file), None).unwrap();
        assert_eq!(
            db.query_row("SELECT count(*) FROM visit_log", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            6
        );
    }

    // B74. Old deadlines must have no effect, including when opening a site with collection off.
    #[test]
    fn b74_migration_preserves_all_rows_and_indexes() -> anyhow::Result<()> {
        let root = tempfile::tempdir()?;
        let file = root.path().join("visits.sqlite3");
        let db = rusqlite::Connection::open(&file)?;
        db.execute_batch(
            "CREATE TABLE visit_log (
                id INTEGER PRIMARY KEY, visited_at INTEGER NOT NULL, expires_at INTEGER NOT NULL,
                ip TEXT NOT NULL, country TEXT NOT NULL, country_code TEXT, region TEXT, city TEXT NOT NULL,
                latitude REAL, longitude REAL, path TEXT NOT NULL, post_id TEXT, title TEXT NOT NULL, kind TEXT NOT NULL);
             CREATE INDEX visit_expiry ON visit_log(expires_at);
             INSERT INTO visit_log(id,visited_at,expires_at,ip,country,city,path,title,kind) VALUES
                (8,1,2,'192.0.2.1','a','b','/old/','first','post'),
                (12,3,unixepoch()+86400,'192.0.2.2','c','d','/recent/','second','page');"
        )?;
        for _ in 0..2 {
            let store = storage::Store::open(Some(&file), None)?;
            let columns: String = db.query_row(
                "SELECT group_concat(name) FROM pragma_table_info('visit_log')",
                [],
                |row| row.get(0),
            )?;
            assert_eq!(
                columns,
                "id,visited_at,ip,country,country_code,region,city,latitude,longitude,path,post_id,title,kind,referrer,activity,is_private,source_kind,client,client_name,user_agent,referrer_url"
            );
            let fields: String = db.query_row(
                "SELECT group_concat(id||','||visited_at||','||path||','||title,'|' ORDER BY id) FROM visit_log WHERE id<=12",
                [], |row| row.get(0))?;
            assert_eq!(fields, "8,1,/old/,first|12,3,/recent/,second");
            // B147, B157. Existing rows have no recorded referral or program.
            assert_eq!(
                db.query_row(
                    "SELECT count(referrer)+count(client_name)+count(user_agent)+count(referrer_url) FROM visit_log WHERE id<=12",
                    [],
                    |r| r.get::<_, i64>(0)
                )?,
                0
            );
            store.record(
                "127.0.0.1".parse()?,
                Some(storage::Visit {
                    path: "/".into(),
                    post_id: None,
                    title: String::new(),
                    activity: activity::Activity::PageView,
                    private: false,
                    source: "missing",
                    client: Default::default(),
                    referrer: None,
                }),
            )?;
        }
        assert_eq!(
            db.query_row("SELECT count(*) FROM visit_log", [], |r| r.get::<_, u32>(0))?,
            4
        );
        assert_eq!(db.query_row("SELECT count(*) FROM pragma_index_list('visit_log') WHERE name IN ('visit_time','visit_ip','visit_post')", [], |r| r.get::<_, u32>(0))?, 3);
        Ok(())
    }

    #[test]
    fn b74_collection_config_and_b75_external_lookup_are_opt_in() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("test.toml");
        let source = include_str!("../config.example.toml");
        let parse = |setting: &str| {
            fs::write(&file, source.replace("visit_details = false", setting)).unwrap();
            Config::load(file.to_str().unwrap())
        };
        for setting in ["", "visit_details = false", "visit_details_days = 0"] {
            let cfg = parse(setting).unwrap();
            assert!(!cfg.records_visits() && !cfg.visit_map_auto);
        }
        for setting in ["visit_details_days = 30", "visit_details = true"] {
            let cfg = parse(setting).unwrap();
            assert!(cfg.records_visits() && !cfg.visit_map_auto);
        }
        for setting in [
            "visit_details_days = -1",
            "visit_details = 1",
            "visit_details = false\nvisit_details_days = 30",
        ] {
            assert!(parse(setting).is_err());
        }
    }

    // B75. The destination never contributes to page counts and stores no server IP.
    #[test]
    fn b75_server_destination_is_separate() -> anyhow::Result<()> {
        let root = tempfile::tempdir()?;
        let file = root.path().join("test.sqlite3");
        let mmdb = Path::new("data/city.mmdb");
        let store = storage::Store::open(Some(&file), mmdb.is_file().then_some(mmdb))?;
        let db = rusqlite::Connection::open(&file)?;
        let fields: String = db.query_row(
            "SELECT group_concat(name) FROM pragma_table_info('visit_destination')",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(fields, "id,latitude,longitude,city");
        if mmdb.is_file() {
            for _ in 0..2 {
                assert!(store.set_destination(Some("8.8.8.8".parse()?))?);
            }
            assert_eq!(
                db.query_row("SELECT count(*) FROM visit_destination", [], |r| r
                    .get::<_, u32>(0))?,
                1
            );
        }
        for ip in [Some("10.0.0.1".parse()?), None, Some("::1".parse()?)] {
            assert!(!store.set_destination(ip)?);
        }
        for table in ["visit_log", "region_views", "visit_destination"] {
            assert_eq!(
                db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                    .get::<_, u32>(0))?,
                0
            );
        }
        Ok(())
    }

    // B11, B74
    #[tokio::test]
    async fn regional_views() {
        let root = tempfile::tempdir().unwrap();
        let (public, admin) = site(root.path());
        for path in ["/", "/rss.xml", "/style.css", "/projects/", "/guestbook/"] {
            call(&public, path, None, 200).await;
        }
        call(&public, "/no-such-post/", None, 404).await;
        let page = call(&admin, "/", None, 200).await;
        assert!(page.contains("내부 네트워크") && page.contains("<b>3</b>"));
        absent(&page, &["127.0.0.1"]);
        let db = rusqlite::Connection::open(root.path().join("test.sqlite3")).unwrap();
        let fields: String = db
            .query_row(
                "SELECT group_concat(name) FROM pragma_table_info('region_views')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(fields, "country,city,views");
        // B74. Legacy/default configuration remains aggregate-only.
        assert_eq!(
            db.query_row("SELECT count(*) FROM visit_log", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        let mmdb = Path::new("data/city.mmdb");
        if mmdb.is_file() {
            let store = storage::Store::open(None, Some(mmdb)).unwrap();
            store
                .record(
                    "8.8.8.8".parse().unwrap(),
                    Some(storage::Visit {
                        path: "/".into(),
                        title: String::new(),
                        post_id: None,
                        activity: activity::Activity::PageView,
                        private: false,
                        source: "missing",
                        client: Default::default(),
                        referrer: None,
                    }),
                )
                .unwrap();
            let regions = store.regions().unwrap();
            assert_ne!(regions[0].country, "미확인");
            assert_ne!(regions[0].city, "미확인");
        }
    }

    // B13
    #[tokio::test]
    async fn section_navigation() {
        let root = tempfile::tempdir().unwrap();
        for i in 1..=4 {
            write(
                root.path(),
                &format!("note{i}.md"),
                &format!("title: Note{i}\nvisibility: public\ndate: 2026-01-0{i}\ntags: [Rust]"),
                "body",
            );
        }
        write(
            root.path(),
            "projects/tool.md",
            "title: Tool\nvisibility: public",
            "project",
        );
        write(
            root.path(),
            "secret.md",
            &format!(
                "title: Protected\nvisibility: public\npassword_hash: {}",
                hash()
            ),
            "text",
        );
        let (public, _) = site(root.path());
        for (path, current) in [
            ("/", "홈"),
            ("/blog/", "블로그"),
            ("/blog/?tag=Rust", "블로그"),
            ("/blog/note1/", "블로그"),
            ("/blog/secret/", "블로그"),
            ("/projects/", "프로젝트"),
            ("/projects/tool/", "프로젝트"),
            ("/guestbook/", "방명록"),
        ] {
            let page = call(&public, path, None, 200).await;
            let nav = page
                .split_once("<nav class=\"site-links\"")
                .unwrap()
                .1
                .split_once("</nav>")
                .unwrap()
                .0;
            assert_eq!(nav.matches("<a ").count(), 4);
            assert!(nav.contains(&format!("aria-current=\"page\">{current}</a>")));
            assert_eq!(page.contains("<aside>"), current == "블로그", "{path}");
            if current == "블로그" {
                let (sidebar, rest) = page.split_once("</aside>").unwrap();
                let (_, after_tags) = sidebar.split_once("class=\"tag-list\"").unwrap();
                assert!(after_tags.contains("href=\"/rss.xml\" class=\"rss\""));
                absent(rest, &["선택 해제", "class=\"rss\""]);
            }
            assert_eq!(
                page.contains("카테고리와 태그"),
                current == "블로그",
                "{path}"
            );
            if path == "/" {
                assert_eq!(page.matches("class=\"post-link\"").count(), 3);
                assert!(page.contains("Note4") && !page.contains("Note1"));
            } else if path == "/blog/" {
                assert_eq!(page.matches("class=\"post-link\"").count(), 5);
            }
        }
        let old = Request::get("/?tag=C%2B%2B").body(Body::empty()).unwrap();
        let redirect = public.oneshot(old).await.unwrap();
        assert_eq!(redirect.status(), 308);
        assert_eq!(redirect.headers()[header::LOCATION], "/blog/?tag=C%2B%2B");
    }

    // B12
    #[tokio::test]
    async fn project_visibility() {
        let root = tempfile::tempdir().unwrap();
        let (public, _) = site(root.path());
        write(
            root.path(),
            "projects/tool.md",
            "title: MyTool\nvisibility: public\ntags: [ToolTag]",
            "**MyDescription**",
        );
        write(
            root.path(),
            "projects/hide.md",
            "title: MyHidden\nvisibility: private",
            "Invisible",
        );
        write(
            root.path(),
            "projects/lock.md",
            &format!(
                "title: MyLocked\nvisibility: public\npassword_hash: {}",
                hash()
            ),
            "LockedText",
        );
        let page = call(&public, "/projects/", None, 200).await;
        assert!(
            page.contains("MyTool")
                && page.contains("<strong>MyDescription</strong>")
                && page.contains("MyLocked")
        );
        absent(&page, &["MyHidden", "Invisible", "LockedText", hash()]);
        for path in ["/", "/blog/", "/rss.xml"] {
            absent(
                &call(&public, path, None, 200).await,
                &["MyTool", "ToolTag", "MyLocked", "MyHidden"],
            );
        }
        assert!(
            call(&public, "/projects/hide/", None, 200)
                .await
                .contains("Invisible")
        );
        call(
            &public,
            "/comments/projects/tool/",
            Some("name=a&message=test"),
            404,
        )
        .await;
        let read = call(&public, "/projects/lock/", Some("password=P@ssw0rd"), 200).await;
        assert!(read.contains("LockedText"));
    }
}

// B73. Snapshots use exactly the same access check as the document, including direct links.
#[tokio::test]
async fn b73_wayback_download_is_scoped_to_the_article() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let (dir, router) = fixture();
    let html = b"<!-- INN Wayback v3 -->\n<html>offline copy</html>";
    let data = STANDARD.encode(html);
    let link = "[download](./snapshot.html) [repeat](./snapshot.html) [bad](data:application/octet-stream;base64,QQ==)";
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
            &["B73-hidden", "B73-draft", &data],
        );
    }
    absent(
        &request(&router, locked, Some("wrong"), 403).await,
        &[&data],
    );
    for (route, pw) in [(hidden, None), (locked, Some("P@ssw0rd"))] {
        let page = request(&router, route, pw, 200).await;
        assert!(page.contains("download=\"snapshot.html\""));
        assert_eq!(page.matches(&data).count(), 1);
        absent(&page, &["<html>offline", "base64,QQ=="]);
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
        &["download=\"snapshot.html\""],
    );
}

// B181. Only an authorized archive page issues the image cookie. The HTML stays a download.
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
    assert!(article.contains(original) && article.contains(&data));
    let url = image_url(&article);
    image_bytes(&router, url, "", 404).await;
    assert_eq!(image_bytes(&router, url, &cookie, 200).await, image);
    save(&format!("visibility: public\npassword_hash: {}", hash()));
    for (password, code) in [(None, 200), (Some("wrong"), 403)] {
        absent(
            &request(&router, route, password, code).await,
            &[original, &data, "web-first.png"],
        );
    }
    let (article, ticket) = image_page(&router, route, Some("P@ssw0rd")).await;
    assert!(article.contains(original) && article.contains(&data));
    let protected = image_url(&article);
    assert_eq!(image_bytes(&router, protected, &ticket, 200).await, image);
    save("visibility: draft");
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
    assert!(public.contains(original) && public.contains(&data));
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
    use base64::{Engine, engine::general_purpose::STANDARD};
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
                &[url, snapshot::Snapshot::PREFIX],
            );
        }
        request(&router, "/blog/large/snapshot.html", None, 404).await;
        let req = Request::get(url).body(Body::empty()).unwrap();
        let res = router.oneshot(req).await.unwrap();
        assert_eq!(res.status(), 200);
        assert_eq!(res.headers()["x-robots-tag"], "noindex, nofollow");
        assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-store");
        let mut stream = res.into_body().into_data_stream();
        let mut page = Vec::new();
        while let Some(chunk) = stream.try_next().await.unwrap() {
            assert!(chunk.len() <= 64 * 1024);
            page.extend_from_slice(&chunk);
        }
        let page = String::from_utf8(page).unwrap();
        assert_eq!(page.contains("/_reload.js"), hot_reload);
        assert_eq!(page.matches("download=\"snapshot.html\"").count(), 1);
        let encoded = page
            .split_once(snapshot::Snapshot::PREFIX)
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap();
        assert!(STANDARD.decode(encoded).unwrap() == original);
    }
}

// B84. Each public project must keep its own file even if a theme sorts projects differently.
#[tokio::test]
async fn b84_project_snapshots_follow_their_own_links() {
    use base64::{Engine, engine::general_purpose::STANDARD};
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
        expected.push(format!(
            "{name}=<p><a download=\"snapshot.html\" href=\"{}{}\"",
            snapshot::Snapshot::PREFIX,
            STANDARD.encode(raw)
        ));
    }
    let router = app(dir.path(), theme.path());
    let page = request(&router, "/projects/", None, 200).await;
    for link in expected {
        assert!(page.contains(&link));
    }
}

// B94. Project identity survives renames, not transitions to private or draft.
#[tokio::test]
async fn b94_project_revalidation() {
    let (dir, router) = fixture();
    let root = dir.path();
    let original = "![image](demo.v2.assets/file.png)";
    write(
        root,
        "projects/demo.v2.md",
        "title: Test\nvisibility: public",
        original,
    );
    let folder = root.join("projects/demo.v2.assets");
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join("file.png");
    fs::write(&file, b"one").unwrap();
    let page = request(&router, "/projects/demo.v2/", None, 200).await;
    let url = image_url(&page);
    let stored = fs::read_to_string(root.join("projects/demo.v2.md")).unwrap();
    assert!(stored.starts_with("---\r\nid: ") && stored.ends_with(original));
    let get = |tag: &str| {
        router.clone().oneshot(
            Request::builder()
                .uri(url)
                .header(header::IF_NONE_MATCH, tag)
                .body(Body::empty())
                .unwrap(),
        )
    };
    let initial = get("\"other\"").await.unwrap();
    assert_eq!(initial.status(), 200);
    let etag = initial.headers()[header::ETAG].clone();
    let tag = etag.to_str().unwrap();
    assert_eq!(
        to_bytes(initial.into_body(), 100).await.unwrap().as_ref(),
        b"one"
    );
    let cached = get(&format!("\"other\", {tag}")).await.unwrap();
    assert_eq!(cached.status(), 304);
    assert_eq!(cached.headers()[header::ETAG], tag);
    assert!(to_bytes(cached.into_body(), 0).await.unwrap().is_empty());
    fs::write(&file, b"second").unwrap();
    let changed = get(tag).await.unwrap();
    assert_eq!(changed.status(), 200);
    assert_ne!(changed.headers()[header::ETAG], tag);
    assert_eq!(
        to_bytes(changed.into_body(), 100).await.unwrap().as_ref(),
        b"second"
    );
    let renamed = stored.replace("demo.v2.assets", "new.assets");
    fs::rename(folder, root.join("projects/new.assets")).unwrap();
    fs::remove_file(root.join("projects/demo.v2.md")).unwrap();
    let path = root.join("projects/new.md");
    fs::write(&path, &renamed).unwrap();
    let page = request(&router, "/projects/new/", None, 200).await;
    assert_eq!(image_url(&page), url);
    fs::write(&path, renamed.replace("public", "private")).unwrap();
    let denied = get("*").await.unwrap();
    assert_eq!(denied.status(), 404);
    assert!(!denied.headers().contains_key(header::ETAG));
    assert_eq!(denied.headers()[header::CACHE_CONTROL], "private, no-store");
    fs::write(&path, renamed.replace("public", "draft")).unwrap();
    request(&router, "/projects/new/", None, 404).await;
    fs::write(root.join("copy.md"), &renamed).unwrap();
    assert!(posts::Catalog::check(root, false, &Default::default()).is_err());
}

// B96. File transport and nested templates, with the default World feature off.
#[tokio::test]
async fn b96_theme_assets() {
    use std::io::Read;
    let site = tempfile::tempdir().unwrap();
    let theme = copy_theme();
    let root = theme.path();
    fs::create_dir_all(root.join("assets/ui")).unwrap();
    fs::create_dir_all(root.join("templates/layout")).unwrap();
    fs::write(
        root.join("templates/home.html"),
        "{% include 'layout/banner.html' %}",
    )
    .unwrap();
    fs::write(
        root.join("templates/layout/banner.html"),
        "{{ options.name }} {{ world.enabled }}",
    )
    .unwrap();
    fs::write(root.join("theme.toml"), "[options]\nname='Custom'").unwrap();
    let text = "export const answer=42;\n".to_owned() + "//" + &"x".repeat(800);
    fs::write(root.join("assets/ui/main.mjs"), &text).unwrap();
    fs::write(root.join("assets/ui/room.glb"), [1, 2, 3]).unwrap();
    for name in [
        "assets/.hidden.js",
        "assets/secret.toml",
        "assets/private.html",
        "secret.js",
    ] {
        fs::write(root.join(name), "do not send").unwrap();
    }
    let router = app(site.path(), root);
    assert_eq!(request(&router, "/", None, 200).await, "Custom False");
    for name in [
        "/_world/main",
        "/_world/client.js",
        "/assets/.hidden.js",
        "/assets/secret.toml",
        "/assets/private.html",
        "/assets/%2e%2e/secret.js",
        "/assets/ui%5c..%5csecret.js",
        "/templates/layout/banner.html",
    ] {
        absent(&request(&router, name, None, 404).await, &["do not send"]);
    }
    let get = |name: &str, enc: &str, tag: &str| {
        router.clone().oneshot(
            Request::builder()
                .uri(name)
                .header(header::ACCEPT_ENCODING, enc)
                .header(header::IF_NONE_MATCH, tag)
                .body(Body::empty())
                .unwrap(),
        )
    };
    let src = "/assets/ui/main.mjs";
    let res = get(src, "gzip", "").await.unwrap();
    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()[header::CONTENT_ENCODING], "gzip");
    assert_eq!(res.headers()[header::VARY], "Accept-Encoding");
    let tag = res.headers()[header::ETAG].clone();
    let bytes = to_bytes(res.into_body(), 5000).await.unwrap();
    let mut decoded = String::new();
    flate2::read::GzDecoder::new(&bytes[..])
        .read_to_string(&mut decoded)
        .unwrap();
    assert_eq!(decoded, text);
    let cached = get(src, "gzip", tag.to_str().unwrap()).await.unwrap();
    assert_eq!(cached.status(), 304);
    assert!(to_bytes(cached.into_body(), 0).await.unwrap().is_empty());
    let plain = get(src, "gzip;q=0", "").await.unwrap();
    assert!(!plain.headers().contains_key(header::CONTENT_ENCODING));
    let binary = get("/assets/ui/room.glb", "gzip", "").await.unwrap();
    assert_eq!(binary.headers()[header::CONTENT_TYPE], "model/gltf-binary");
    assert_eq!(
        to_bytes(binary.into_body(), 3).await.unwrap().as_ref(),
        [1, 2, 3]
    );
}

// B99, B102. Test both sample homes with the same set of publication states.
#[tokio::test]
async fn b99_courtyard() {
    check_world_blog("examples/world/config.toml", "garden.js", "garden").await;
}

#[tokio::test]
async fn b102_sidewalk() {
    check_world_blog("examples/sidewalk/config.toml", "join.js", "town").await;

    // Without the World service the same theme must still render the blog.
    let mut cfg = Config::load("examples/sidewalk/config.toml").unwrap();
    let dir = tempfile::tempdir().unwrap();
    cfg.content_dir = dir.path().join("content");
    cfg.database = Some(dir.path().join("test.db"));
    cfg.hot_reload = false;
    cfg.world = Default::default();
    write(
        &cfg.content_dir,
        "first.md",
        "title: FirstPost\nvisibility: public",
        "Body",
    );
    let theme = theme::Theme::load(Path::new("themes/sidewalk")).unwrap();
    let app = web::routers(cfg, theme).unwrap().0;
    let home = request(&app, "/", None, 200).await;
    assert!(home.contains("FirstPost") && home.contains("dongkim.dev"));
    absent(
        &home,
        &[
            "/assets/town.js",
            "/assets/join.js",
            "town-join",
            "town.css",
            "hud.css",
            "/assets/survival/",
            "field-guide",
            "chat-input",
            "<canvas",
        ],
    );
}

async fn check_world_blog(path: &str, script: &str, room: &str) {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = Config::load(path).unwrap();
    cfg.content_dir = dir.path().join("content");
    cfg.database = Some(dir.path().join("example.db"));
    cfg.hot_reload = false;
    for (name, scope) in [
        ("visible", "public"),
        ("secret", "private"),
        ("unfinished", "draft"),
    ] {
        write(
            &cfg.content_dir,
            &format!("{name}.md"),
            &format!("title: {name}\nvisibility: {scope}"),
            "example",
        );
    }
    write(
        &cfg.content_dir,
        "locked.md",
        &format!(
            "title: Locked\nvisibility: public\npassword_hash: {}",
            hash()
        ),
        "onlyafterpassword",
    );
    let theme = theme::Theme::load(&Path::new("themes").join(&cfg.theme)).unwrap();
    let guestbook = cfg.features.guestbook;
    let (app, _) = web::routers(cfg, theme).unwrap();
    let home = request(&app, "/", None, 200).await;
    assert!(home.contains(script) && home.contains("visible"));
    assert!(home.contains(&format!(r#"data-room="{room}""#)));
    // B103–B144. A disabled town and article routes carry no game UI or scripts.
    if room == "town" {
        // B149. A button precedes the inert game layout. No eager game script.
        let (lobby, layout) = home.split_once(r#"<template id="town-layout">"#).unwrap();
        assert!(lobby.contains("서버 접속") && lobby.contains("town-join"));
        absent(
            lobby,
            &["/assets/town.js", "/_world/", "town.css", "<canvas"],
        );
        assert!(layout.contains("/assets/survival/game.css"));
        assert!(home.contains("/assets/survival/health.css"));
        for id in [
            "interact",
            "speed",
            "town-map",
            "locator",
            "chat-input",
            "voices",
            "air",
            "sky",
            "game-time",
            "conditions",
            "intensity",
            "scavenge",
            "belt",
            "strike",
            "shove",
            "pack-toggle",
            "health-toggle",
            "infection-phase",
            "injuries",
            "vaccine",
            "dress",
            "field-guide",
            "vitals",
            "aid-route",
            "respawn",
            "game-audio",
            "objective",
            "find-radio",
            "sneak",
            "horn",
            "rally",
            "move-stick",
        ] {
            assert!(home.contains(&format!(r#"id="{id}""#)));
        }
    }
    for path in ["/blog/", "/blog/visible/", "/projects/"]
        .into_iter()
        .chain(guestbook.then_some("/guestbook/"))
    {
        absent(
            &request(&app, path, None, 200).await,
            &[
                script,
                "/_world/client.js",
                "/assets/survival/",
                "/assets/shadows.js",
                "field-guide",
            ],
        );
    }
    assert!(home.contains(r#"data-protocol="innk.world.v2""#));
    for path in ["/", "/blog/", "/rss.xml"] {
        absent(
            &request(&app, path, None, 200).await,
            &["secret", "unfinished", "onlyafterpassword"],
        );
    }
    assert!(
        request(&app, "/blog/secret/", None, 200)
            .await
            .contains("example")
    );
    request(&app, "/blog/unfinished/", None, 404).await;
    absent(
        &request(&app, "/blog/locked/", None, 200).await,
        &["onlyafterpassword"],
    );
    assert!(
        request(&app, "/blog/locked/", Some("P@ssw0rd"), 200)
            .await
            .contains("onlyafterpassword")
    );
    absent(
        &request(&app, "/blog/locked/", Some("wrong"), 403).await,
        &["onlyafterpassword"],
    );
    // B101. Only the shared browser codec is served, never the schema file or server code.
    let client = request(&app, "/_world/client.js", None, 200).await;
    assert!(client.contains("class WorldCodec"));
    absent(&client, &["onlyafterpassword", "flower", "goalX"]);
    for url in [
        "/server/world.lua",
        "/server/wounds.lua",
        "/server/breach.lua",
        "/assets/world.lua",
        "/theme.toml",
        "/world.toml",
    ] {
        request(&app, url, None, 404).await;
    }
}
