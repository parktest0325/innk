//! [B01](../docs/features.md#b01) · [B03](../docs/features.md#b03) · [B04](../docs/features.md#b04) · [B08](../docs/features.md#b08)
pub(crate) mod folders;
mod listing;
use crate::sections::{BLOG, Layout, Sections};
pub use listing::Page;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{OnceLock, RwLock},
};

use anyhow::{Context, Result, bail, ensure};
use chrono::NaiveDate;
use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{auth::Protection, markdown, navigation::Label};

// B162. The most restrictive visibility wins across all ancestors and the article.
#[derive(Clone, Copy, Deserialize, Default, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
enum Visibility {
    Public,
    Private,
    #[default]
    Draft,
}

// B43. The innk workspace in im-not-notion writes this YAML and assigns the ID before
// the first server read. See tools/check_workspace.py for the two-repository test.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    #[serde(default, deserialize_with = "read_id")]
    id: Option<Uuid>,
    title: String,
    description: Option<String>,
    og_image: Option<String>,
    // B165, B166. A cover is a referenced attachment name, not a filesystem path.
    cover_image: Option<String>,
    #[serde(default)]
    pinned: bool,
    date: Option<NaiveDate>,
    #[serde(default)]
    visibility: Visibility,
    #[serde(default)]
    protected: bool,
    #[serde(default)]
    password_hash: Protection,
    category: Option<String>,
    series: Option<String>,
    series_order: Option<std::num::NonZeroU32>,
    #[serde(default)]
    tags: Vec<String>,
}

// 테마와 RSS가 공유하는 유일한 글 정보. 원문, 파일 경로, 해시는 직렬화하지 않는다.
#[derive(Serialize)]
pub struct Entry {
    pub title: String,
    pub url: String,
    pub date: Option<NaiveDate>,
    pub protected: bool,
    // B166. The theme decides whether and where a pin is displayed.
    pub pinned: bool,
    pub section: String,
    // B156. Keep the former theme flag for themes built before section IDs.
    pub project: bool,
    pub category: Vec<Label>,
    // B161. Relative public folder key. No filesystem paths reach templates.
    pub folder: String,
    pub tags: Vec<Label>,
    pub series: Option<Label>,
    pub series_order: Option<u32>,
}

pub struct Post {
    pub entry: Entry,
    pub id: Option<Uuid>,
    pub description: Option<String>,
    pub og_image: Option<String>,
    cover_image: Option<String>,
    pub(crate) source: PathBuf,
    markdown: String,
    pub images: crate::images::Collection,
    search: listing::Search,
    // B164. Only requested public cards are materialized, once per catalog version.
    preview: OnceLock<minijinja::Value>,
    protection: Protection,
}

impl Post {
    // B94. Document identity is independent of comments and view counts.
    pub fn blog_id(&self) -> Option<Uuid> {
        self.id.filter(|_| self.entry.section == BLOG)
    }

    // B87. Only the owning document is rechecked on each image request.
    pub fn current_images(&self, root: &Path) -> bool {
        self.images.current(root, &self.source)
    }

    pub fn image(&self, name: &str) -> Option<&crate::images::Image> {
        self.images
            .files
            .get_or_init(|| markdown::image_files(&self.markdown, &self.source))
            .get(name)
    }

    // B188. A neighboring file alone never authorizes a snapshot.
    pub fn snapshot(&self, root: &Path) -> Option<crate::snapshot::Snapshot> {
        if !markdown::links_snapshot(&self.markdown) {
            return None;
        }
        crate::snapshot::Snapshot::open(root, &self.source)
    }

    // B82. Neither the PHC value nor the Markdown path is stored in a share.
    fn share_key(&self, hash: &str) -> [u8; 32] {
        // B94. Keep existing project shares scoped to their original route.
        let key = self
            .blog_id()
            .map(|id| id.to_string())
            .unwrap_or_else(|| self.entry.url.clone());
        Sha256::digest(format!("innk-post-v1\0{key}\0{hash}").as_bytes()).into()
    }

    pub fn read(
        &self,
        catalog: &Catalog,
        password: Option<&str>,
        shared_hash: Option<&str>,
        shared_pages: Option<&SharedPages<'_>>,
    ) -> Option<markdown::Document> {
        let granted = shared_pages.is_some_and(|pages| pages.contains_key(self.entry.url.as_str()));
        if !granted && !self.protection.allows(password, shared_hash) {
            return None;
        }
        Some(markdown::render(
            &self.markdown,
            &self.source,
            catalog,
            &self.images,
        ))
    }
}

// B82. Only current public articles can enter this request-local view.
pub type SharedPages<'a> = BTreeMap<&'a str, &'a str>;

// B187. Reserve draft addresses as well. Publishing a draft must not
// silently take over another store's protected or private article.
#[derive(Default)]
struct Seen {
    ids: BTreeMap<Uuid, String>,
    addresses: BTreeSet<String>,
}

#[derive(Default)]
pub struct Catalog {
    pub(crate) root: PathBuf,
    sections: Sections,
    menu: OnceLock<minijinja::Value>,
    // B40. 공개 주소와 목록은 같은 벡터에서 글의 위치를 참조한다.
    posts: Vec<Post>,
    routes: BTreeMap<String, usize>,
    // B187. Aliases point to canonical keys, never to duplicate posts.
    aliases: BTreeMap<String, String>,
    order: listing::Order,
    // B22. 직접 주소를 열 때만 조회한다. 목록과 링크 변환에는 사용하지 않는다.
    unlisted: BTreeMap<String, Post>,
    image_owners: BTreeMap<String, String>,
    sources: BTreeMap<PathBuf, String>,
    // B81. Internal only. No draft or private paths enter the public link index.
    site: Option<url::Url>,
    excluded: BTreeSet<String>,
    // B16. 비공개 글도 중복 검사와 기존 댓글 이전에 포함한다.
    ids: BTreeMap<Uuid, String>,
}

impl Catalog {
    #[cfg(test)]
    pub fn load(root: &Path) -> Result<Self> {
        Self::load_sections(root, &Sections::default())
    }

    pub fn load_sections(root: &Path, sections: &Sections) -> Result<Self> {
        let mut catalog = Self {
            root: root.to_owned(),
            sections: sections.clone(),
            ..Self::default()
        };
        catalog.build(root, false)?;
        Ok(catalog)
    }

    fn build(&mut self, root: &Path, check: bool) -> Result<()> {
        let mut settings = folders::SettingsMap::new();
        self.scan(
            root,
            root,
            check,
            &mut Seen::default(),
            &mut settings,
            Visibility::Public,
        )?;
        self.order = listing::Order::build(&self.posts, &self.routes, &settings, self.blog_url());
        self.order.index.resolve_aliases(&settings, check)
    }

    // B41. 검사 시에는 ID를 추가하지 않고 잘못된 파일도 오류로 보고한다.
    pub fn check(root: &Path, has_shared_hash: bool, sections: &Sections) -> Result<usize> {
        let mut catalog = Self {
            sections: sections.clone(),
            ..Self::default()
        };
        catalog.build(root, true)?;
        if !has_shared_hash
            && let Some(post) = catalog
                .posts
                .iter()
                .chain(catalog.unlisted.values())
                .find(|post| matches!(post.protection, Protection::Shared))
        {
            bail!(
                "{}: 공통 보호 글의 post_password_hash 설정이 필요합니다",
                post.source.display()
            );
        }
        Ok(catalog.posts.len() + catalog.unlisted.len())
    }

    // B40. 메뉴와 본문 검색 텍스트는 같은 콘텐츠 버전에서만 재사용한다.
    pub fn menu(&self) -> &minijinja::Value {
        self.menu.get_or_init(|| {
            minijinja::Value::from_serialize(crate::navigation::Menu::new(
                self.entries(),
                &self.order.index.folders,
            ))
        })
    }

    pub fn get(&self, path: &str) -> Option<&Post> {
        self.routes
            .get(self.aliases.get(path).map_or(path, String::as_str))
            .map(|&idx| &self.posts[idx])
    }

    pub fn unlisted(&self, path: &str) -> Option<&Post> {
        self.unlisted
            .get(self.aliases.get(path).map_or(path, String::as_str))
    }

    // B87. Never register a draft or use a request path as a local filename.
    pub fn image_owner(&self, key: &str) -> Option<(&Post, bool)> {
        let path = self.image_owners.get(key)?;
        self.get(path)
            .map(|p| (p, false))
            .or_else(|| self.unlisted(path).map(|p| (p, true)))
    }

    pub fn legacy_topics(&self) -> &BTreeMap<Uuid, String> {
        &self.ids
    }

    // B82. Verify each distinct salt once at issuance, never during regular navigation.
    pub fn matching_protected(
        &self,
        password: &str,
        shared: Option<&str>,
    ) -> Vec<(&str, [u8; 32])> {
        let mut checked = BTreeMap::new();
        self.posts
            .iter()
            .filter_map(|post| {
                let hash = post.protection.effective_hash(shared)?;
                let valid = *checked
                    .entry(hash)
                    .or_insert_with(|| crate::auth::verify_password(hash, password));
                valid.then(|| (post.entry.title.as_str(), post.share_key(hash)))
            })
            .collect()
    }

    pub fn shared_pages(&self, keys: &BTreeSet<[u8; 32]>, shared: Option<&str>) -> SharedPages<'_> {
        self.posts
            .iter()
            .filter_map(|post| {
                let hash = post.protection.effective_hash(shared)?;
                keys.contains(&post.share_key(hash))
                    .then_some((post.entry.url.as_str(), post.entry.title.as_str()))
            })
            .collect()
    }

    // B38. 목록에는 공개 일반 글의 조회 수만 경로별로 전달한다.
    pub fn public_views(
        &self,
        counts: &std::collections::HashMap<String, i64>,
    ) -> BTreeMap<&str, i64> {
        self.posts
            .iter()
            .filter(|p| !p.entry.protected)
            .filter_map(|p| {
                let id = p.blog_id()?;
                let views = counts.get(&id.to_string()).copied().unwrap_or(0);
                Some((p.entry.url.as_str(), views))
            })
            .collect()
    }

    // B24, B38. 로컬 관리에 한해 비공개 글의 제목과 표시 상태를 조회한다.
    pub fn admin_entries(&self) -> impl Iterator<Item = (String, (&Entry, bool))> {
        self.posts
            .iter()
            .map(|p| (p, false))
            .chain(self.unlisted.values().map(|p| (p, true)))
            .filter_map(|(post, private)| {
                post.blog_id()
                    .map(|id| (id.to_string(), (&post.entry, private)))
            })
    }

    // B15. 기존 북마크는 현재 공개 목록에 있는 글에 한해서만 연결한다.
    pub fn legacy_post(&self, path: &str) -> Option<&Post> {
        if self.sections.is_content_route(path) {
            return None;
        }
        self.get(&format!("{}{path}", self.sections.blog().prefix()))
    }

    pub fn blog_url(&self) -> &str {
        &self.sections.blog().url
    }

    // B187. Nested blog roots only exist if their public folder exists.
    pub fn is_section_url(&self, path: &str) -> bool {
        self.sections.by_url(path).is_some_and(|s| {
            s.layout != Layout::Blog
                || s.id == BLOG
                || s.url
                    .strip_prefix(self.blog_url())
                    .is_some_and(|folder| self.has_folder(folder.trim_end_matches('/')))
        })
    }

    pub fn link(&self, source: &Path) -> Option<&str> {
        self.sources.get(source).map(String::as_str)
    }

    pub fn with_site(mut self, site: Option<url::Url>) -> Self {
        self.site = site;
        self
    }

    // B81. A fully qualified link to this blog needs the same publication check as a relative one.
    // Treat http/https, the previous address without /blog/, queries and fragments consistently.
    pub fn visible_absolute(&self, raw: &str) -> bool {
        let Some(site) = &self.site else { return true };
        let Ok(url) = url::Url::parse(raw) else {
            return false;
        };
        fn host(url: &url::Url) -> Option<&str> {
            url.host_str().map(|name| name.trim_end_matches('.'))
        }
        if host(&url) != host(site) || url.port() != site.port() {
            return true;
        }
        let Ok(path) = percent_decode_str(url.path()).decode_utf8() else {
            return false;
        };
        let key = path.trim_matches('/');
        // B81, B87. A manually pasted same-site image link follows its owner.
        if let Some(image) = key.strip_prefix("images/") {
            return image.split_once('/').is_some_and(|(key, name)| {
                self.image_owner(key).is_some_and(|(p, private)| {
                    !private && !p.entry.protected && p.image(name).is_some()
                })
            });
        }
        // B188. A copied URL must not expose a hidden attachment in another post.
        if let Some(owner) = path.strip_prefix(crate::snapshot::PREFIX) {
            return self.image_owner(owner).is_some_and(|(post, private)| {
                !private && !post.entry.protected && post.snapshot(&self.root).is_some()
            });
        }
        // B86. A same-site category URL must still point to a public menu entry.
        if key == self.blog_url().trim_matches('/') {
            return url.query_pairs().all(|(k, v)| match k.as_ref() {
                "category" => self.has_category(&v),
                "folder" => self.has_folder(&v),
                _ => true,
            });
        }
        let route = format!("{key}/");
        if matches!(key, "" | "guestbook")
            || self.is_section_url(url.path())
            || self.get(&route).is_some()
        {
            return true;
        }
        if key == "_share" || self.sections.is_content_route(key) {
            return false;
        }
        !self.excluded.contains(&route)
    }

    fn scan(
        &mut self,
        root: &Path,
        dir: &Path,
        check: bool,
        seen: &mut Seen,
        settings: &mut folders::SettingsMap,
        parent: Visibility,
    ) -> Result<()> {
        // B161, B162. Read the policy before any children, regardless of directory iteration order.
        let file = dir.join(folders::FILENAME);
        let inherited = match folders::read(&file) {
            Ok(Some(policy)) => {
                let visibility = parent.max(policy.visibility);
                let key = dir.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
                if let Some(logical) = self.sections.blog_folder(&key) {
                    // When two mounts share a menu parent the main blog owns
                    // its label. Visibility still comes from the physical tree.
                    if self.sections.for_path(&key).is_some_and(|s| s.id == BLOG) {
                        settings.insert(logical, policy);
                    } else {
                        settings.entry(logical).or_insert(policy);
                    }
                }
                visibility
            }
            Ok(None) => parent,
            Err(error) if check => return Err(error.context(file.display().to_string())),
            Err(error) => {
                eprintln!("폴더 설정 오류, 하위 글 제외 ({}): {error}", file.display());
                Visibility::Draft
            }
        };
        for item in fs::read_dir(dir).with_context(|| dir.display().to_string())? {
            let item = item?;
            let kind = item.file_type()?;
            let path = item.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !folders::content_entry(name, kind.is_dir()) {
                continue;
            }
            if kind.is_dir() {
                self.scan(root, &path, check, seen, settings, inherited)?;
            } else if kind.is_file() && name.ends_with(".md") {
                let relative = path.strip_prefix(root)?;
                let (key, alias, post, visibility) =
                    match parse(&path, relative, check, &self.sections, inherited) {
                        Ok(post) => post,
                        Err(error) if check => {
                            return Err(error.context(path.display().to_string()));
                        }
                        Err(error) => {
                            eprintln!("글 제외 ({}): {error}", path.display());
                            continue;
                        }
                    };
                ensure!(seen.addresses.insert(key.clone()), "글 주소 중복: {key}");
                if let Some(id) = post.id {
                    if let Some(other) = seen.ids.insert(id, post.entry.url.clone()) {
                        bail!(
                            "글 ID 중복: {id} ({other}, {}). 복사한 글의 id를 지우세요.",
                            post.entry.url
                        );
                    }
                    if post.entry.section == BLOG
                        && let Some(legacy) = post
                            .entry
                            .url
                            .strip_prefix(self.blog_url().trim_end_matches('/'))
                    {
                        self.ids.insert(id, legacy.to_owned());
                    }
                }
                if visibility != Visibility::Public {
                    if let Some(legacy) = key.strip_prefix(self.sections.blog().prefix()) {
                        self.excluded.insert(legacy.to_owned());
                    }
                    self.excluded.insert(format!(
                        "{}/",
                        relative.to_string_lossy().replace('\\', "/")
                    ));
                }
                if visibility == Visibility::Draft {
                    continue;
                }
                ensure!(
                    self.image_owners
                        .insert(post.images.key.clone(), key.clone())
                        .is_none(),
                    "이미지 소유 글 중복: {key}"
                );
                if let Some(alias) = alias {
                    ensure!(
                        self.aliases.insert(alias, key.clone()).is_none(),
                        "이전 글 주소 중복"
                    );
                }
                if visibility == Visibility::Private {
                    self.unlisted.insert(key, post);
                } else {
                    self.sources.insert(path, post.entry.url.clone());
                    self.routes.insert(key, self.posts.len());
                    self.posts.push(post);
                }
            }
        }
        Ok(())
    }
}

fn post_path(relative: &Path) -> Result<String> {
    let slug = if relative.ends_with("index.md") && relative.components().count() > 1 {
        relative.parent().unwrap().to_owned()
    } else {
        relative.with_extension("")
    };
    let slug = slug.to_string_lossy().replace('\\', "/");
    ensure!(
        !slug.split('/').any(|s| matches!(s, "" | "." | "..")),
        "잘못된 글 주소"
    );
    Ok(format!("{slug}/"))
}

// B16. 빈 값이나 null을 누락으로 취급하면 기존 댓글과의 연결이 끊긴다.
fn read_id<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Uuid>, D::Error> {
    let id = Uuid::deserialize(d)?;
    if id.is_nil() {
        return Err(serde::de::Error::custom("빈 글 ID"));
    }
    Ok(Some(id))
}

fn header(text: &str) -> Result<(Metadata, &str)> {
    let (yaml, body) = front_matter(text)?;
    let meta: Metadata =
        serde_yaml_ng::from_str(yaml).map_err(|_| anyhow::anyhow!("YAML 필드 또는 값 오류"))?;
    ensure!(!meta.title.trim().is_empty(), "제목 누락");
    Ok((meta, body))
}

fn front_matter(text: &str) -> Result<(&str, &str)> {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.split_inclusive('\n');
    let first = lines.next().context("YAML 시작 구분자 누락")?;
    ensure!(first.trim_end() == "---", "YAML 시작 구분자 누락");
    let mut end = first.len();
    for line in lines {
        if line.trim_end() != "---" {
            end += line.len();
            continue;
        }
        return Ok((&text[first.len()..end], &text[end + line.len()..]));
    }
    bail!("YAML 종료 구분자 누락")
}

// B16. 원문을 다시 직렬화하지 않고 첫 구분자 다음에 한 줄만 삽입한다.
fn insert_id(path: &Path, original: &str) -> Result<Uuid> {
    let id = Uuid::new_v4();
    let end = original.find('\n').context("YAML 시작 구분자 누락")? + 1;
    let newline = if original[..end].ends_with("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut updated = original.to_owned();
    updated.insert_str(end, &format!("id: {id}{newline}"));
    ensure!(header(&updated)?.0.id == Some(id), "ID 저장 형식 오류");
    let permissions = path.metadata()?.permissions();
    ensure!(
        !permissions.readonly(),
        "글 ID를 추가하려면 쓰기 권한이 필요합니다"
    );
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("글 폴더 누락")?)?;
    tmp.write_all(updated.as_bytes())?;
    tmp.as_file().set_permissions(permissions)?;
    tmp.as_file().sync_all()?;
    ensure!(
        fs::read_to_string(path)? == original,
        "글 편집 중. 다음 요청에서 다시 시도합니다"
    );
    tmp.persist(path)?;
    Ok(id)
}

fn parse(
    path: &Path,
    relative: &Path,
    check: bool,
    sections: &Sections,
    inherited: Visibility,
) -> Result<(String, Option<String>, Post, Visibility)> {
    // B187. Match the physical root before resolving index.md. In particular
    // blog/index.md is the former top-level index post, not the listing.
    let physical = relative
        .to_str()
        .context("잘못된 글 경로")?
        .replace('\\', "/");
    let section = sections
        .for_path(&physical)
        .context("sections.folder에 속하지 않는 글")?;
    let member = section.relative(&physical).context("글 폴더 불일치")?;
    let local = post_path(Path::new(member))?;
    let blog = section.layout == Layout::Blog;
    let (key, alias) = sections
        .article(section, &local)
        .context("다른 영역과 충돌하는 글 주소")?;
    ensure!(
        (section.id == BLOG || member != "index.md")
            && !(section.folder.is_empty()
                && (local == "guestbook/" || sections.by_url(&format!("/{local}")).is_some()))
            && sections.by_url(&format!("/{key}")).is_none(),
        "예약된 메뉴 주소"
    );
    let blog_url = &sections.blog().url;
    // B187. Menu paths follow the folder, independently of bookmarks.
    let logical = format!("{}{}", section.prefix(), local);
    let content_path = if blog {
        logical
            .strip_prefix(sections.blog().prefix())
            .context("잘못된 블로그 경로")?
    } else {
        &logical
    };
    // B16. Windows에서 ID 기록을 위해 파일을 교체할 때 동시 읽기를 피한다.
    static ASSIGN: RwLock<()> = RwLock::new(());
    let mut text = {
        let _guard = ASSIGN
            .read()
            .map_err(|_| anyhow::anyhow!("글 ID 잠금 오류"))?;
        fs::read_to_string(path)?
    };
    let (mut meta, mut body) = header(&text)?;
    if !check && meta.id.is_none() {
        // 동시에 들어온 요청이 서로 다른 ID를 발급하지 않도록 잠근 뒤 다시 읽는다.
        let _guard = ASSIGN
            .write()
            .map_err(|_| anyhow::anyhow!("글 ID 잠금 오류"))?;
        text = fs::read_to_string(path)?;
        (meta, body) = header(&text)?;
        if meta.id.is_none() {
            meta.id = Some(insert_id(path, &text)?);
        }
    }
    // Only the effective visibility changes. Never rewrite a child's visibility.
    meta.visibility = meta.visibility.max(inherited);
    const PATH: &percent_encoding::AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'/');
    let url = utf8_percent_encode(&key, PATH);
    // B42. 개별 해시가 있는 기존 글의 보호 방식은 그대로 유지한다.
    if meta.protected && !meta.password_hash.is_locked() {
        meta.password_hash = Protection::Shared;
    }
    // B06, B07. 보호 글의 분류는 테마나 필터에 전달하지 않는다.
    let protected = meta.password_hash.is_locked();
    // B20. 시리즈는 폴더와 독립적인 공개 글 묶음이다.
    let series = meta
        .series
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    ensure!(
        series.is_some() || meta.series_order.is_none(),
        "series 누락"
    );
    let series = series
        .filter(|_| !protected && blog && meta.visibility == Visibility::Public)
        .map(|name| Label::new(blog_url, "series", name, name));
    let parent = content_path
        .trim_end_matches('/')
        .rsplit_once('/')
        .map_or("", |(path, _)| path);
    let folder = if blog && meta.visibility == Visibility::Public && !protected {
        parent.to_owned()
    } else {
        String::new()
    };
    let (category, tags) = if protected {
        (Vec::new(), Vec::new())
    } else {
        (
            Label::categories(blog_url, meta.category.as_deref().unwrap_or(parent)),
            Label::tags(blog_url, meta.tags),
        )
    };
    // B34, B35. 공유 이미지에는 블로그 주인이 지정한 공개 HTTPS 주소만 사용한다.
    let og_image = meta.og_image.and_then(|raw| {
        let url = url::Url::parse(raw.trim()).ok()?;
        (url.scheme() == "https" && url.username().is_empty() && url.password().is_none())
            .then(|| url.to_string())
    });
    let post = Post {
        id: meta.id,
        cover_image: meta.cover_image,
        description: meta.description.filter(|s| !s.trim().is_empty()),
        og_image,
        entry: Entry {
            title: meta.title,
            date: meta.date,
            protected,
            pinned: meta.pinned && !protected && meta.visibility == Visibility::Public,
            section: if blog {
                BLOG.to_owned()
            } else {
                section.id.clone()
            },
            project: !blog,
            folder,
            category,
            tags,
            series_order: series.as_ref().and(meta.series_order.map(|n| n.get())),
            series,
            url: format!("/{url}"),
        },
        source: path.to_owned(),
        markdown: body.to_owned(),
        images: crate::images::Collection::new(
            meta.id,
            &key,
            &text,
            meta.visibility == Visibility::Private,
            protected,
        ),
        search: listing::Search::default(),
        preview: OnceLock::new(),
        protection: meta.password_hash,
    };
    Ok((key, alias, post, meta.visibility))
}
