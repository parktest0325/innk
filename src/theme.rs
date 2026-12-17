//! [B02](../docs/features.md#b02)
use anyhow::{Context, Result, ensure};
use minijinja::{Environment, UndefinedBehavior, Value};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub struct Theme {
    pub dir: PathBuf,
    templates: Environment<'static>,
    pub css: String,
    pub posts_per_page: usize,
    pub article_js: Option<axum::body::Bytes>,
    pub share_image: Option<axum::body::Bytes>,
    pub favicon: Option<axum::body::Bytes>,
}

// B06, B14. 메뉴 표시 설정은 글의 주소나 분류를 변경하지 않는다.
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Settings {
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
            category_depth: 0,
            category_collapsible: true,
            category_default_open: true,
            posts_per_page: 0,
            tag_limit: 0,
        }
    }
}

impl Theme {
    // B41. 실제로 서비스할 추가 화면도 배포 전에 확인한다.
    pub fn check_pages(&self, guestbook: bool) -> Result<()> {
        self.templates.get_template("projects.html")?;
        if guestbook {
            self.templates.get_template("guestbook.html")?;
        }
        Ok(())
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
        templates.add_global("category_depth", settings.category_depth);
        templates.add_global("category_collapsible", settings.category_collapsible);
        templates.add_global("category_default_open", settings.category_default_open);
        templates.add_global("tag_limit", settings.tag_limit);
        // B32, B33, B35, B87. 현재 테마가 제공하는 지정된 파일만 읽는다.
        let optional = |name: &str| -> Result<Option<axum::body::Bytes>> {
            let path = dir.join(name);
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
        for file in fs::read_dir(dir).with_context(|| dir.display().to_string())? {
            let file = file?;
            let name = file.file_name().to_string_lossy().into_owned();
            if file.file_type()?.is_file() && name.ends_with(".html") {
                templates.add_template_owned(name, fs::read_to_string(file.path())?)?;
            }
        }
        for name in ["home.html", "index.html", "post.html", "unlock.html"] {
            templates.get_template(name)?;
        }
        let css = dir.join("style.css");
        ensure!(css.symlink_metadata()?.is_file(), "테마 CSS 파일 오류");
        Ok(Self {
            dir: dir.to_owned(),
            templates,
            css: fs::read_to_string(css)?,
            posts_per_page: settings.posts_per_page,
            article_js,
            share_image,
            favicon,
        })
    }

    pub fn render(&self, template: &str, data: Value) -> Result<String> {
        Ok(self.templates.get_template(template)?.render(data)?)
    }
}
