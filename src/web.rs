//! [B01–B42](../docs/features.md)
mod opener;
mod sharing;
use crate::activity::Activity;
use axum::{
    Form, Router,
    extract::{ConnectInfo, DefaultBodyLimit, Path, Query, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post as submit},
};
use minijinja::context;
use serde::Deserialize;
use std::{net::SocketAddr, sync::Arc};
use tokio::sync::Semaphore;

use crate::login::{FileScope, Guest, guest_activity};
use crate::navigation::Filter;
use crate::sections::{BLOG, Layout};
use crate::storage::{GUESTBOOK, LOCKED, Moderation, Outcome, Store, Submission, Visit};
use crate::{
    Config, feed,
    posts::{Catalog, Page},
    reload,
    theme::Theme,
};

struct Blog {
    openings: opener::Openings,
    world: Option<crate::world::World>,
    catalog: Arc<reload::CatalogCache>,
    accounts: Arc<crate::login::Accounts>,
    config: Config,
    theme: reload::Current,
    checks: Arc<Semaphore>,
    store: Arc<Store>,
    spam: crate::spam::Limiter,
    notifications: crate::notifications::Notifications,
}

type App = State<Arc<Blog>>;

impl Blog {
    // B36. 도배 제한은 실제 연결 상대를 기준으로 작성과 수정에만 적용한다.
    fn check_submission(
        &self,
        peer: Option<axum::Extension<ConnectInfo<SocketAddr>>>,
        input: &Submission,
    ) -> Option<Response> {
        if !input.writes_text() {
            return None;
        }
        if !input.website.is_empty() {
            return Some(StatusCode::BAD_REQUEST.into_response());
        }
        if let Some(axum::Extension(ConnectInfo(addr))) = peer
            && !self.spam.allow(addr.ip())
        {
            return Some(
                (
                    StatusCode::TOO_MANY_REQUESTS,
                    [(header::RETRY_AFTER, "60")],
                    "짧은 시간에 여러 번 작성했습니다. 1분 뒤에 다시 시도해 주세요.",
                )
                    .into_response(),
            );
        }
        None
    }

    fn theme(&self) -> Arc<Theme> {
        self.theme.borrow().theme.clone()
    }

    // B38. 테마에 전체 통계나 비공개 글의 경로를 전달하지 않는다.
    fn list_views<'a>(
        &self,
        catalog: &'a Catalog,
    ) -> anyhow::Result<std::collections::BTreeMap<&'a str, i64>> {
        if !self.config.features.visits {
            return Ok(Default::default());
        }
        Ok(catalog.public_views(&self.store.post_counts()?))
    }

    // B34, B35. 주소는 서버 설정으로 만들고 공개할 수 있는 값만 테마로 보낸다.
    fn meta(
        &self,
        path: &str,
        title: &str,
        description: &str,
        image: Option<&str>,
    ) -> minijinja::Value {
        let base = &self.config.base_url;
        let description = if description.is_empty() {
            title
        } else {
            description
        };
        context! { title, description, url => format!("{base}{path}"), image, fallback => format!("{base}/share.png") }
    }
}

pub fn routers(config: Config, theme: Theme) -> anyhow::Result<(Router, Router)> {
    let accounts = crate::login::Accounts::new(&config.base_url, &config.sections.blog().url);
    routers_with_accounts(config, theme, accounts)
}

pub(crate) fn routers_with_accounts(
    mut config: Config,
    mut theme: Theme,
    accounts: Arc<crate::login::Accounts>,
) -> anyhow::Result<(Router, Router)> {
    let features = config.features;
    let notifications = crate::notifications::Notifications::open(&config)?;
    theme.set_features(features);
    theme.set_sections(&config.sections);
    let geoip = config.geoip_db.as_deref().filter(|_| features.visits);
    let catalog = Arc::new(reload::CatalogCache::for_site(
        &config.base_url,
        &config.sections,
    )?);
    let initial = catalog.current(&config.content_dir)?;
    let store = Arc::new(Store::open(config.database.as_deref(), geoip)?);
    store.migrate_comments(initial.legacy_topics())?;
    let has_geoip = geoip.is_some();
    let world = crate::world::World::start(&mut config, &theme.dir, &store)?;
    theme.set_world(&config.world);
    let theme = reload::start(&config, theme, Arc::clone(&catalog))?;
    if config.visit_map_auto && config.records_visits() && has_geoip {
        crate::visit_map::start(&store);
    }
    let blog = Arc::new(Blog {
        openings: opener::Openings::default(),
        notifications,
        world,
        catalog,
        accounts,
        store,
        config,
        theme,
        checks: Arc::new(Semaphore::new(2)),
        spam: crate::spam::Limiter::default(),
    });
    // B152. Attach collection to the actual page handlers. Static files,
    // game traffic, share redemption and the INN redirect skip this middleware.
    let mut public = Router::new()
        .route("/", get(home))
        .route(&blog.config.sections.blog().url, get(index))
        .route("/{*path}", get(post).post(unlock));
    // B156. Register the configured roots before applying the normal visit middleware.
    for section in blog.config.sections.all().iter().filter(|s| s.id != BLOG) {
        public = public.route(&section.url, get(collection));
    }
    if features.guestbook {
        public = public.route(GUESTBOOK, get(guestbook).post(sign));
    }
    public = public
        .route_layer(middleware::from_fn_with_state(blog.clone(), count_view))
        .route("/_inn/open/{ticket}", get(opener::activate))
        .route("/rss.xml", get(rss))
        .route("/robots.txt", get(robots))
        .route("/sitemap.xml", get(sitemap))
        .route("/assets/{*name}", get(asset))
        .route("/style.css", get(css))
        .route("/article.js", get(article_js))
        .route("/share.png", get(share_image))
        .route("/favicon.svg", get(favicon))
        .route("/images/{key}/{*name}", get(image))
        .route(crate::snapshot::ROUTE, get(snapshot));
    if blog.world.is_some() {
        public = public
            .route("/_world/{room}", get(world_socket))
            .route("/_world/client.js", get(crate::world::client));
    }
    if features.comments {
        public = public.route("/comments/{*path}", submit(comment));
    }
    // B82. Do not include link redemption in public visit history.
    let mut public = public.merge(sharing::public()).with_state(blog.clone());
    if features.comments || features.guestbook {
        public = public
            .layer(middleware::from_fn_with_state(
                blog.accounts.clone(),
                guest_activity,
            ))
            .merge(blog.accounts.routes());
    }
    public = public
        .layer(DefaultBodyLimit::max(16384))
        .layer(middleware::from_fn(headers))
        .layer(middleware::from_fn_with_state(blog.clone(), theme_policy));
    if blog.config.hot_reload {
        public = reload::attach(public, blog.theme.clone());
    }
    // 이 라우터는 main에서 별도의 루프백 리스너에만 연결한다.
    let management = Router::new()
        .merge(sharing::management())
        .route("/", get(dashboard))
        .route("/community.json", get(community))
        .route("/notifications/{request}", submit(notification_settings))
        .route("/open-page/{request}", submit(opener::issue))
        .route(
            "/manage.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("manage.css"),
                )
            }),
        )
        .route("/delete/{id}", submit(delete_message))
        .route("/accounts", submit(moderate_account))
        .layer(middleware::from_fn(headers))
        .layer(middleware::from_fn_with_state(blog.clone(), local_only))
        .with_state(blog);
    Ok((public, management))
}

// B96. Extend only the public HTML policy, keeping protected files and admin pages separate.
async fn theme_policy(State(blog): App, req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    if crate::snapshot::is_inline(&res) {
        return res;
    }
    let theme = blog.theme();
    if (theme.asset_policy || blog.world.is_some())
        && res
            .headers()
            .get(header::CONTENT_TYPE)
            .is_some_and(|v| v.as_bytes().starts_with(b"text/html"))
        && let Some(policy) = res.headers_mut().get_mut(header::CONTENT_SECURITY_POLICY)
    {
        let mut extra = String::from("; connect-src 'self'");
        if blog.world.is_some() {
            let origin = blog.config.base_url.replacen("http", "ws", 1);
            extra.push_str(&format!(" {origin}"));
        }
        if theme.asset_policy {
            extra.push_str("; font-src 'self'; media-src 'self'; worker-src 'self'");
        }
        if let Ok(value) =
            HeaderValue::from_str(&format!("{}{extra}", policy.to_str().unwrap_or_default()))
        {
            *policy = value;
        }
    }
    res
}

async fn asset(State(blog): App, Path(name): Path<String>, headers: HeaderMap) -> Response {
    let theme = blog.theme();
    tokio::task::spawn_blocking(move || crate::theme::assets::serve(&theme.dir, &name, &headers))
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| StatusCode::NOT_FOUND.into_response())
}

async fn world_socket(
    State(blog): App,
    Path(room): Path<String>,
    headers: HeaderMap,
    ws: axum::extract::WebSocketUpgrade,
) -> Response {
    match &blog.world {
        Some(world) => world.connect(room, headers, ws),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

pub(crate) async fn headers(req: Request, next: Next) -> Response {
    if req.method() == Method::POST
        && req
            .headers()
            .get("sec-fetch-site")
            .is_some_and(|v| v != "same-origin" && v != "none")
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let share = req.uri().path().starts_with("/_share/");
    let mut response = next.run(req).await;
    let snapshot = crate::snapshot::is_inline(&response);
    let headers = response.headers_mut();
    if share {
        headers.insert(
            "x-robots-tag",
            HeaderValue::from_static("noindex, nofollow"),
        );
    }
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("private, no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    // B188. Keep the offline-only sandbox set by Snapshot::response.
    if snapshot {
        return response;
    }
    let policy = if headers
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v == "image/svg+xml")
    {
        "default-src 'none'; style-src 'unsafe-inline'; sandbox; frame-ancestors 'none'"
    } else {
        "default-src 'none'; style-src 'self'; script-src 'self'; img-src 'self' data: https:; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
    };
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(policy),
    );
    response
}

// B40. 한 요청 안에서는 동일한 목록으로 공개 여부와 본문을 결정한다.
async fn with_posts(
    blog: Arc<Blog>,
    handler: impl FnOnce(&Blog, &Arc<Catalog>) -> anyhow::Result<Response> + Send + 'static,
) -> Response {
    let result = tokio::task::spawn_blocking(move || {
        let catalog = blog.catalog.current(&blog.config.content_dir)?;
        handler(&blog, &catalog)
    })
    .await;
    match result {
        Ok(Ok(response)) => response,
        error => {
            eprintln!("블로그 처리 오류: {error:?}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

// B13. 이전 필터 북마크에서도 블로그 메뉴가 열리도록 쿼리를 유지한다.
async fn home(
    State(blog): App,
    headers: HeaderMap,
    uri: Uri,
    Query(filter): Query<Filter>,
) -> Response {
    if filter.is_active() {
        return Redirect::permanent(&format!(
            "{}?{}",
            blog.config.sections.blog().url,
            uri.query().unwrap_or_default()
        ))
        .into_response();
    }
    with_posts(blog, move |blog, posts| {
        let theme = blog.theme();
        // B164. Only themes that request a collection pay for its summaries.
        let catalog = Arc::clone(posts);
        // B166. Filtering is opt-in. The template owns the section, count and fallback.
        let collection_preview = minijinja::Value::from_function(
            move |id: &str, limit: Option<usize>, options: minijinja::value::Kwargs| {
                let pins = options.get::<Option<bool>>("pinned")?.unwrap_or(false);
                options.assert_all_used()?;
                Ok::<_, minijinja::Error>(catalog.collection_preview(id, limit.unwrap_or(usize::MAX), pins))
            },
        );
        let page = theme.render(
            "home.html",
            context! {
                site_title => blog.config.site_title, section => "home", posts => posts.entries(), collection_preview,
                menu => theme.folder_navigation.then(|| posts.menu()),
                shared_pages => blog.shared_pages(posts, &headers)?,
                view_counts => blog.list_views(posts)?,
                seo => blog.meta("/", &blog.config.site_title, &format!("{}의 최신 글", blog.config.site_title), None)
            },
        )?;
        Ok(Html(page).into_response())
    })
    .await
}

async fn index(State(blog): App, headers: HeaderMap, Query(mut filter): Query<Filter>) -> Response {
    // B26. 빈 검색은 원래 목록으로, 유효한 범위의 검색 결과가 없으면 200으로 응답한다.
    filter.q = filter.q.trim().to_owned();
    if filter.q.chars().count() > 100 {
        return (StatusCode::BAD_REQUEST, "검색어는 100자 이내로 입력하세요.").into_response();
    }
    with_posts(blog, move |blog, posts| {
        // B26, B29, B40. 분류, 검색 결과와 페이지 범위를 같은 목록에서 구한다.
        let theme = blog.theme();
        filter.resolve_folder(posts, theme.folder_navigation);
        let Some(Page { entries, heading, pagination, excerpts }) = posts.page(&filter, theme.posts_per_page) else {
            return Ok(StatusCode::NOT_FOUND.into_response());
        };
        let menu = posts.menu();
        let scope_url = filter.scope_url(posts.blog_url());
        let seo = filter.q.is_empty().then(|| {
            let title = if heading.is_empty() { &blog.config.sections.blog().label } else { &heading };
            blog.meta(&filter.canonical_path(posts.blog_url()), title, &format!("{} · {title} 글 목록", blog.config.site_title), None)
        });
        let page = theme.render(
            "index.html",
            context! {
                site_title => blog.config.site_title, section => BLOG, current_section => blog.config.sections.blog(),
                posts => entries, menu, filter, heading, excerpts, scope_url, pagination, seo,
                shared_pages => blog.shared_pages(posts, &headers)?,
                view_counts => blog.list_views(posts)?
            },
        )?;
        Ok(Html(page).into_response())
    })
    .await
}

// B34. 목록 페이지 크기와 관계없이 현재 공개되어 있는 일반 글만 수집한다.
async fn robots(State(blog): App) -> String {
    format!(
        "User-agent: *\nAllow: /\nSitemap: {}/sitemap.xml\n",
        blog.config.base_url
    )
}

async fn sitemap(State(blog): App) -> Response {
    with_posts(blog, |blog, posts| {
        let mut xml = String::from(r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">"#);
        let mut add = |path: &str| -> std::fmt::Result {
            xml.push_str("<url><loc>");
            comrak::html::escape(&mut xml, &blog.config.base_url)?;
            comrak::html::escape(&mut xml, path)?;
            xml.push_str("</loc></url>");
            Ok(())
        };
        add("/")?;
        for section in blog.config.sections.all() {
            if section.menu && (section.id == BLOG || section.layout != Layout::Blog) { add(&section.url)?; }
        }
        if blog.config.features.guestbook { add(GUESTBOOK)?; }
        for entry in posts.entries() {
            if !entry.protected { add(&entry.url)?; }
        }
        for section in blog.config.sections.collections() {
            for post in posts.collection(&section.id) {
                if !post.entry.protected { add(&post.entry.url)?; }
            }
        }
        xml.push_str("</urlset>");
        Ok(([(header::CONTENT_TYPE, "application/xml; charset=utf-8")], xml).into_response())
    }).await
}

async fn rss(State(blog): App) -> Response {
    with_posts(blog, |blog, posts| {
        let xml = feed::rss(
            &blog.config.site_title,
            &blog.config.base_url,
            &posts.entries(),
        )?;
        Ok((
            [(header::CONTENT_TYPE, "application/rss+xml; charset=utf-8")],
            xml,
        )
            .into_response())
    })
    .await
}

async fn css(State(blog): App) -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        blog.theme().css.clone(),
    )
}

async fn article_js(State(blog): App) -> Response {
    match &blog.theme().article_js {
        Some(bytes) => (
            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
            bytes.clone(),
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn share_image(State(blog): App) -> Response {
    match &blog.theme().share_image {
        Some(bytes) => ([(header::CONTENT_TYPE, "image/png")], bytes.clone()).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn favicon(State(blog): App) -> Response {
    match &blog.theme().favicon {
        Some(bytes) => ([(header::CONTENT_TYPE, "image/svg+xml")], bytes.clone()).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

// B87. A normal image request never increments views or opens the whole article.
async fn image(
    State(blog): App,
    Path((key, name)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    attachment(
        blog,
        key,
        headers,
        FileScope::Images,
        move |post, root, public| post.image(&name)?.response(root, public),
    )
    .await
}

// B188. Captures have a dedicated URL. No request parameter is used as a file path.
async fn snapshot(State(blog): App, Path(key): Path<String>, headers: HeaderMap) -> Response {
    attachment(blog, key, headers, FileScope::Snapshot, |post, root, _| {
        Some(post.snapshot(root)?.response())
    })
    .await
}

// B87, B94, B188. Resolve the current owner and access before opening any attachment.
async fn attachment(
    blog: Arc<Blog>,
    key: String,
    headers: HeaderMap,
    scope: FileScope,
    open: impl FnOnce(&crate::posts::Post, &std::path::Path, Option<&HeaderMap>) -> Option<Response>
    + Send
    + 'static,
) -> Response {
    tokio::task::spawn_blocking(move || {
        let root = &blog.config.content_dir;
        let catalog = blog.catalog.for_image(root, &key)?;
        let (post, private) = catalog.image_owner(&key)?;
        if !private && !post.entry.protected {
            return open(post, root, Some(&headers));
        }
        if let Some(ticket) = blog.accounts.file_ticket(&headers, &post.images, scope) {
            let mut response = open(post, root, None)?;
            return blog
                .accounts
                .renew_file(&mut response, &post.images, scope, ticket)
                .then_some(response);
        }
        if private
            || !blog
                .shared_pages(&catalog, &headers)
                .ok()?
                .contains_key(post.entry.url.as_str())
        {
            return None;
        }
        open(post, root, None)
    })
    .await
    .ok()
    .flatten()
    .unwrap_or_else(|| StatusCode::NOT_FOUND.into_response())
}

async fn post(
    State(blog): App,
    Path(path): Path<String>,
    headers: HeaderMap,
    method: Method,
) -> Response {
    article(blog, path, None, None, headers, method == Method::GET).await
}

#[derive(Deserialize)]
struct Unlock {
    password: String,
}

async fn unlock(
    State(blog): App,
    Path(path): Path<String>,
    headers: HeaderMap,
    Form(form): Form<Unlock>,
) -> Response {
    article(blog, path, Some(form.password), None, headers, true).await
}

async fn comment(
    State(blog): App,
    Path(path): Path<String>,
    headers: HeaderMap,
    peer: Option<axum::Extension<ConnectInfo<SocketAddr>>>,
    Form(mut input): Form<Submission>,
) -> Response {
    if let Some(error) = blog.check_submission(peer, &input) {
        return error;
    }
    article(
        blog,
        path,
        input.password.take(),
        Some(input),
        headers,
        false,
    )
    .await
}

async fn article(
    blog: Arc<Blog>,
    path: String,
    password: Option<String>,
    submission: Option<Submission>,
    headers: HeaderMap,
    increment: bool,
) -> Response {
    with_posts(blog, move |blog, posts| {
        // B22. 별도 비공개 색인은 직접 요청을 처리하는 이곳에서만 조회한다.
        let unlisted = posts.unlisted(&path);
        let Some(post) = posts.get(&path).or(unlisted) else {
            // B15. 이전 주소의 읽기 요청만 새 주소로 안내한다.
            if password.is_none() && submission.is_none()
                && let Some(post) = posts.legacy_post(&path)
            {
                return Ok(Redirect::permanent(&post.entry.url).into_response());
            }
            return Ok(StatusCode::NOT_FOUND.into_response());
        };
        let comments_enabled = blog.config.features.comments && post.blog_id().is_some();
        if submission.is_some() && !comments_enabled {
            return Ok(StatusCode::NOT_FOUND.into_response());
        }
        if password.is_some() && !post.entry.protected {
            return Ok(StatusCode::METHOD_NOT_ALLOWED.into_response());
        }
        let _permit = if password.is_some() || submission.as_ref().is_some_and(|s| !s.delete_password.is_empty()) {
            let Ok(permit) = blog.checks.try_acquire() else {
                return Ok(StatusCode::TOO_MANY_REQUESTS.into_response());
            };
            Some(permit)
        } else {
            None
        };
        let site_title = &blog.config.site_title;
        let section = &post.entry.section;
        let current_section = blog.config.sections.get(section);
        let menu = (section == BLOG).then(|| posts.menu());
        let filter = Filter::default();
        // B82. A link is a read grant for published protected posts only.
        let granted = if unlisted.is_none() && post.entry.protected && password.is_none() && submission.is_none() {
            Some(blog.shared_pages(posts, &headers)?)
        } else {
            None
        };
        let through_link = granted.as_ref().is_some_and(|pages| pages.contains_key(post.entry.url.as_str()));
        let mut response = if let Some(document) = post.read(
            posts, password.as_deref(), blog.config.post_password_hash.as_deref(), granted.as_ref()
        ) {
            let author = blog.accounts.author(&headers);
            let guest = blog.accounts.guest(&headers);
            let mut new_guest = None;
            // 보호 댓글은 글의 비밀번호를 제거한 뒤에도 공개 댓글로 전환하지 않는다.
            let messages = if let Some(id) = post.blog_id().filter(|_| comments_enabled) {
                let topic = if post.entry.protected {
                    format!("{LOCKED}{id}")
                } else {
                    id.to_string()
                };
                if let Some(input) = submission {
                    let result = blog.store.apply(&topic, &input, author.as_ref(), guest.as_ref())?;
                    new_guest = match write_result(result) {
                        Ok(saved) => saved,
                        Err(error) => return Ok(error.into_response()),
                    };
                    if !post.entry.protected {
                        let anchor = input.parent_id.map_or_else(|| "comments".to_owned(), |id| format!("message-{id}"));
                        let redirect = format!("{}#{anchor}", post.entry.url);
                        return Ok((new_guest.map(axum::Extension), Redirect::to(&redirect)).into_response());
                    }
                }
                // B27. 보호 글은 등록 직후 같은 응답에 새 익명 세션의 삭제 권한을 표시한다.
                blog.store.messages(Some(&topic), author.as_ref(), new_guest.as_ref().or(guest.as_ref()))?
            } else {
                Vec::new()
            };
            let series = posts.series(&post.entry);
            let login = blog.accounts.view(author.as_ref(), new_guest.as_ref().or(guest.as_ref()), &post.entry.url);
            let seo = (unlisted.is_none() && !post.entry.protected).then(|| blog.meta(
                &post.entry.url, &post.entry.title,
                post.description.as_deref().unwrap_or(&document.summary), post.og_image.as_deref().filter(|url| posts.visible_absolute(url))
            ));
            // B38. 조회 수 트랜잭션 전에 댓글 관련 DB 조회를 모두 마친다.
            let blocked = blog.store.is_blocked(author.as_ref())?;
            let render = |view_count: Option<i64>| blog.theme().render(
                "post.html",
                // B56. Neither series navigation nor visibility depends on the template.
                context! {
                    site_title, section, current_section, seo, post => post.entry, body => document.html, toc => document.toc,
                    through_link,
                    series_posts => series.posts, series_previous => series.previous, series_next => series.next,
                    menu, filter, messages, comments_enabled, login, blocked, view_count,
                },
            );
            let page = match post.blog_id().filter(|_| blog.config.features.visits) {
                Some(id) => blog.store.with_post_views(id, increment, render)?,
                None => render(None)?,
            };
            let mut result = (new_guest.map(axum::Extension), Html(page)).into_response();
            if !through_link && (post.entry.protected || unlisted.is_some()) {
                if post.images.files.get().is_some_and(|files| !files.is_empty()) {
                    blog.accounts.grant_file(&mut result, &post.images, FileScope::Images);
                }
                if document.has_snapshot {
                    blog.accounts.grant_file(&mut result, &post.images, FileScope::Snapshot);
                }
            }
            result
        } else {
            let failed = password.is_some() || submission.is_some();
            let status = if failed {
                StatusCode::FORBIDDEN
            } else {
                StatusCode::OK
            };
            let page = blog.theme().render(
                "unlock.html",
                context! {site_title, section, current_section, post => post.entry, failed, menu, filter},
            )?;
            (status, Html(page)).into_response()
        };
        // B152. The rendered result, not a submitted password or a comment,
        // distinguishes a successful read from a rejected attempt.
        if increment && ((blog.config.features.visits && blog.config.records_visits())
            || blog.notifications.enabled() || headers.contains_key(header::COOKIE)) {
            let activity = if response.status() == StatusCode::FORBIDDEN {
                Activity::PasswordFailed
            } else if through_link {
                Activity::SharedRead
            } else if password.is_some() {
                Activity::PasswordRead
            } else if post.entry.protected {
                Activity::ProtectedView
            } else if unlisted.is_some() {
                Activity::PrivateRead
            } else {
                Activity::PublicRead
            };
            response.extensions_mut().insert(Visit {
                path: post.entry.url.clone(),
                title: post.entry.title.clone(),
                post_id: post.id,
                referrer: None,
                activity,
                private: unlisted.is_some(),
                source: "missing",
                client: Default::default(),
            });
        }
        if unlisted.is_some() || post.entry.protected {
            response.headers_mut().insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow"));
        }
        Ok(response)
    })
    .await
}

// B23, B25. 저장한 작성 정보는 응답 내부에서 guest_activity로만 전달한다.
fn write_result(result: Outcome) -> Result<Option<Guest>, (StatusCode, &'static str)> {
    let error = match result {
        Outcome::Saved(guest) => return Ok(guest),
        Outcome::InvalidParent => (
            StatusCode::UNPROCESSABLE_ENTITY,
            "답글을 달 수 없는 댓글입니다. 새로고침 후 원래 댓글을 확인해 주세요.",
        ),
        Outcome::GuestChanged => (
            StatusCode::CONFLICT,
            "익명 작성 시간이 만료되었거나 작성자가 바뀌었습니다. 등록되지 않았습니다. 이전 화면으로 돌아가 내용을 복사한 뒤 새로고침해 주세요.",
        ),
        Outcome::Invalid => (
            StatusCode::UNPROCESSABLE_ENTITY,
            "닉네임은 최대 30자, 내용은 1~1000자로 입력하세요. 삭제 비밀번호에는 공백만 사용할 수 없습니다.",
        ),
        Outcome::Forbidden => (
            StatusCode::FORBIDDEN,
            "작성자 계정 또는 삭제 비밀번호를 확인하세요.",
        ),
        Outcome::Blocked => (
            StatusCode::FORBIDDEN,
            "이 계정은 댓글과 방명록을 작성하거나 수정할 수 없습니다.",
        ),
    };
    Err(error)
}

async fn guestbook(State(blog): App, headers: HeaderMap) -> Response {
    with_posts(blog, move |blog, _| {
        let author = blog.accounts.author(&headers);
        let guest = blog.accounts.guest(&headers);
        let page = blog.theme().render(
            "guestbook.html",
            context! {
                site_title => blog.config.site_title, section => "guestbook",
                seo => blog.meta(GUESTBOOK, "방명록", &format!("{} 방문자 방명록", blog.config.site_title), None),
                login => blog.accounts.view(author.as_ref(), guest.as_ref(), GUESTBOOK),
                blocked => blog.store.is_blocked(author.as_ref())?,
                messages => blog.store.messages(Some(GUESTBOOK), author.as_ref(), guest.as_ref())?
            },
        )?;
        Ok(Html(page).into_response())
    })
    .await
}

async fn sign(
    State(blog): App,
    headers: HeaderMap,
    peer: Option<axum::Extension<ConnectInfo<SocketAddr>>>,
    Form(input): Form<Submission>,
) -> Response {
    if let Some(error) = blog.check_submission(peer, &input) {
        return error;
    }
    with_posts(blog, move |blog, _| {
        let _permit = if !input.delete_password.is_empty() {
            let Ok(permit) = blog.checks.try_acquire() else {
                return Ok(StatusCode::TOO_MANY_REQUESTS.into_response());
            };
            Some(permit)
        } else {
            None
        };
        let result = blog.store.apply(
            GUESTBOOK,
            &input,
            blog.accounts.author(&headers).as_ref(),
            blog.accounts.guest(&headers).as_ref(),
        )?;
        match write_result(result) {
            Ok(guest) => Ok((guest.map(axum::Extension), Redirect::to(GUESTBOOK)).into_response()),
            Err(error) => Ok(error.into_response()),
        }
    })
    .await
}

// B12, B156. Only card layouts need to render Markdown.
// Index pages never receive decrypted bodies, even with a valid share cookie.
async fn collection(State(blog): App, headers: HeaderMap, uri: Uri) -> Response {
    with_posts(blog, move |blog, posts| {
        let Some(current_section) = blog.config.sections.by_url(uri.path()) else {
            return Ok(StatusCode::NOT_FOUND.into_response());
        };
        // B187. A mounted blog folder reuses the public folder listing.
        if current_section.layout == Layout::Blog {
            let folder = current_section
                .url
                .strip_prefix(posts.blog_url())
                .unwrap_or("")
                .trim_matches('/');
            if !posts.has_folder(folder) {
                return Ok(StatusCode::NOT_FOUND.into_response());
            }
            let link = crate::navigation::Label::new(posts.blog_url(), "folder", folder, folder);
            return Ok(Redirect::to(&link.url).into_response());
        }
        let section = &current_section.id;
        let shared_pages = blog.shared_pages(posts, &headers)?;
        let items: Vec<_> = posts
            .collection(section)
            .map(|p| {
                let body = if current_section.layout == Layout::Cards && !p.entry.protected {
                    p.read(posts, None, None, None)
                        .map(|document| document.html)
                } else {
                    None
                };
                context! { entry => p.entry, body }
            })
            .collect();
        let items = minijinja::Value::from_serialize(items);
        let theme = blog.theme();
        let page = theme.render(
            &theme.collection_template(section),
            context! {
                site_title => blog.config.site_title, section, current_section,
                items => items.clone(), projects => items, shared_pages,
                seo => blog.meta(&current_section.url, &current_section.label,
                    &format!("{} · {}", blog.config.site_title, current_section.heading), None)
            },
        )?;
        Ok(Html(page).into_response())
    })
    .await
}

// B152–B155. Reuse the render outcome for log rows and subscriptions.
// Notification-only sites need no ledger write, even when using the IP field.
async fn count_view(State(blog): App, req: Request, next: Next) -> Response {
    let get = req.method() == Method::GET;
    let count = blog.config.features.visits;
    let notify = blog.notifications.enabled();
    let path = req.uri().path();
    if !get && req.method() != Method::POST {
        return next.run(req).await;
    }
    let receipt = blog.openings.receipt(req.headers(), path);
    if !count && !notify && receipt.is_none() {
        return next.run(req).await;
    }
    // B155. Resolve once per request. Statistics and any channel that opted in
    // receive exactly the same address, including the B145 trusted-proxy policy.
    let ip = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .filter(|_| count || (notify && blog.notifications.needs_ip()))
        .map(|c| {
            let peer = c.0.ip().to_canonical();
            match &blog.config.visit_proxy {
                Some(proxy) => proxy.client_ip(peer, req.headers(), &blog.config.base_url),
                None => peer,
            }
        });
    let stats_ip = ip.filter(|_| count);
    let detailed = stats_ip.is_some() && blog.config.records_visits();
    let observe = detailed || notify || receipt.is_some();
    let source = observe.then(|| crate::activity::Referral::capture(req.headers()));
    let agent = req
        .headers()
        .get(header::USER_AGENT)
        .filter(|v| observe && v.as_bytes().len() <= crate::activity::MAX_AGENT_BYTES)
        .cloned();
    let page = (get && observe).then(|| path.to_owned());
    let mut response = next.run(req).await;
    let article = response.extensions_mut().remove::<Visit>();
    // Only a password verified by the article handler can produce this event.
    // Arbitrary 403s (e.g. origin checks, comments) never enter activity logs.
    let failed = !get
        && response.status() == StatusCode::FORBIDDEN
        && article
            .as_ref()
            .is_some_and(|v| v.activity == Activity::PasswordFailed);
    let html = response
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v.as_bytes().starts_with(b"text/html"));
    let accepted = html
        && (failed
            || (response.status() == StatusCode::OK
                && (get
                    || article
                        .as_ref()
                        .is_some_and(|v| v.activity == Activity::PasswordRead))));
    let mut visit = if accepted {
        article.or_else(|| {
            page.map(|path| Visit {
                path,
                title: String::new(),
                post_id: None,
                referrer: None,
                activity: Activity::PageView,
                private: false,
                source: "missing",
                client: Default::default(),
            })
        })
    } else {
        None
    };
    let inn = receipt.is_some_and(|id| {
        blog.openings.finish(
            id,
            visit.as_ref().map(|v| v.activity),
            get,
            blog.config.base_url.starts_with("https://"),
            &mut response,
        )
    });
    if !accepted {
        return response;
    }
    // B159. Do not attach a referring URL to Visit, which is shared with notifications.
    let referrer_url = if let (Some(v), Some(source)) = (&mut visit, source) {
        let mode = if detailed {
            blog.config.visit_referrer
        } else {
            Default::default()
        };
        let (kind, referrer, url) = source.classify(&blog.config.base_url, inn, mode);
        v.source = kind;
        v.referrer = Some(referrer);
        v.client = crate::activity::client(agent.as_ref());
        url
    } else {
        None
    };
    if let Some(ip) = stats_ip
        && (detailed || (get && !failed))
    {
        // B155. Only an already scheduled statistics write can supply GeoIP.
        let recorded = tokio::task::spawn_blocking(move || {
            // B158. Only the detail write gets the bounded header. Notifications
            // still see just the classification in Visit, even on the same request.
            let details = visit.as_ref().filter(|_| detailed);
            let user_agent = details.and_then(|v| {
                blog.config
                    .visit_user_agent
                    .recorded(v.client, agent.as_ref())
            });
            blog.store.record_with_location(
                ip,
                details,
                user_agent,
                referrer_url.as_deref(),
                |place| {
                    if notify && let Some(v) = visit.as_ref() {
                        blog.notifications.record(v, Some(ip), Some(place));
                    }
                },
            )
        })
        .await;
        if !matches!(recorded, Ok(Ok(()))) {
            eprintln!("방문 통계 저장 실패");
        }
    } else if notify && let Some(v) = &visit {
        blog.notifications.record(v, ip, None);
    }
    response
}

async fn local_only(State(blog): App, req: Request, next: Next) -> Response {
    let Some(port) = blog.config.management_port else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let host = format!("127.0.0.1:{port}");
    let origin = format!("http://{host}");
    if req
        .headers()
        .get(header::HOST)
        .is_none_or(|v| v != host.as_str())
        || (req.method() == Method::POST
            && req
                .headers()
                .get(header::ORIGIN)
                .is_none_or(|v| v != origin.as_str()))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    // 브라우저가 같은 출처의 삭제 폼을 제출할 때 Origin을 보낼 수 있도록 한다.
    let mut response = next.run(req).await;
    response.headers_mut().insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("same-origin"),
    );
    response
}

// B151. No credentials, callback URLs or filenames in the loopback request.
async fn notification_settings(State(blog): App, Path(request): Path<uuid::Uuid>) -> Response {
    let site = blog.clone();
    let job =
        tokio::task::spawn_blocking(move || site.notifications.receive(&site.config, request))
            .await;
    let result = match job {
        Ok(Some(Ok(job))) => blog.notifications.finish(job).await,
        Ok(Some(Err(err))) => Err(err),
        Ok(None) => return StatusCode::FORBIDDEN.into_response(),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    match result {
        Ok(report) => axum::Json(report).into_response(),
        Err(err) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            axum::Json(serde_json::json!({"error":err.to_string()})),
        )
            .into_response(),
    }
}

// B93. Both management views use exactly the same rules for protected messages.
fn admin_messages(blog: &Blog, posts: &Catalog) -> anyhow::Result<Vec<minijinja::Value>> {
    let topics: std::collections::HashMap<_, _> = posts.admin_entries().collect();
    let mut messages = Vec::new();
    for message in blog.store.messages(None, None, None)? {
        let (topic, hidden, private) = if message.topic == GUESTBOOK {
            ("방명록", false, false)
        } else {
            let locked = message.topic.strip_prefix(LOCKED);
            match topics.get(locked.unwrap_or(&message.topic)) {
                Some((entry, private)) => (
                    entry.title.as_str(),
                    entry.protected || locked.is_some(),
                    *private,
                ),
                None => ("삭제되었거나 열 수 없는 글", true, false),
            }
        };
        messages.push(context! {
            topic, private, guestbook => message.topic == GUESTBOOK, id => message.id, created => message.created,
            subject => (!hidden).then_some(message.admin_subject.as_deref()).flatten(),
            content => (!hidden).then_some(&message)
        });
    }
    Ok(messages)
}

async fn community(State(blog): App) -> Response {
    with_posts(blog, |blog, posts| {
        let database = blog
            .config
            .database
            .as_ref()
            .map(std::fs::canonicalize)
            .transpose()?;
        Ok(axum::Json(serde_json::json!({
            "database": database,
            "messages": admin_messages(blog, posts)?,
            "accounts": blog.store.accounts()?,
        }))
        .into_response())
    })
    .await
}

async fn dashboard(State(blog): App) -> Response {
    with_posts(blog, |blog, posts| {
        let features = blog.config.features;
        let topics: std::collections::HashMap<_, _> = posts.admin_entries().collect();
        let messages = admin_messages(blog, posts)?;
        let regions = if features.visits {
            blog.store.regions()?
        } else {
            Vec::new()
        };
        let views: i64 = regions.iter().map(|r| r.views).sum();
        let mut post_views = Vec::new();
        if features.visits {
            let counts = blog.store.post_counts()?;
            for (id, (entry, private)) in topics {
                post_views.push((entry, private, counts.get(&id).copied().unwrap_or(0)));
            }
            post_views.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.url.cmp(&b.0.url)));
        }
        let mut env = minijinja::Environment::new();
        env.add_template("management.html", include_str!("management.html"))?;
        let page = env.get_template("management.html")?.render(context! {
            site_title => blog.config.site_title, features, regions, views, post_views, messages, accounts => blog.store.accounts()?,
            visit_details => blog.config.records_visits(),
            geo_enabled => blog.config.geoip_db.is_some()
        })?;
        Ok(Html(page).into_response())
    })
    .await
}

// B24. local_only를 통과한 로컬 관리 라우터에서만 처리한다.
async fn moderate_account(State(blog): App, Form(input): Form<Moderation>) -> Response {
    with_posts(blog, move |blog, _| {
        if !blog.store.moderate(input)? {
            return Ok((
                StatusCode::UNPROCESSABLE_ENTITY,
                "전체 삭제 확인이 필요합니다.",
            )
                .into_response());
        }
        Ok(Redirect::to("/#accounts").into_response())
    })
    .await
}

async fn delete_message(State(blog): App, Path(id): Path<i64>) -> Response {
    with_posts(blog, move |blog, _| {
        blog.store.delete(id)?;
        Ok(Redirect::to("/#messages").into_response())
    })
    .await
}
