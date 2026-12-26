//! [B02](../docs/features.md#b02)
pub mod assets;
use anyhow::{Context, Result, ensure};
use minijinja::{Environment, UndefinedBehavior, Value};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub struct Theme {
    pub dir: PathBuf,
    pub inherited: Option<PathBuf>,
    pub asset_policy: bool,
    templates: Environment<'static>,
    pub css: String,
    pub posts_per_page: usize,
    pub folder_navigation: bool,
    pub article_js: Option<axum::body::Bytes>,
    pub share_image: Option<axum::body::Bytes>,
    pub favicon: Option<axum::body::Bytes>,
}

// B06, B14. 메뉴 표시 설정은 글의 주소나 분류를 변경하지 않는다.
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Settings {
    extends_default: bool,
    options: std::collections::BTreeMap<String, toml::Value>,
    folder_navigation: bool,
    category_depth: usize,
    category_collapsible: bool,
    category_default_open: bool,
    // B29, B30. 기존 테마는 설정이 없으면 전체 목록을 그대로 받는다.
    posts_per_page: usize,
    tag_limit: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            extends_default: false,
            options: Default::default(),
            folder_navigation: false,
            category_depth: 0,
            category_collapsible: true,
            category_default_open: true,
            posts_per_page: 0,
            tag_limit: 0,
        }
    }
}

// B96. Nested partial names are relative to templates/, never public routes.
fn load_templates(
    env: &mut Environment<'static>,
    dir: &Path,
    prefix: &str,
    nested: bool,
) -> Result<()> {
    for file in fs::read_dir(dir).with_context(|| dir.display().to_string())? {
        let file = file?;
        let name = file.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let key = format!("{prefix}{name}");
        if nested && file.file_type()?.is_dir() {
            load_templates(env, &file.path(), &format!("{key}/"), true)?;
        } else if file.file_type()?.is_file() && name.ends_with(".html") {
            env.add_template_owned(key, fs::read_to_string(file.path())?)?;
        }
    }
    Ok(())
}

impl Theme {
    pub fn set_world(&mut self, world: &crate::world::Settings) {
        self.templates
            .add_global("world_protocol", world.protocol());
        self.templates
            .add_global("world", Value::from_serialize(world));
    }

    // B41. 실제로 서비스할 추가 화면도 배포 전에 확인한다.
    pub fn check_pages(&self, guestbook: bool, sections: &crate::sections::Sections) -> Result<()> {
        for section in sections.collections() {
            self.templates
                .get_template(&self.collection_template(&section.id))?;
        }
        if guestbook {
            self.templates.get_template("guestbook.html")?;
        }
        Ok(())
    }

    // B156. The same ordered menu is available on every page, including
    // inherited themes and freshly loaded templates.
    pub fn set_sections(&mut self, sections: &crate::sections::Sections) {
        self.templates.add_global(
            "content_sections",
            Value::from_serialize(sections.all().iter().filter(|s| s.menu).collect::<Vec<_>>()),
        );
        self.templates
            .add_global("blog_section", Value::from_serialize(sections.blog()));
    }

    pub fn collection_template(&self, id: &str) -> String {
        let custom = format!("sections/{id}.html");
        if self.templates.get_template(&custom).is_ok() {
            return custom;
        }
        // B12. A previously overridden projects.html still owns /projects/.
        if id == "projects" && self.templates.get_template("projects.html").is_ok() {
            "projects.html".into()
        } else {
            "collection.html".into()
        }
    }

    pub fn set_features(&mut self, features: crate::storage::Features) {
        self.templates
            .add_global("features", Value::from_serialize(features));
    }

    pub fn load(dir: &Path) -> Result<Self> {
        let mut templates = Environment::new();
        templates.set_undefined_behavior(UndefinedBehavior::Strict);
        let path = dir.join("theme.toml");
        let settings: Settings = if path.try_exists()? {
            toml::from_str(&fs::read_to_string(path)?)?
        } else {
            Settings::default()
        };
        let inherited = if settings.extends_default {
            let base = dir.parent().context("기본 테마 경로 누락")?.join("default");
            ensure!(base != dir, "기본 테마를 상속할 수 없습니다");
            load_templates(&mut templates, &base, "", false)?;
            Some(base)
        } else {
            None
        };
        templates.add_global("options", Value::from_serialize(settings.options));
        templates.add_global(
            "world",
            Value::from_serialize(crate::world::Settings::default()),
        );
        templates.add_global(
            "world_protocol",
            crate::world::Settings::default().protocol(),
        );
        templates.add_global("folder_navigation", settings.folder_navigation);
        templates.add_global("category_depth", settings.category_depth);
        templates.add_global("category_collapsible", settings.category_collapsible);
        templates.add_global("category_default_open", settings.category_default_open);
        templates.add_global("tag_limit", settings.tag_limit);
        // B32, B33, B35, B87. 현재 테마가 제공하는 지정된 파일만 읽는다.
        let resolve = |name: &str| {
            let path = dir.join(name);
            if !path.exists()
                && let Some(base) = &inherited
            {
                return base.join(name);
            }
            path
        };
        let optional = |name: &str| -> Result<Option<axum::body::Bytes>> {
            let path = resolve(name);
            if !path.try_exists()? || !path.symlink_metadata()?.is_file() {
                return Ok(None);
            }
            Ok(Some(fs::read(path)?.into()))
        };
        let article_js = optional("article.js")?;
        let share_image = optional("share.png")?;
        let favicon = optional("favicon.svg")?;
        templates.add_global("has_favicon", favicon.is_some());
        templates.add_global("has_article_js", article_js.is_some());
        templates.add_global("has_share_image", share_image.is_some());
        let nested = dir.join("templates");
        let has_nested = nested.symlink_metadata().is_ok_and(|m| m.is_dir());
        load_templates(&mut templates, dir, "", false)?;
        if has_nested {
            load_templates(&mut templates, &nested, "", true)?;
        }
        for name in ["home.html", "index.html", "post.html", "unlock.html"] {
            templates.get_template(name)?;
        }
        let css = resolve("style.css");
        let css = if has_nested && !css.try_exists()? {
            String::new()
        } else {
            ensure!(css.symlink_metadata()?.is_file(), "테마 CSS 파일 오류");
            fs::read_to_string(css)?
        };
        let mut theme = Self {
            dir: dir.to_owned(),
            templates,
            css,
            asset_policy: dir.join("assets").is_dir(),
            inherited,
            posts_per_page: settings.posts_per_page,
            folder_navigation: settings.folder_navigation,
            article_js,
            share_image,
            favicon,
        };
        theme.set_sections(&crate::sections::Sections::default());
        Ok(theme)
    }

    pub fn render(&self, template: &str, data: Value) -> Result<String> {
        Ok(self.templates.get_template(template)?.render(data)?)
    }
}
