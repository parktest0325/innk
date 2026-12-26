//! [B06 카테고리](../docs/features.md#b06) · [B07 태그](../docs/features.md#b07)
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

use crate::posts::Entry;

#[derive(Clone, Serialize)]
pub struct Label {
    pub name: String,
    pub value: String,
    pub url: String,
}

impl Label {
    pub fn new(base: &str, kind: &str, name: &str, value: &str) -> Self {
        Self {
            name: name.to_owned(),
            value: value.to_owned(),
            url: format!(
                "{base}?{kind}={}",
                utf8_percent_encode(value, NON_ALPHANUMERIC)
            ),
        }
    }

    pub fn categories(base: &str, path: &str) -> Vec<Self> {
        let mut value = String::new();
        path.split('/')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|name| {
                if !value.is_empty() {
                    value.push('/');
                }
                value.push_str(name);
                Self::new(base, "category", name, &value)
            })
            .collect()
    }

    pub fn tags(base: &str, tags: Vec<String>) -> Vec<Self> {
        let mut seen = HashSet::new();
        tags.iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && seen.insert(*s))
            .map(|s| Self::new(base, "tag", s, s))
            .collect()
    }
}

#[derive(Deserialize, Serialize, Default)]
pub struct Filter {
    folder: Option<String>,
    category: Option<String>,
    tag: Option<String>,
    series: Option<String>,
    page: Option<usize>,
    // B26. 검색은 선택한 분류 안에서 수행한다.
    #[serde(default)]
    pub q: String,
}

// 요청당 한 분류만 허용한다. 목록 선택과 페이지 링크에 같은 규칙을 사용한다.
#[derive(Clone, Copy)]
pub enum Scope<'a> {
    All,
    Folder(&'a str),
    Category(&'a str),
    Tag(&'a str),
    Series(&'a str),
}

impl Scope<'_> {
    pub fn heading(self) -> String {
        match self {
            Self::All => String::new(),
            Self::Folder(path) | Self::Category(path) => path.replace('/', " / "),
            Self::Tag(name) => format!("#{name}"),
            Self::Series(name) => format!("시리즈 · {name}"),
        }
    }
}

impl Filter {
    // B161, B187. Only translate a single scope, never a mixed query.
    pub fn resolve_folder(&mut self, catalog: &crate::posts::Catalog, folder_navigation: bool) {
        let folder = match self.select() {
            Some(Scope::Folder(path)) => catalog.moved_folder(path),
            Some(Scope::Category(path)) if folder_navigation => {
                catalog.folder_alias(path).map(str::to_owned)
            }
            _ => None,
        };
        if let Some(folder) = folder {
            self.folder = Some(folder);
            self.category = None;
        }
    }

    pub fn canonical_path(&self, base: &str) -> String {
        self.page_url(base, self.page.unwrap_or(1))
    }

    pub fn is_active(&self) -> bool {
        self.folder.is_some()
            || self.category.is_some()
            || self.tag.is_some()
            || self.series.is_some()
            || self.page.is_some()
            || !self.q.trim().is_empty()
    }

    pub fn select(&self) -> Option<Scope<'_>> {
        match (
            self.folder.as_deref(),
            self.category.as_deref(),
            self.tag.as_deref(),
            self.series.as_deref(),
        ) {
            (None, None, None, None) => Some(Scope::All),
            (Some(path), None, None, None) if !path.is_empty() => Some(Scope::Folder(path)),
            (None, Some(path), None, None) => Some(Scope::Category(path)),
            (None, None, Some(name), None) => Some(Scope::Tag(name)),
            (None, None, None, Some(name)) => Some(Scope::Series(name)),
            _ => None,
        }
    }

    fn scope(&self) -> Option<(&str, &str)> {
        match self.select()? {
            Scope::All => None,
            Scope::Folder(path) => Some(("folder", path)),
            Scope::Category(path) => Some(("category", path)),
            Scope::Tag(name) => Some(("tag", name)),
            Scope::Series(name) => Some(("series", name)),
        }
    }

    pub fn scope_url(&self, base: &str) -> String {
        self.scope().map_or_else(
            || base.to_owned(),
            |(kind, value)| Label::new(base, kind, value, value).url,
        )
    }

    // B29. 선택한 분류와 검색어를 유지하고 1페이지에서는 page를 생략한다.
    fn page_url(&self, base: &str, number: usize) -> String {
        let mut params = url::form_urlencoded::Serializer::new(String::new());
        if let Some((kind, value)) = self.scope() {
            params.append_pair(kind, value);
        }
        if !self.q.is_empty() {
            params.append_pair("q", &self.q);
        }
        if number > 1 {
            params.append_pair("page", &number.to_string());
        }
        let query = params.finish();
        if query.is_empty() {
            base.to_owned()
        } else {
            format!("{base}?{query}")
        }
    }

    pub fn paginate(&self, base: &str, total: usize, per_page: usize) -> Option<Pagination> {
        let current = self.page.unwrap_or(1);
        let size = if per_page == 0 {
            total.max(1)
        } else {
            per_page
        };
        let pages = total.div_ceil(size).max(1);
        if !(1..=pages).contains(&current) {
            return None;
        }
        let start = (current - 1) * size;
        // 처음과 끝을 항상 포함하고 중간 페이지가 많으면 생략 기호를 넣는다.
        let (left, right) = if pages <= 7 {
            (1, pages)
        } else if current <= 4 {
            (1, 5)
        } else if current >= pages - 3 {
            (pages - 4, pages)
        } else {
            (current - 1, current + 1)
        };
        let link = |number| {
            Some(PageLink {
                number,
                url: self.page_url(base, number),
            })
        };
        let mut links = Vec::new();
        if left > 1 {
            links.extend([link(1), None]);
        }
        links.extend((left..=right).map(link));
        if right < pages {
            links.extend([None, link(pages)]);
        }
        Some(Pagination {
            current,
            total,
            pages,
            links,
            previous: (current > 1).then(|| self.page_url(base, current - 1)),
            next: (current < pages).then(|| self.page_url(base, current + 1)),
            range: start..start.saturating_add(size).min(total),
        })
    }
}

// B29. 테마는 페이지 링크를 직접 조립하지 않아도 된다.
#[derive(Serialize)]
pub struct Pagination {
    current: usize,
    total: usize,
    pages: usize,
    previous: Option<String>,
    next: Option<String>,
    links: Vec<Option<PageLink>>,
    #[serde(skip)]
    pub range: std::ops::Range<usize>,
}

#[derive(Serialize)]
struct PageLink {
    number: usize,
    url: String,
}

#[derive(Serialize)]
struct Category<'a> {
    label: &'a Label,
    count: usize,
    children: BTreeMap<&'a str, Category<'a>>,
}

#[derive(Serialize)]
struct Tag<'a> {
    label: &'a Label,
    count: usize,
}

#[derive(Serialize)]
pub struct Menu<'a> {
    folders: &'a crate::posts::folders::Folders,
    total: usize,
    categories: BTreeMap<&'a str, Category<'a>>,
    tags: BTreeMap<&'a str, Tag<'a>>,
}

impl<'a> Menu<'a> {
    // 필터를 적용하기 전 공개 목록 전체를 집계한다. 상위 분류에는 자식 글도 한 번씩 센다.
    pub fn new(
        posts: impl IntoIterator<Item = &'a Entry>,
        folders: &'a crate::posts::folders::Folders,
    ) -> Self {
        let mut menu = Self {
            folders,
            total: 0,
            categories: BTreeMap::new(),
            tags: BTreeMap::new(),
        };
        for post in posts {
            menu.total += 1;
            let mut level = &mut menu.categories;
            for label in &post.category {
                let node = level.entry(&label.name).or_insert_with(|| Category {
                    label,
                    count: 0,
                    children: BTreeMap::new(),
                });
                node.count += 1;
                level = &mut node.children;
            }
            for label in &post.tags {
                menu.tags
                    .entry(&label.name)
                    .or_insert(Tag { label, count: 0 })
                    .count += 1;
            }
        }
        menu
    }
}
