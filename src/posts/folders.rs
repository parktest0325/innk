//! B161. The folder tree follows public URLs. An _index.md alone never creates
//! a menu entry, an article ID, a search result or an image owner.
use super::{Label, Post, Visibility};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path};

pub(crate) const FILENAME: &str = "_index.md";

// B191. The catalog and file watcher agree on traversal. Folder settings
// are processed separately, and underscore-prefixed files remain ignored.
pub(crate) fn content_entry(name: &str, directory: bool) -> bool {
    !name.starts_with('.')
        && (!name.starts_with('_')
            || (directory
                && !name.eq_ignore_ascii_case(FILENAME)
                && !name.to_ascii_lowercase().ends_with(".assets")))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Settings {
    title: Option<String>,
    description: Option<String>,
    #[serde(default)]
    weight: i32,
    #[serde(default = "public")]
    pub(super) visibility: Visibility,
    // Previous ?category= paths can still be used by existing articles and bookmarks.
    #[serde(default)]
    aliases: Vec<String>,
}

pub(super) type SettingsMap = BTreeMap<String, Settings>;

fn public() -> Visibility {
    Visibility::Public
}

pub(super) fn read(path: &Path) -> Result<Option<Settings>> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
        Ok(meta) => ensure!(meta.is_file(), "폴더 설정은 일반 파일이어야 합니다"),
    }
    let text = fs::read_to_string(path)?;
    let (yaml, _) = super::front_matter(&text)?;
    let mut settings: Settings =
        serde_yaml_ng::from_str(yaml).context("폴더 YAML 필드 또는 값 오류")?;
    if let Some(title) = &mut settings.title {
        *title = title.trim().to_owned();
        ensure!(
            !title.is_empty() && !title.chars().any(char::is_control),
            "폴더 제목을 확인하세요"
        );
    }
    for path in &settings.aliases {
        ensure!(
            !path.chars().any(char::is_control)
                && path
                    .split('/')
                    .all(|part| !matches!(part.trim(), "" | "." | "..")),
            "이전 카테고리 경로를 확인하세요"
        );
    }
    Ok(Some(settings))
}

#[derive(Default, Serialize)]
pub(crate) struct Folder {
    pub(super) trail: Vec<Label>,
    children: Vec<Label>,
    description: Option<String>,
    count: usize,
    #[serde(skip)]
    pub(super) direct: Vec<usize>,
    #[serde(skip)]
    pub(super) nested: Vec<usize>,
}

pub(crate) type Folders = BTreeMap<String, Folder>;

#[derive(Default)]
pub(super) struct Index {
    pub(super) folders: Folders,
    pub(super) aliases: BTreeMap<String, String>,
}

impl Index {
    // Walk the actual parent components, not the editable names. A title may
    // contain a slash, and two siblings may have identical display names.
    pub(super) fn build(
        posts: &[Post],
        recent: &[usize],
        settings: &SettingsMap,
        blog_url: &str,
    ) -> Self {
        let mut index = Self::default();
        let folders = &mut index.folders;
        let root = folders.entry(String::new()).or_default();
        root.count = recent.len();
        for &i in recent {
            let key = posts[i].entry.folder.as_str();
            let mut parent = "";
            for end in key.match_indices('/').map(|(i, _)| i).chain([key.len()]) {
                let path = &key[..end];
                if path.is_empty() {
                    continue;
                }
                if !folders.contains_key(path) {
                    let meta = settings.get(path);
                    let name = meta
                        .and_then(|s| s.title.as_deref())
                        .unwrap_or_else(|| path.rsplit('/').next().unwrap());
                    let label = Label::new(blog_url, "folder", name, path);
                    let branch = folders.get_mut(parent).unwrap();
                    let mut trail = branch.trail.clone();
                    trail.push(label.clone());
                    branch.children.push(label);
                    folders.insert(
                        path.to_owned(),
                        Folder {
                            trail,
                            description: meta.and_then(|s| s.description.clone()),
                            ..Folder::default()
                        },
                    );
                }
                let folder = folders.get_mut(path).unwrap();
                folder.nested.push(i);
                folder.count += 1;
                parent = path;
            }
            folders.get_mut(parent).unwrap().direct.push(i);
        }
        for folder in folders.values_mut() {
            folder.children.sort_by_cached_key(|label| {
                let weight = settings.get(&label.value).map_or(0, |s| s.weight);
                (
                    weight == 0,
                    weight,
                    label.name.to_lowercase(),
                    label.value.clone(),
                )
            });
        }
        index
    }

    // A copied alias must not break all pages or silently select one of two folders.
    pub(super) fn resolve_aliases(&mut self, settings: &SettingsMap, check: bool) -> Result<()> {
        for (path, meta) in settings {
            if path.is_empty() || (!check && !self.folders.contains_key(path)) {
                continue;
            }
            for alias in &meta.aliases {
                let key = self
                    .aliases
                    .entry(alias.clone())
                    .or_insert_with(|| path.clone());
                if key != path {
                    ensure!(!check, "여러 폴더에 같은 카테고리 별칭이 있습니다: {alias}");
                    key.clear();
                }
            }
        }
        self.aliases.retain(|_, path| !path.is_empty());
        Ok(())
    }
}
