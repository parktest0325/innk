//! B156. An ordered site menu and the corresponding top-level content roots.
//! The blog owns every path that does not belong to a declared collection.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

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
}

#[derive(Debug, Serialize)]
pub struct Section {
    pub id: String,
    pub label: String,
    pub heading: String,
    pub layout: Layout,
    pub url: String,
}

#[derive(Clone, Deserialize)]
#[serde(try_from = "Vec<Definition>")]
pub struct Sections(Arc<Index>);

struct Index {
    ordered: Vec<Section>,
    positions: BTreeMap<String, usize>,
}

fn blog() -> Definition {
    Definition {
        id: BLOG.into(),
        label: "블로그".into(),
        heading: None,
        layout: None,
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
            },
        ])
        .expect("valid built-in content sections")
    }
}

impl TryFrom<Vec<Definition>> for Sections {
    type Error = String;

    fn try_from(mut input: Vec<Definition>) -> Result<Self, String> {
        if !input.iter().any(|s| s.id == BLOG) {
            input.insert(0, blog());
        }
        let mut positions = BTreeMap::new();
        let mut ordered = Vec::with_capacity(input.len());
        for def in input {
            let id = def.id;
            // A single canonical path component, also safe to use as an Axum
            // route and a theme key. Keep system endpoints and menu states apart.
            if !id.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' || c == b'_')
                || matches!(
                    id.as_str(),
                    "home" | "guestbook" | "assets" | "images" | "comments" | "auth"
                )
            {
                return Err("sections.id는 영문 소문자나 숫자로 시작하고 소문자, 숫자, -, _만 쓰는 고유 폴더명이어야 합니다. 예약 주소는 사용할 수 없습니다.".into());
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
            if (layout == Layout::Blog) != (id == BLOG) {
                return Err(
                    "blog 영역은 blog, 나머지 영역은 cards 또는 list 레이아웃을 사용하세요.".into(),
                );
            }
            ordered.push(Section {
                url: format!("/{id}/"),
                id,
                label,
                heading,
                layout,
            });
        }
        Ok(Self(Arc::new(Index { ordered, positions })))
    }
}

impl Sections {
    pub fn all(&self) -> &[Section] {
        &self.0.ordered
    }

    pub fn collections(&self) -> impl Iterator<Item = &Section> {
        self.all().iter().filter(|s| s.id != BLOG)
    }

    pub fn get(&self, id: &str) -> Option<&Section> {
        self.0.positions.get(id).map(|&i| &self.0.ordered[i])
    }

    pub fn blog(&self) -> &Section {
        self.get(BLOG).expect("every site has a blog root")
    }

    // Match a whole top-level folder. A nested folder with the same name
    // remains part of its parent, e.g. notes/projects/demo.md.
    pub fn for_path(&self, relative: &str) -> &Section {
        relative
            .split_once('/')
            .and_then(|(first, _)| self.get(first))
            .unwrap_or_else(|| self.blog())
    }

    pub fn is_content_route(&self, relative: &str) -> bool {
        relative
            .split_once('/')
            .is_some_and(|(id, _)| self.get(id).is_some())
    }
}
