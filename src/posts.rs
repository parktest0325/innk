//! [B01](../docs/features.md#b01) · [B03](../docs/features.md#b03) · [B04](../docs/features.md#b04) · [B08](../docs/features.md#b08)
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{OnceLock, RwLock},
};

use anyhow::{Context, Result, bail, ensure};
use chrono::NaiveDate;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{auth::Protection, markdown, navigation::Label};

#[derive(Deserialize, Default, PartialEq)]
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
    pub project: bool,
    pub category: Vec<Label>,
    pub tags: Vec<Label>,
    pub series: Option<Label>,
    pub series_order: Option<u32>,
}

pub struct Post {
    pub entry: Entry,
    pub id: Option<Uuid>,
    pub description: Option<String>,
    pub og_image: Option<String>,
    source: PathBuf,
    markdown: String,
    search: OnceLock<(String, String)>,
    protection: Protection,
}

impl Post {
    pub fn read(
        &self,
        catalog: &Catalog,
        password: Option<&str>,
        shared_hash: Option<&str>,
    ) -> Option<markdown::Document> {
        if !self.protection.allows(password, shared_hash) {
            return None;
        }
        Some(markdown::render(&self.markdown, &self.source, catalog))
    }
}

// B26. 검색된 위치 앞뒤를 원래 대소문자로 표시한다. 한글도 문자 경계에서 자른다.
fn excerpt(text: &str, offset: usize) -> String {
    let start = offset.saturating_sub(35);
    let mut chars = text.chars().skip(start);
    let mut snippet = String::new();
    if start > 0 {
        snippet.push('…');
    }
    snippet.extend(chars.by_ref().take(140));
    if chars.next().is_some() {
        snippet.push('…');
    }
    snippet
}

#[derive(Default)]
pub struct Catalog {
    menu: OnceLock<minijinja::Value>,
    posts: BTreeMap<String, Post>,
    // B22. 직접 주소를 열 때만 조회한다. 목록과 링크 변환에는 사용하지 않는다.
    unlisted: BTreeMap<String, Post>,
    sources: BTreeMap<PathBuf, String>,
    // B16. 비공개 글도 중복 검사와 기존 댓글 이전에 포함한다.
    ids: BTreeMap<Uuid, String>,
}

impl Catalog {
    pub fn load(root: &Path) -> Result<Self> {
        let mut catalog = Self::default();
        catalog.scan(root, root, false)?;
        Ok(catalog)
    }

    // B41. 검사 시에는 ID를 추가하지 않고 잘못된 파일도 오류로 보고한다.
    pub fn check(root: &Path, has_shared_hash: bool) -> Result<usize> {
        let mut catalog = Self::default();
        catalog.scan(root, root, true)?;
        if !has_shared_hash
            && let Some(post) = catalog
                .posts
                .values()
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
            minijinja::Value::from_serialize(crate::navigation::Menu::new(self.entries()))
        })
    }

    pub fn entries(&self) -> Vec<&Entry> {
        let mut entries: Vec<_> = self
            .posts
            .values()
            .filter(|p| !p.entry.project)
            .map(|p| &p.entry)
            .collect();
        entries.sort_by_key(|p| std::cmp::Reverse(p.date));
        entries
    }

    // B26. 공개 목록의 정렬과 필터를 유지하고 보호 글은 제목만 비교한다.
    pub fn search<'a>(
        &'a self,
        entries: &mut Vec<&Entry>,
        query: &str,
    ) -> BTreeMap<&'a str, String> {
        let mut excerpts = BTreeMap::new();
        let query = query.to_lowercase();
        let terms: Vec<_> = query.split_whitespace().collect();
        if terms.is_empty() {
            return excerpts;
        }
        let by_url: std::collections::HashMap<_, _> = self
            .posts
            .values()
            .map(|post| (post.entry.url.as_str(), post))
            .collect();
        entries.retain(|entry| {
            let title = entry.title.to_lowercase();
            if entry.protected {
                return terms.iter().all(|term| title.contains(term));
            }
            let tags: Vec<_> = entry.tags.iter().map(|t| t.name.to_lowercase()).collect();
            let needed: Vec<_> = terms
                .iter()
                .copied()
                .filter(|&term| !title.contains(term) && !tags.iter().any(|tag| tag.contains(term)))
                .collect();
            if needed.is_empty() {
                return true;
            }
            let post = by_url[entry.url.as_str()];
            let (text, folded) = post.search.get_or_init(|| {
                let text = markdown::search_text(&post.markdown, &post.source, self);
                let folded = text.to_lowercase();
                (text, folded)
            });
            let mut first = folded.len();
            for term in needed {
                let Some(pos) = folded.find(term) else {
                    return false;
                };
                first = first.min(pos);
            }
            excerpts.insert(
                post.entry.url.as_str(),
                excerpt(text, folded[..first].chars().count()),
            );
            true
        });
        excerpts
    }

    // B12. 프로젝트 소개는 일반 글 목록, 분류 및 RSS에서 분리한다.
    pub fn projects(&self) -> Vec<&Post> {
        let mut projects: Vec<_> = self.posts.values().filter(|p| p.entry.project).collect();
        projects.sort_by_key(|p| std::cmp::Reverse(p.entry.date));
        projects
    }

    pub fn get(&self, path: &str) -> Option<&Post> {
        self.posts.get(path)
    }

    pub fn unlisted(&self, path: &str) -> Option<&Post> {
        self.unlisted.get(path)
    }

    pub fn legacy_topics(&self) -> &BTreeMap<Uuid, String> {
        &self.ids
    }

    // B38. 목록에는 공개 일반 글의 조회 수만 경로별로 전달한다.
    pub fn public_views(
        &self,
        counts: &std::collections::HashMap<String, i64>,
    ) -> BTreeMap<&str, i64> {
        self.posts
            .values()
            .filter(|p| !p.entry.protected)
            .filter_map(|p| {
                let id = p.id?;
                let views = counts.get(&id.to_string()).copied().unwrap_or(0);
                Some((p.entry.url.as_str(), views))
            })
            .collect()
    }

    // B24, B38. 로컬 관리에 한해 비공개 글의 제목과 표시 상태를 조회한다.
    pub fn admin_entries(&self) -> impl Iterator<Item = (String, (&Entry, bool))> {
        self.posts
            .values()
            .map(|p| (p, false))
            .chain(self.unlisted.values().map(|p| (p, true)))
            .filter_map(|(post, private)| {
                post.id.map(|id| (id.to_string(), (&post.entry, private)))
            })
    }

    // B15. 기존 북마크는 현재 공개 목록에 있는 글에 한해서만 연결한다.
    pub fn legacy_post(&self, path: &str) -> Option<&Post> {
        if path.starts_with("blog/") {
            return None;
        }
        self.get(&format!("blog/{path}"))
    }

    pub fn link(&self, source: &Path) -> Option<&str> {
        self.sources.get(source).map(String::as_str)
    }

    fn scan(&mut self, root: &Path, dir: &Path, check: bool) -> Result<()> {
        for item in fs::read_dir(dir).with_context(|| dir.display().to_string())? {
            let item = item?;
            let kind = item.file_type()?;
            let path = item.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with(['.', '_']) {
                continue;
            }
            if kind.is_dir() {
                self.scan(root, &path, check)?;
            } else if kind.is_file() && name.ends_with(".md") {
                let relative = path.strip_prefix(root)?;
                let (key, post, visibility) = match parse(&path, relative, check) {
                    Ok(post) => post,
                    Err(error) if check => return Err(error.context(path.display().to_string())),
                    Err(error) => {
                        eprintln!("글 제외 ({}): {error}", path.display());
                        continue;
                    }
                };
                if let Some(id) = post.id {
                    let legacy = post.entry.url.strip_prefix("/blog").unwrap();
                    if let Some(other) = self.ids.insert(id, legacy.to_owned()) {
                        bail!("글 ID 중복: {id} ({other}, {legacy}). 복사한 글의 id를 지우세요.");
                    }
                }
                if visibility == Visibility::Draft {
                    continue;
                }
                ensure!(
                    !self.posts.contains_key(&key) && !self.unlisted.contains_key(&key),
                    "글 주소 중복: {key}"
                );
                if visibility == Visibility::Private {
                    self.unlisted.insert(key, post);
                } else {
                    self.sources.insert(path, post.entry.url.clone());
                    self.posts.insert(key, post);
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
        let meta: Metadata = serde_yaml_ng::from_str(&text[first.len()..end])
            .map_err(|_| anyhow::anyhow!("YAML 필드 또는 값 오류"))?;
        ensure!(!meta.title.trim().is_empty(), "제목 누락");
        return Ok((meta, &text[end + line.len()..]));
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

fn parse(path: &Path, relative: &Path, check: bool) -> Result<(String, Post, Visibility)> {
    let content_path = post_path(relative)?;
    let project = content_path.starts_with("projects/");
    ensure!(
        !matches!(content_path.as_str(), "blog/" | "projects/" | "guestbook/"),
        "예약된 메뉴 주소"
    );
    // B16. Windows에서 ID 기록을 위해 파일을 교체할 때 동시 읽기를 피한다.
    static ASSIGN: RwLock<()> = RwLock::new(());
    let mut text = {
        let _guard = ASSIGN
            .read()
            .map_err(|_| anyhow::anyhow!("글 ID 잠금 오류"))?;
        fs::read_to_string(path)?
    };
    let (mut meta, mut body) = header(&text)?;
    if project {
        meta.id = None;
    } else if !check && meta.id.is_none() {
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
    // B15. 카테고리는 파일 경로에서 유도하고 일반 글의 공개 주소에만 blog/를 붙인다.
    let key = if project {
        content_path.clone()
    } else {
        format!("blog/{content_path}")
    };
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
        .filter(|_| !protected && !project && meta.visibility == Visibility::Public)
        .map(|name| Label::new("series", name, name));
    let (category, tags) = if protected {
        (Vec::new(), Vec::new())
    } else {
        let parent = content_path
            .trim_end_matches('/')
            .rsplit_once('/')
            .map_or("", |(path, _)| path);
        (
            Label::categories(meta.category.as_deref().unwrap_or(parent)),
            Label::tags(meta.tags),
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
        description: meta.description.filter(|s| !s.trim().is_empty()),
        og_image,
        entry: Entry {
            title: meta.title,
            date: meta.date,
            protected,
            project,
            category,
            tags,
            series_order: series.as_ref().and(meta.series_order.map(|n| n.get())),
            series,
            url: format!("/{url}"),
        },
        source: path.to_owned(),
        markdown: body.to_owned(),
        search: OnceLock::new(),
        protection: meta.password_hash,
    };
    Ok((key, post, meta.visibility))
}
