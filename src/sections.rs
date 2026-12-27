//! B156/B187. Ordered section settings. Physical roots, URL prefixes and
//! navigation are independent. Only the legacy blog may own unassigned files.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

pub const BLOG: &str = "blog";

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    Blog,
    Cards,
    List,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    id: String,
    label: String,
    heading: Option<String>,
    layout: Option<Layout>,
    folder: Option<String>,
    url: Option<String>,
    menu: Option<bool>,
    #[serde(default)]
    paths: Vec<Subpath>,
}

// B187. A folder can keep its former article addresses after a move.
// Neither prefix can escape its section or resolve to a filesystem path.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Subpath {
    folder: String,
    url: String,
    alias: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Section {
    pub id: String,
    pub label: String,
    pub heading: String,
    pub layout: Layout,
    pub url: String,
    pub menu: bool,
    // Filesystem locations never become template data.
    #[serde(skip)]
    pub folder: String,
    #[serde(skip)]
    paths: Vec<Subpath>,
}

impl Section {
    pub fn prefix(&self) -> &str {
        &self.url[1..]
    }

    pub fn relative<'a>(&self, path: &'a str) -> Option<&'a str> {
        if self.folder.is_empty() {
            return Some(path);
        }
        let tail = path.strip_prefix(&self.folder)?;
        if tail.is_empty() {
            Some("")
        } else {
            tail.strip_prefix('/')
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(try_from = "Vec<Definition>")]
pub struct Sections(Arc<Index>);

struct Index {
    ordered: Vec<Section>,
    positions: BTreeMap<String, usize>,
    // Longest prefix first, across all sections and their explicit paths.
    routes: Vec<Route>,
}

struct Route {
    prefix: String,
    section: usize,
    subpath: Option<usize>,
    alias: bool,
}

fn blog() -> Definition {
    Definition {
        id: BLOG.into(),
        label: "블로그".into(),
        heading: None,
        layout: None,
        folder: None,
        url: None,
        menu: None,
        paths: Vec::new(),
    }
}

impl Default for Sections {
    fn default() -> Self {
        Self::try_from(vec![
            blog(),
            Definition {
                id: "projects".into(),
                label: "프로젝트".into(),
                heading: Some("개인 프로젝트".into()),
                layout: Some(Layout::Cards),
                ..blog()
            },
        ])
        .expect("valid built-in content sections")
    }
}

fn component(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_'))
}

fn reserved(value: &str) -> bool {
    matches!(
        value,
        "home" | "guestbook" | "assets" | "images" | "comments" | "auth"
    )
}

fn valid_url(url: &str) -> bool {
    url.starts_with('/')
        && url.ends_with('/')
        && url.len() >= 3
        && url[1..url.len() - 1].split('/').all(component)
        && !reserved(url[1..].split('/').next().unwrap())
}

fn valid_folder(path: &str) -> bool {
    path.split('/').all(|part| {
        !part.is_empty()
            && part.trim() == part
            && crate::posts::folders::content_entry(part, true)
            && !part.ends_with('.')
            && !part.to_ascii_lowercase().ends_with(".assets")
            && !part
                .chars()
                .any(|c| c.is_control() || "\\:*?\"<>|".contains(c))
    })
}

impl TryFrom<Vec<Definition>> for Sections {
    type Error = String;
    fn try_from(mut input: Vec<Definition>) -> Result<Self, String> {
        if !input.iter().any(|s| s.id == BLOG) {
            input.insert(0, blog());
        }
        let mut positions = BTreeMap::new();
        let mut ordered = Vec::with_capacity(input.len());
        let mut paths = HashSet::new();
        let mut urls = HashSet::new();
        let mut routes = Vec::new();
        for def in input {
            let id = def.id;
            if !component(&id) || reserved(&id) {
                return Err("sections.id의 형식 또는 예약어를 확인하세요.".into());
            }
            if positions.insert(id.clone(), ordered.len()).is_some() {
                return Err(format!("sections.id 중복: {id}"));
            }
            let label = def.label.trim().to_owned();
            let default_heading = if id == BLOG { "전체 글" } else { &label };
            let heading = def
                .heading
                .as_deref()
                .unwrap_or(default_heading)
                .trim()
                .to_owned();
            if [&label, &heading]
                .iter()
                .any(|s| s.is_empty() || s.chars().any(char::is_control))
            {
                return Err(format!("sections의 label과 heading을 확인하세요: {id}"));
            }
            let layout = def.layout.unwrap_or(if id == BLOG {
                Layout::Blog
            } else {
                Layout::List
            });
            if id == BLOG && layout != Layout::Blog {
                return Err("blog 영역은 blog 레이아웃을 사용하세요.".into());
            }
            let folder = match def.folder {
                None if id == BLOG => String::new(),
                None => id.clone(),
                Some(value) if value == "." && id == BLOG => String::new(),
                Some(value) if valid_folder(&value) => value,
                _ => {
                    return Err(format!(
                        "sections.folder는 글 폴더 아래의 상대 경로여야 합니다: {id}"
                    ));
                }
            };
            if !paths.insert(folder.to_lowercase()) {
                return Err(format!("sections.folder 중복: {id}"));
            }
            let url = def.url.unwrap_or_else(|| format!("/{id}/"));
            let mut register =
                |prefix: &str, subpath: Option<usize>, alias: bool| -> Result<(), String> {
                    if !valid_url(prefix)
                        || !prefix.starts_with(&url)
                        || !urls.insert(prefix.to_owned())
                    {
                        return Err(format!(
                            "sections.url의 형식, 예약 경로 또는 중복을 확인하세요: {id}"
                        ));
                    }
                    routes.push(Route {
                        prefix: prefix[1..].to_owned(),
                        section: ordered.len(),
                        subpath,
                        alias,
                    });
                    Ok(())
                };
            register(&url, None, false)?;
            let mut subpaths = def.paths;
            subpaths.sort_by_key(|p| std::cmp::Reverse(p.folder.len()));
            let mut names = HashSet::new();
            for (i, p) in subpaths.iter().enumerate() {
                if !valid_folder(&p.folder) || !names.insert(p.folder.to_lowercase()) {
                    return Err(format!("sections.paths의 폴더를 확인하세요: {id}"));
                }
                register(&p.url, Some(i), false)?;
                if let Some(alias) = &p.alias {
                    register(alias, Some(i), true)?;
                }
            }
            ordered.push(Section {
                id,
                label,
                heading,
                layout,
                url,
                folder,
                menu: def.menu.unwrap_or(true),
                paths: subpaths,
            });
        }
        let main = &ordered[positions[BLOG]];
        for s in &ordered {
            // A nested blog mount is a real folder in the primary blog's
            // navigation, search and feed. It retains the same article identity.
            if s.id != BLOG && s.layout == Layout::Blog && !s.url.starts_with(&main.url) {
                return Err(format!(
                    "추가 blog 레이아웃은 기본 블로그 URL 아래에 두세요: {}",
                    s.id
                ));
            }
            let path = s.folder.to_lowercase();
            if path
                .match_indices('/')
                .any(|(i, _)| paths.contains(&path[..i]))
            {
                return Err(format!(
                    "sections.folder가 다른 영역 안에 있습니다: {}",
                    s.id
                ));
            }
        }
        routes.sort_by_key(|route| std::cmp::Reverse(route.prefix.len()));
        Ok(Self(Arc::new(Index {
            ordered,
            positions,
            routes,
        })))
    }
}

impl Sections {
    pub fn all(&self) -> &[Section] {
        &self.0.ordered
    }
    pub fn collections(&self) -> impl Iterator<Item = &Section> {
        self.all().iter().filter(|s| s.layout != Layout::Blog)
    }
    pub fn get(&self, id: &str) -> Option<&Section> {
        self.0.positions.get(id).map(|&i| &self.0.ordered[i])
    }
    pub fn blog(&self) -> &Section {
        self.get(BLOG).expect("every site has a blog root")
    }
    pub fn for_path(&self, relative: &str) -> Option<&Section> {
        self.all()
            .iter()
            .find(|s| !s.folder.is_empty() && s.relative(relative).is_some())
            .or_else(|| self.blog().folder.is_empty().then(|| self.blog()))
    }
    pub fn by_url(&self, path: &str) -> Option<&Section> {
        self.all().iter().find(|s| s.url == path)
    }
    fn route(&self, relative: &str) -> Option<&Route> {
        self.0
            .routes
            .iter()
            .find(|r| relative.starts_with(&r.prefix))
    }

    pub fn is_content_route(&self, relative: &str) -> bool {
        self.route(relative).is_some()
    }

    // Confirm the reverse mapping too. An article must never take over a
    // nested section, a former address, or a reserved list endpoint.
    pub fn article(&self, section: &Section, local: &str) -> Option<(String, Option<String>)> {
        let sub = section.paths.iter().enumerate().find_map(|(i, p)| {
            let suffix = local.strip_prefix(&p.folder)?.strip_prefix('/')?;
            Some((i, p, suffix))
        });
        let (index, prefix, old, suffix) = match sub {
            None => (None, section.url.as_str(), None, local),
            Some((i, p, tail)) => (Some(i), p.url.as_str(), p.alias.as_deref(), tail),
        };
        let make = |base: &str, alias: bool| {
            let key = format!("{}{suffix}", &base[1..]);
            let matched = self.route(&key)?;
            // Independent blog stores may share a URL *prefix* (e.g. a
            // personal archive and Wayback). Only a complete address is
            // unique. Explicit subpaths are always exclusive.
            let owner = &self.all()[matched.section];
            let shared =
                index.is_none() && section.layout == Layout::Blog && owner.layout == Layout::Blog;
            ((shared || owner.id == section.id)
                && matched.subpath == index
                && matched.alias == alias
                && (index.is_some() || key != matched.prefix))
                .then_some(key)
        };
        let key = make(prefix, false)?;
        let alias = if let Some(old) = old {
            Some(make(old, true)?)
        } else {
            None
        };
        Some((key, alias))
    }

    // Previous ?folder= bookmarks follow the same prefix rules as article
    // URLs. The caller still checks the public folder index before use.
    pub fn moved_folder(&self, key: &str) -> Option<String> {
        let path = format!("{}{key}/", self.blog().prefix());
        let matched = self.route(&path)?;
        let section = &self.all()[matched.section];
        if section.layout != Layout::Blog {
            return None;
        }
        let sub = &section.paths[matched.subpath?];
        let base = section.url.strip_prefix(&self.blog().url)?;
        let rest = path.strip_prefix(&matched.prefix)?;
        Some(
            format!("{base}{}/{rest}", sub.folder)
                .trim_end_matches('/')
                .to_owned(),
        )
    }

    // Translate _index.md paths into the blog's logical folder keys.
    pub fn blog_folder(&self, path: &str) -> Option<String> {
        let section = self.for_path(path)?;
        let prefix = section.url.strip_prefix(&self.blog().url)?;
        (section.layout == Layout::Blog).then(|| {
            format!("{prefix}{}", section.relative(path).unwrap())
                .trim_end_matches('/')
                .to_owned()
        })
    }
}
