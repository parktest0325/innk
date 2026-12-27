//! [B17 로컬 핫리로드](../docs/features.md#b17)
use crate::{
    Config,
    posts::{Catalog, folders},
    theme::Theme,
};
use anyhow::{Result, ensure};
use axum::{
    Router,
    body::Body,
    extract::{Query, Request, State},
    http::{Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use futures_util::{StreamExt, TryStreamExt, stream};
use serde::Deserialize;
use std::{
    collections::HashMap,
    ffi::OsString,
    fs,
    net::SocketAddr,
    path::Path,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, SystemTime},
};
use tokio::sync::watch;
use uuid::Uuid;

pub type Current = watch::Receiver<Snapshot>;

#[derive(Clone, Copy, Deserialize, PartialEq)]
struct Revision {
    page: Uuid,
    style: Uuid,
}

#[derive(Clone)]
pub struct Snapshot {
    pub theme: Arc<Theme>,
    revision: Revision,
}

#[derive(Clone, PartialEq, Hash)]
pub(crate) struct Stamp {
    modified: SystemTime,
    created: Option<SystemTime>,
    len: u64,
    #[cfg(unix)]
    changed: (u64, u64, i64, i64),
}

impl Stamp {
    pub(crate) fn read(meta: &fs::Metadata) -> std::io::Result<Self> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Ok(Self {
            modified: meta.modified()?,
            created: meta.created().ok(),
            len: meta.len(),
            #[cfg(unix)]
            changed: (meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec()),
        })
    }
}

// B17, B40. 파일 변경은 경로와 상태의 일치 여부만 비교한다. 표시 순서는 Catalog가 관리한다.
type Files = HashMap<OsString, Stamp>;

// 콘텐츠와 테마의 templates, assets만 재귀적으로 검사한다. 임시 파일, 숨김 폴더와 심볼릭 링크는 건너뛴다.
fn scan(dir: &Path, content: bool, files: &mut Files, nested: bool) -> Result<()> {
    for item in fs::read_dir(dir)? {
        let item = item?;
        let path = item.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let kind = item.file_type()?;
        // B161/B191. Invalid folder settings must also invalidate the catalog.
        if content {
            if name == folders::FILENAME {
                files.insert(path.into_os_string(), Stamp::read(&item.metadata()?)?);
                continue;
            }
            if !folders::content_entry(name, kind.is_dir()) {
                continue;
            }
        } else if name.starts_with('.') {
            continue;
        }
        if kind.is_dir() && (content || nested || matches!(name, "assets" | "templates")) {
            scan(&path, content, files, true)?;
            continue;
        }
        let tracked = if content {
            name.rsplit_once('.').is_some_and(|(_, extension)| {
                ["md", "png", "jpg", "jpeg", "webp", "gif", "svg"]
                    .iter()
                    .any(|ext| extension.eq_ignore_ascii_case(ext))
            })
        } else {
            nested
                || name.ends_with(".html")
                || matches!(
                    name,
                    "theme.toml" | "style.css" | "article.js" | "share.png" | "favicon.svg"
                )
        };
        if tracked && kind.is_file() {
            let meta = item.metadata()?;
            files.insert(path.into_os_string(), Stamp::read(&meta)?);
        }
    }
    Ok(())
}

fn files(dir: &Path, content: bool) -> Result<Files> {
    let mut files = Files::new();
    scan(dir, content, &mut files, false)?;
    Ok(files)
}

// B40. 요청마다 변경을 확인한다. HTML, 인증 결과와 DB 값은 공유하지 않는다.
#[derive(Default)]
pub struct CatalogCache {
    sections: crate::sections::Sections,
    current: Mutex<Option<(Files, Arc<Catalog>)>>,
    site: Option<url::Url>,
}

impl CatalogCache {
    // B87. A page load already refreshed the catalog. Avoid a full directory
    // walk for each embedded image, but never rely on a stale publication state.
    pub fn for_image(&self, root: &Path, key: &str) -> Option<Arc<Catalog>> {
        let (current, policies) = {
            let lock = self.current.lock().ok()?;
            let (files, catalog) = lock.as_ref()?;
            let (owner, _) = catalog.image_owner(key)?;
            // B162. A parent can become private while the article itself is unchanged.
            let policies = owner
                .source
                .parent()?
                .ancestors()
                .take_while(|dir| dir.starts_with(root))
                .map(|dir| {
                    let path = dir.join(folders::FILENAME);
                    let stamp = files.get(path.as_os_str()).cloned();
                    (path, stamp)
                })
                .collect::<Vec<_>>();
            (Arc::clone(catalog), policies)
        };
        let unchanged = policies
            .iter()
            .all(|(path, expected)| match path.symlink_metadata() {
                Ok(meta) => {
                    meta.is_file()
                        && Stamp::read(&meta).is_ok_and(|stamp| Some(&stamp) == expected.as_ref())
                }
                Err(e) => e.kind() == std::io::ErrorKind::NotFound && expected.is_none(),
            });
        if unchanged && current.image_owner(key)?.0.current_images(root) {
            return Some(current);
        }
        let updated = self.current(root).ok()?;
        updated
            .image_owner(key)?
            .0
            .current_images(root)
            .then_some(updated)
    }

    // B81. The configured site, never the client's Host header, identifies absolute blog links.
    pub fn for_site(base: &str, sections: &crate::sections::Sections) -> Result<Self> {
        Ok(Self {
            sections: sections.clone(),
            site: Some(url::Url::parse(base)?),
            ..Self::default()
        })
    }

    pub fn current(&self, root: &Path) -> Result<Arc<Catalog>> {
        let mut current = self
            .current
            .lock()
            .map_err(|_| anyhow::anyhow!("글 목록 잠금 오류"))?;
        let mut before = files(root, true)?;
        if let Some((known, catalog)) = current.as_ref()
            && *known == before
        {
            return Ok(Arc::clone(catalog));
        }
        // 읽는 동안 파일이 변경되었거나 ID가 발급되면 새 목록으로 다시 확인한다.
        *current = None;
        for _ in 0..3 {
            let catalog = Arc::new(
                Catalog::load_sections(root, &self.sections)?.with_site(self.site.clone()),
            );
            let after = files(root, true)?;
            if before == after {
                *current = Some((after, Arc::clone(&catalog)));
                return Ok(catalog);
            }
            before = after;
        }
        anyhow::bail!("콘텐츠 변경 중. 다음 요청에서 다시 시도합니다")
    }
}

pub fn start(config: &Config, theme: Theme, catalog: Arc<CatalogCache>) -> Result<Current> {
    let (tx, rx) = watch::channel(Snapshot {
        theme: Arc::new(theme),
        revision: Revision {
            page: Uuid::new_v4(),
            style: Uuid::new_v4(),
        },
    });
    if !config.hot_reload {
        return Ok(rx);
    }
    ensure!(
        config
            .listen
            .parse::<SocketAddr>()
            .is_ok_and(|addr| addr.ip().is_loopback()),
        "hot_reload는 로컬 주소에서만 사용할 수 있습니다"
    );
    let dir = rx.borrow().theme.dir.clone();
    let root = config.content_dir.clone();
    let features = config.features;
    let sections = config.sections.clone();
    let world = config.world.clone();
    let theme_files = |dir: &Path, base: Option<&Path>| -> Result<Files> {
        let mut all = files(dir, false)?;
        if let Some(base) = base {
            all.extend(files(base, false)?)
        }
        Ok(all)
    };
    let mut templates = theme_files(&dir, rx.borrow().theme.inherited.as_deref())?;
    let mut failed = None;
    let mut content = files(&root, true)?;
    let css = dir.join("style.css").into_os_string();
    thread::Builder::new()
        .name("innk-reload".into())
        .spawn(move || {
            while !tx.is_closed() {
                thread::sleep(Duration::from_millis(400));
                let (Ok(next), Ok(mut posts)) = (
                    theme_files(&dir, tx.borrow().theme.inherited.as_deref()),
                    files(&root, true),
                ) else {
                    continue;
                };
                let mut snapshot = tx.borrow().clone();
                let mut page = posts != content;
                let mut style = false;
                if page {
                    // 새 글에 발급한 ID 때문에 같은 저장을 두 번 알리지 않는다.
                    if let Err(err) = catalog.current(&root) {
                        eprintln!("콘텐츠 갱신 오류: {err}");
                    }
                    posts = files(&root, true).unwrap_or(posts);
                    content = posts;
                }
                if next != templates && failed.as_ref() != Some(&next) {
                    match Theme::load(&dir) {
                        Ok(mut theme) => {
                            theme.set_features(features);
                            theme.set_sections(&sections);
                            theme.set_world(&world);
                            failed = None;
                            let mut previous = std::mem::replace(&mut templates, next);
                            let mut current = templates.clone();
                            style = previous.remove(&css) != current.remove(&css);
                            page |= previous != current;
                            snapshot.theme = Arc::new(theme);
                        }
                        Err(err) => {
                            failed = Some(next);
                            eprintln!("기존 테마 유지: {err:#}");
                        }
                    }
                }
                if page {
                    snapshot.revision.page = Uuid::new_v4();
                }
                if style {
                    snapshot.revision.style = Uuid::new_v4();
                }
                if page || style {
                    tx.send_replace(snapshot);
                }
            }
        })?;
    Ok(rx)
}

// B17. 여러 탭의 변경 확인이 페이지 이동에 필요한 HTTP 연결을 점유하지 않도록 즉시 응답한다.
async fn change(State(current): State<Current>, Query(seen): Query<Revision>) -> Response {
    let revision = current.borrow().revision;
    if revision == seen {
        return StatusCode::NO_CONTENT.into_response();
    }
    if revision.page != seen.page {
        "page".into_response()
    } else {
        revision.style.to_string().into_response()
    }
}

// GET으로 연 HTML에서만 동작한다. 비밀번호나 댓글 제출 응답은 다시 전송하지 않는다.
async fn inject(State(current): State<Current>, req: Request, next: Next) -> Response {
    let get = req.method() == Method::GET && !req.uri().path().starts_with("/_share/");
    let revision = current.borrow().revision;
    let response = next.run(req).await;
    if !get
        || crate::snapshot::is_inline(&response)
        || response.status() != StatusCode::OK
        || !response
            .headers()
            .get(header::CONTENT_TYPE)
            .is_some_and(|v| v.as_bytes().starts_with(b"text/html"))
    {
        return response;
    }
    let (mut parts, body) = response.into_parts();
    let script = format!(
        r#"<script src="/_reload.js" data-page="{}" data-style="{}" defer></script>"#,
        revision.page, revision.style
    );
    // B17, B188. Preview only the theme HTML. A captured document is never rewritten.
    let body = stream::try_unfold(
        (body.into_data_stream().peekable(), script),
        |(mut frames, script)| async move {
            let Some(mut chunk) = frames.try_next().await? else {
                return Ok::<_, axum::Error>(None);
            };
            if std::pin::Pin::new(&mut frames).peek().await.is_none() {
                let html = String::from_utf8_lossy(&chunk);
                let end = html.rfind("</body>").unwrap_or(html.len());
                chunk = format!("{}{}{}", &html[..end], script, &html[end..]).into();
            }
            Ok(Some((chunk, (frames, script))))
        },
    );
    parts.headers.remove(header::CONTENT_LENGTH);
    if let Some(policy) = parts.headers.get_mut(header::CONTENT_SECURITY_POLICY)
        && !policy.to_str().unwrap_or("").contains("connect-src")
    {
        let mut value = policy.as_bytes().to_vec();
        value.extend_from_slice(b"; connect-src 'self'");
        *policy = header::HeaderValue::from_bytes(&value).expect("유효한 개발용 CSP");
    }
    Response::from_parts(parts, Body::from_stream(body))
}

pub fn attach(public: Router, current: Current) -> Router {
    let dev = Router::new()
        .route("/_reload", get(change))
        .route(
            "/_reload.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("reload.js"),
                )
            }),
        )
        .layer(middleware::from_fn(crate::web::headers))
        .with_state(current.clone());
    public
        .layer(middleware::from_fn_with_state(current, inject))
        .merge(dev)
}
