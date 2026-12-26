//! [B01](../docs/features.md#b01) · [B39](../docs/features.md#b39)
use comrak::{
    Arena, Options,
    adapters::{HeadingAdapter, HeadingMeta},
    nodes::{Node, NodeValue, Sourcepos},
};
use percent_encoding::percent_decode_str;
use std::{
    collections::BTreeMap,
    path::{Component, Path},
};
use std::{fmt, fmt::Write, sync::Mutex};

use crate::{
    images::{Collection, Image},
    posts::Catalog,
    snapshot::{self, Snapshot},
};
mod highlight;

// B21. 같은 렌더링 단계에서 앵커와 테마용 목차를 만든다.
pub struct Document {
    pub html: String,
    pub toc: Vec<Heading>,
    pub summary: String,
    pub has_snapshot: bool,
}

#[derive(serde::Serialize)]
pub struct Heading {
    level: u8,
    title: String,
    id: String,
}

#[derive(Default)]
struct Headings(Mutex<Vec<Heading>>);

impl HeadingAdapter for Headings {
    fn enter(
        &self,
        out: &mut dyn fmt::Write,
        h: &HeadingMeta,
        _: Option<Sourcepos>,
    ) -> fmt::Result {
        let mut headings = self.0.lock().map_err(|_| fmt::Error)?;
        let id = format!("section-{}", headings.len() + 1);
        write!(out, "<h{} id=\"{id}\">", h.level)?;
        headings.push(Heading {
            level: h.level,
            title: h.content.clone(),
            id,
        });
        Ok(())
    }
    fn exit(&self, out: &mut dyn fmt::Write, h: &HeadingMeta) -> fmt::Result {
        writeln!(out, "</h{}>", h.level)
    }
}

fn options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.strikethrough = true;
    options.extension.tasklist = true;
    options.extension.autolink = true;
    options.extension.link_attributes = true;
    options
}

// B39. 테마에는 검증한 길이만 전달한다. 단위가 없는 정수는 픽셀로 해석한다.
fn image_width(value: &str) -> Option<String> {
    let percent = value.ends_with('%');
    let digits = value
        .strip_suffix('%')
        .or_else(|| value.strip_suffix("px"))
        .unwrap_or(value);
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let number = digits.parse::<u32>().ok()?;
    if number == 0 || (percent && number > 100) {
        return None;
    }
    Some(format!("{number}{}", if percent { "%" } else { "px" }))
}

// B19, B39. render가 허용한 이미지에만 너비 정보를 붙인다.
// 대체 문구는 Comrak의 일반 텍스트 렌더러로 처리한다.
comrak::create_formatter!(ArticleHtml, {
    // B188. Only the validated adjacent capture gets a new-tab link.
    NodeValue::Link(ref link) => |context, node, entering| {
        if !link.url.starts_with(snapshot::PREFIX) {
            return comrak::html::format_node_default(context, node, entering);
        }
        if entering {
            context.write_str("<a target=\"_blank\" rel=\"noopener noreferrer\" href=\"")?;
            context.escape_href(&link.url)?;
            context.write_str("\">")?;
        } else {
            context.write_str("</a>")?;
        }
    },
    NodeValue::Image(ref image) => |context, node, entering| {
        if entering {
            context.write_str("<img src=\"")?;
            context.escape_href(&image.url)?;
            context.write_str("\" alt=\"")?;
            return Ok(comrak::html::ChildRendering::Plain);
        }
        context.write_char('"')?;
        if !image.title.is_empty() {
            context.write_str(" title=\"")?;
            context.escape(&image.title)?;
            context.write_char('"')?;
        }
        if let Some(attrs) = &node.data().attrs {
            for name in ["width", "max-width"] {
                if let Some((_, value)) = attrs.pairs.iter().rev().find(|(key, _)| key == name)
                    && let Some(size) = image_width(value)
                {
                    write!(context, " data-{name}=\"{size}\"")?;
                }
            }
            // B59. Never emit arbitrary attributes or CSS from a Markdown document.
            if let Some((_, align)) = attrs.pairs.iter().rev().find(|(key, _)| key == "align")
                && matches!(align.as_str(), "left" | "center" | "right")
            {
                write!(context, " data-align=\"{align}\"")?;
            }
        }
        context.write_str(" />")?;
        // Captions belong only to standalone images, never inside links or inline text.
        if !image.title.is_empty()
            && node.previous_sibling().is_none()
            && node.next_sibling().is_none()
            && node.parent().is_some_and(|p| matches!(p.data().value, NodeValue::Paragraph))
        {
            context.write_str("<span class=\"image-caption\">")?;
            context.escape(&image.title)?;
            context.write_str("</span>")?;
        }
    },
});

// B26, B164. Search and cards must both omit images and links to unlisted content.
fn text_tree<'a>(
    arena: &'a Arena<'a>,
    body: &str,
    source: &Path,
    catalog: &Catalog,
    mut on_image: impl FnMut(&str),
) -> Node<'a> {
    let root = comrak::parse_document(arena, body, &options());
    let mut omit = Vec::new();
    for node in root.descendants() {
        match &node.data().value {
            NodeValue::Link(link) if resolve(&link.url, source, catalog).is_none() => {
                omit.push(node)
            }
            NodeValue::Image(_) => omit.push(node),
            _ => {}
        }
    }
    // B165. Preorder detaches hidden links before we consider any nested images.
    for node in omit {
        if let NodeValue::Image(image) = &node.data().value
            && node.ancestors().any(|parent| std::ptr::eq(parent, root))
        {
            on_image(&image.url);
        }
        node.detach();
    }
    root
}

// B164, B165. Parse once per card. Never open snapshots, read media or turn a
// user-supplied cover name into a URL; only resolved Markdown attachments qualify.
pub fn card_preview(
    body: &str,
    source: &Path,
    catalog: &Catalog,
    images: &Collection,
    description: Option<&str>,
    cover: Option<&str>,
) -> (String, Option<String>) {
    let arena = Arena::new();
    let mut selected = None;
    let mut matched = false;
    let root = text_tree(&arena, body, source, catalog, |src| {
        if matched {
            return;
        }
        if let Some(image) = Image::resolve(src, source) {
            matched = cover.is_none_or(|name| name == image.name);
            if matched || selected.is_none() {
                selected = Some(images.url(&image.name));
            }
        }
    });
    let text = match description {
        Some(text) => text.trim().chars().take(160).collect(),
        None => first_paragraph(root),
    };
    (text, selected)
}

pub fn search_text(body: &str, source: &Path, catalog: &Catalog) -> String {
    let arena = Arena::new();
    let root = text_tree(&arena, body, source, catalog, |_| {});
    let mut text = String::new();
    for node in root.descendants() {
        match &node.data().value {
            NodeValue::Text(s) => text.push_str(s),
            NodeValue::Code(code) => text.push_str(&code.literal),
            NodeValue::CodeBlock(block) => {
                text.push(' ');
                text.push_str(&block.literal);
            }
            NodeValue::SoftBreak | NodeValue::LineBreak | NodeValue::TableCell => text.push(' '),
            value if value.block() => text.push(' '),
            _ => {}
        }
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn render(body: &str, source: &Path, catalog: &Catalog, images: &Collection) -> Document {
    let options = options();

    let arena = Arena::new();
    let root = comrak::parse_document(&arena, body, &options);
    let mut omit = Vec::new();
    let mut has_snapshot = false;
    let mut files = BTreeMap::new();
    for node in root.descendants() {
        match &mut node.data_mut().value {
            // B188. Verify the signature, then render a short, article-scoped URL.
            NodeValue::Link(link) if link.url == snapshot::LINK => {
                if !has_snapshot && Snapshot::open(&catalog.root, source).is_some() {
                    link.url = format!("{}{}", snapshot::PREFIX, images.key);
                    has_snapshot = true;
                    // Older Wayback releases generated a download label. Preserve custom text.
                    if let Some(child) = node.first_child()
                        && child.next_sibling().is_none()
                        && let NodeValue::Text(label) = &mut child.data_mut().value
                        && label.as_ref() == "보관본 내려받기"
                    {
                        *label = "보관본 열기".into();
                    }
                } else {
                    omit.push(node);
                }
            }
            NodeValue::Link(link) => match resolve(&link.url, source, catalog) {
                Some(url) => link.url = url,
                None => omit.push(node),
            },
            // B87. Never load image bytes while formatting an article.
            NodeValue::Image(image) => match Image::resolve(&image.url, source) {
                Some(local) => {
                    image.url = images.url(&local.name);
                    files.insert(local.name.clone(), local);
                }
                None if image.url.starts_with("https://")
                    && catalog.visible_absolute(&image.url) => {}
                None => omit.push(node),
            },
            _ => {}
        }
    }
    for node in omit {
        node.detach();
    }
    let _ = images.files.set(files);
    let summary = first_paragraph(root);
    let mut html = String::new();
    let headings = Headings::default();
    let mut plugins = comrak::options::Plugins::default();
    plugins.render.heading_adapter = Some(&headings);
    plugins.render.codefence_syntax_highlighter = Some(&highlight::Highlighter);
    ArticleHtml::format_document_with_plugins(root, &options, &mut html, &plugins)
        .expect("writing to a String");
    Document {
        html,
        summary,
        toc: headings.0.into_inner().unwrap(),
        has_snapshot,
    }
}

// B188. Match a real Markdown link even after restart. Code examples and plain
// text that merely mention the filename do not register an attachment.
pub fn links_snapshot(body: &str) -> bool {
    let arena = Arena::new();
    let root = comrak::parse_document(&arena, body, &options());
    root.descendants().any(
        |node| matches!(&node.data().value, NodeValue::Link(link) if link.url == snapshot::LINK),
    )
}

fn first_paragraph(root: Node<'_>) -> String {
    // B34. 표시되지 않는 내부 링크를 제거한 다음 첫 문단의 텍스트만 요약에 쓴다.
    let mut summary = String::new();
    for paragraph in root
        .descendants()
        .filter(|n| matches!(n.data().value, NodeValue::Paragraph))
    {
        for node in paragraph.descendants() {
            match &node.data().value {
                NodeValue::Text(text) => summary.push_str(text),
                NodeValue::Code(code) => summary.push_str(&code.literal),
                NodeValue::SoftBreak | NodeValue::LineBreak => summary.push(' '),
                _ => {}
            }
        }
        if !summary.trim().is_empty() {
            break;
        }
    }
    summary.trim().chars().take(160).collect()
}

fn resolve(href: &str, source: &Path, catalog: &Catalog) -> Option<String> {
    if href.starts_with('#') || href.starts_with("mailto:") {
        return Some(href.to_owned());
    }
    if href.starts_with("https://") || href.starts_with("http://") {
        // B81. Omit the whole node, including its label, from HTML, headings, excerpts and search.
        return catalog.visible_absolute(href).then(|| href.to_owned());
    }
    let (path, fragment) = href.split_at(href.find('#').unwrap_or(href.len()));
    // B86. Keep category links independent of the deployment host. Decode the
    // query only after splitting it so an encoded '&' stays part of the label.
    if let Some(query) = path
        .strip_prefix(catalog.blog_url())
        .and_then(|s| s.strip_prefix('?'))
    {
        let mut fields = url::form_urlencoded::parse(query.as_bytes());
        let (key, value) = fields.next()?;
        let visible = match key.as_ref() {
            "category" => catalog.has_category(&value),
            "folder" => catalog.has_folder(&value),
            _ => false,
        };
        return (visible && fields.next().is_none()).then(|| href.to_owned());
    }
    let path = percent_decode_str(path).decode_utf8().ok()?;
    let url = match path.as_ref() {
        "/" | "/rss.xml" | "/guestbook/" => path.as_ref(),
        url if catalog.is_section_url(url) => url,
        absolute if absolute.starts_with('/') => {
            let key = &absolute[1..];
            &catalog
                .get(key)
                .or_else(|| catalog.legacy_post(key))?
                .entry
                .url
        }
        relative => {
            let mut target = source.parent()?.to_owned();
            for part in Path::new(relative).components() {
                match part {
                    Component::Normal(name) => target.push(name),
                    Component::CurDir => {}
                    Component::ParentDir => {
                        target.pop();
                    }
                    _ => return None,
                }
            }
            catalog.link(&target)?
        }
    };
    Some(format!("{url}{fragment}"))
}

// B87. The first request after a restart may be a direct public image URL.
pub fn image_files(body: &str, source: &Path) -> BTreeMap<String, Image> {
    let arena = Arena::new();
    let root = comrak::parse_document(&arena, body, &options());
    root.descendants()
        .filter_map(|node| match &node.data().value {
            NodeValue::Image(image) => Image::resolve(&image.url, source),
            _ => None,
        })
        .map(|image| (image.name.clone(), image))
        .collect()
}
