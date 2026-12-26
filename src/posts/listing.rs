//! B06, B07, B20, B26, B29, B40. 공개 글의 위치만 저장한다.
//! 위치는 해당 Catalog 안에서만 유효하며 새로 읽을 때 함께 갱신한다.
use super::{Catalog, Entry, Post, folders};
use crate::navigation::{Filter, Pagination, Scope};
use std::{cmp::Reverse, collections::BTreeMap, sync::OnceLock};

#[cfg(test)]
mod tests;

type Groups = BTreeMap<String, Vec<usize>>;

#[derive(Default)]
pub(super) struct Order {
    pub(super) index: folders::Index,
    recent: Vec<usize>,
    collections: Groups,
    pinned: Groups,
    categories: Groups,
    tags: Groups,
    series: Groups,
}

impl Order {
    // 날짜가 같으면 routes의 경로 순서를 유지한다.
    pub(super) fn build(
        posts: &[Post],
        routes: &BTreeMap<String, usize>,
        settings: &folders::SettingsMap,
        blog_url: &str,
    ) -> Self {
        let mut order = Self::default();
        for &idx in routes.values() {
            let section = &posts[idx].entry.section;
            if section == super::BLOG {
                order.recent.push(idx);
            } else {
                order
                    .collections
                    .entry(section.clone())
                    .or_default()
                    .push(idx);
            }
        }
        let latest = |&idx: &usize| Reverse(posts[idx].entry.date);
        order.recent.sort_by_key(latest);
        for (id, members) in &mut order.collections {
            members.sort_by_key(latest);
            // B166. Keep an optional selection in the same order as the full collection.
            let pins: Vec<_> = members
                .iter()
                .copied()
                .filter(|&i| posts[i].entry.pinned)
                .collect();
            if !pins.is_empty() {
                order.pinned.insert(id.clone(), pins);
            }
        }
        for &idx in &order.recent {
            let entry = &posts[idx].entry;
            if entry.protected {
                continue;
            }
            for label in &entry.category {
                order
                    .categories
                    .entry(label.value.clone())
                    .or_default()
                    .push(idx);
            }
            for label in &entry.tags {
                order.tags.entry(label.value.clone()).or_default().push(idx);
            }
            if let Some(series) = &entry.series {
                order
                    .series
                    .entry(series.value.clone())
                    .or_default()
                    .push(idx);
            }
        }
        for parts in order.series.values_mut() {
            parts.sort_by_key(|&idx| {
                let p = &posts[idx].entry;
                (
                    p.series_order.is_none(),
                    p.series_order,
                    p.date.is_none(),
                    p.date,
                )
            });
        }
        order.index = folders::Index::build(posts, &order.recent, settings, blog_url);
        order
    }

    fn select(&self, scope: Scope<'_>, searching: bool) -> Option<&[usize]> {
        Some(match scope {
            Scope::All => &self.recent,
            Scope::Folder(key) => {
                let folder = self.index.folders.get(key)?;
                if searching {
                    &folder.nested
                } else {
                    &folder.direct
                }
            }
            Scope::Category(name) => match self.categories.get(name) {
                Some(posts) => posts,
                None => {
                    &self
                        .index
                        .folders
                        .get(self.index.aliases.get(name)?)?
                        .nested
                }
            },
            Scope::Tag(name) => self.tags.get(name)?,
            Scope::Series(name) => self.series.get(name)?,
        })
    }
}

// B20, B28, B56. The list and adjacent links share the public series order.
#[derive(Default)]
pub struct Series<'a> {
    pub posts: Vec<&'a Entry>,
    pub previous: Option<&'a Entry>,
    pub next: Option<&'a Entry>,
}

pub struct Page<'a> {
    pub heading: String,
    pub entries: Vec<&'a Entry>,
    pub excerpts: BTreeMap<&'a str, String>,
    pub pagination: Pagination,
}

// B26. 제목·태그로 충분한 검색은 본문을 렌더링하지 않는다.
#[derive(Default)]
pub(super) struct Search {
    fields: OnceLock<Vec<String>>,
    body: OnceLock<(String, String)>,
}

struct Hit<'a> {
    entry: &'a Entry,
    body: Option<(&'a str, &'a str)>,
}

impl Post {
    // B164. Cache plain display data, never a rendered document or any image bytes.
    fn preview(&self, catalog: &Catalog) -> minijinja::Value {
        self.preview
            .get_or_init(|| {
                let (description, image) = crate::markdown::card_preview(
                    &self.markdown,
                    &self.source,
                    catalog,
                    &self.images,
                    self.description.as_deref(),
                    self.cover_image.as_deref(),
                );
                let tags: Vec<_> = self.entry.tags.iter().map(|tag| &tag.name).collect();
                minijinja::context! {
                    title => self.entry.title, url => self.entry.url, pinned => self.entry.pinned,
                    tags, description, image
                }
            })
            .clone()
    }

    fn search<'a>(&'a self, catalog: &Catalog, terms: &[&str]) -> Option<Hit<'a>> {
        let entry = &self.entry;
        let fields = self.search.fields.get_or_init(|| {
            let mut fields = vec![entry.title.to_lowercase()];
            if !entry.protected {
                fields.extend(entry.tags.iter().map(|tag| tag.name.to_lowercase()));
            }
            fields
        });
        let mut first = usize::MAX;
        let mut body = None;
        for &term in terms {
            if fields.iter().any(|field| field.contains(term)) {
                continue;
            }
            if entry.protected {
                return None;
            }
            let (text, folded) = self.search.body.get_or_init(|| {
                let text = crate::markdown::search_text(&self.markdown, &self.source, catalog);
                let folded = text.to_lowercase();
                (text, folded)
            });
            first = first.min(folded.find(term)?);
            body = Some((text.as_str(), &folded[..first]));
        }
        Some(Hit { entry, body })
    }
}

// 현재 페이지에 한해 소문자로 바꾼 문자열의 일치 위치를 문자 단위로 계산한다.
fn excerpt(text: &str, before: &str) -> String {
    let start = before.chars().count().saturating_sub(35);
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

impl Catalog {
    fn selected(&self, positions: &[usize]) -> Vec<&Entry> {
        positions
            .iter()
            .map(|&idx| &self.posts[idx].entry)
            .collect()
    }

    pub fn entries(&self) -> Vec<&Entry> {
        self.selected(&self.order.recent)
    }

    // B86. Use the menu index, which omits private, draft and protected posts.
    pub fn has_category(&self, path: &str) -> bool {
        self.order.categories.contains_key(path) || self.order.index.aliases.contains_key(path)
    }

    pub fn has_folder(&self, key: &str) -> bool {
        !key.is_empty()
            && (self.order.index.folders.contains_key(key) || self.moved_folder(key).is_some())
    }

    // B187. Never redirect to a folder with only private, draft or locked entries.
    pub fn moved_folder(&self, key: &str) -> Option<String> {
        if key.is_empty() || self.order.index.folders.contains_key(key) {
            return None;
        }
        self.sections
            .moved_folder(key)
            .filter(|k| self.order.index.folders.contains_key(k))
    }

    // B161. Keep old links in Markdown valid without making a category a directory.
    pub fn folder_alias(&self, path: &str) -> Option<&str> {
        self.order.index.aliases.get(path).map(String::as_str)
    }

    // B156. The list index only contains published entries of the requested section.
    pub fn collection(&self, section: &str) -> impl Iterator<Item = &Post> {
        self.order
            .collections
            .get(section)
            .into_iter()
            .flatten()
            .map(|&idx| &self.posts[idx])
    }

    // B164. Reuse the collection order. A share cookie never changes the home cards.
    pub fn collection_preview(
        &self,
        id: &str,
        limit: usize,
        pinned: bool,
    ) -> Option<minijinja::Value> {
        let section = self.sections.get(id)?;
        let index = if pinned {
            &self.order.pinned
        } else {
            &self.order.collections
        };
        let items: Vec<_> = index
            .get(id)?
            .iter()
            .map(|&i| &self.posts[i])
            .filter(|post| !post.entry.protected)
            .take(limit)
            .map(|post| post.preview(self))
            .collect();
        (!items.is_empty()).then(|| minijinja::context! { section, items })
    }

    pub fn series(&self, entry: &Entry) -> Series<'_> {
        let Some(positions) = entry
            .series
            .as_ref()
            .and_then(|label| self.order.series.get(&label.value))
        else {
            return Series::default();
        };
        let posts = self.selected(positions);
        let Some(index) = posts.iter().position(|post| post.url == entry.url) else {
            return Series::default();
        };
        Series {
            previous: index.checked_sub(1).map(|i| posts[i]),
            next: posts.get(index + 1).copied(),
            posts,
        }
    }

    pub fn page(&self, filter: &Filter, per_page: usize) -> Option<Page<'_>> {
        let scope = filter.select()?;
        let searching = !filter.q.trim().is_empty();
        let positions = self.order.select(scope, searching)?;
        let heading = match scope {
            Scope::Folder(key) => self
                .order
                .index
                .folders
                .get(key)?
                .trail
                .iter()
                .map(|item| item.name.as_str())
                .collect::<Vec<_>>()
                .join(" / "),
            _ => scope.heading(),
        };
        if !searching {
            let pagination = filter.paginate(self.blog_url(), positions.len(), per_page)?;
            return Some(Page {
                entries: self.selected(&positions[pagination.range.clone()]),
                heading,
                pagination,
                excerpts: BTreeMap::new(),
            });
        }
        let query = filter.q.to_lowercase();
        let terms: Vec<_> = query.split_whitespace().collect();
        let hits: Vec<_> = positions
            .iter()
            .filter_map(|&idx| self.posts[idx].search(self, &terms))
            .collect();
        let pagination = filter.paginate(self.blog_url(), hits.len(), per_page)?;
        let mut entries = Vec::with_capacity(pagination.range.len());
        let mut excerpts = BTreeMap::new();
        for hit in &hits[pagination.range.clone()] {
            entries.push(hit.entry);
            if let Some((text, before)) = hit.body {
                excerpts.insert(hit.entry.url.as_str(), excerpt(text, before));
            }
        }
        Some(Page {
            entries,
            excerpts,
            heading,
            pagination,
        })
    }
}
