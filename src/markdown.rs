//! [B01](../docs/features.md#b01) · [B39](../docs/features.md#b39)
use base64::{Engine, engine::general_purpose::STANDARD};
use comrak::{
    Arena, Options,
    adapters::{HeadingAdapter, HeadingMeta},
    nodes::{NodeValue, Sourcepos},
};
use percent_encoding::percent_decode_str;
use std::{fmt, fmt::Write, sync::Mutex};
use std::{
    fs,
    path::{Component, Path},
};

use crate::posts::Catalog;
mod highlight;

// B21. 같은 렌더링 단계에서 앵커와 테마용 목차를 만든다.
pub struct Document {
    pub html: String,
    pub toc: Vec<Heading>,
    pub summary: String,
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
    // B73. Only render() can create this URL. User-provided data URLs never reach this formatter.
    NodeValue::Link(ref link) => |context, node, entering| {
        if !link.url.starts_with(SNAPSHOT_PREFIX) {
            return comrak::html::format_node_default(context, node, entering);
        }
        if entering {
            write!(context, "<a download=\"snapshot.html\" href=\"{}\">", link.url)?;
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

// B26. 화면에서 제외되는 링크, 이미지 경로와 HTML 주석은 검색에 사용하지 않는다.
pub fn search_text(body: &str, source: &Path, catalog: &Catalog) -> String {
    let arena = Arena::new();
    let root = comrak::parse_document(&arena, body, &options());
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
    for node in omit {
        node.detach();
    }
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

pub fn render(body: &str, source: &Path, catalog: &Catalog) -> Document {
    let options = options();

    let arena = Arena::new();
    let root = comrak::parse_document(&arena, body, &options);
    let mut omit = Vec::new();
    let mut attached = false;
    for node in root.descendants() {
        match &mut node.data_mut().value {
            // B73. Authorize the article before reading its single, adjacent offline snapshot.
            NodeValue::Link(link) if link.url == "./snapshot.html" => {
                if !attached && let Some(data) = inline_snapshot(source) {
                    link.url = data;
                    attached = true;
                } else {
                    omit.push(node);
                }
            }
            NodeValue::Link(link) => match resolve(&link.url, source, catalog) {
                Some(url) => link.url = url,
                None => omit.push(node),
            },
            NodeValue::Image(image) => match inline_image(&image.url, source) {
                Some(data) => image.url = data,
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
    let summary = summary.trim().chars().take(160).collect();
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
    }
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
    let path = percent_decode_str(path).decode_utf8().ok()?;
    let url = match path.as_ref() {
        "/" | "/blog/" | "/rss.xml" | "/projects/" | "/guestbook/" => path.as_ref(),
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

// B73. Never serve archived HTML from the site's origin or resolve a caller-specified file.
const SNAPSHOT_PREFIX: &str = "data:application/octet-stream;base64,";

fn inline_snapshot(source: &Path) -> Option<String> {
    use std::io::Read;
    const MAX: u64 = 12 * 1024 * 1024;
    if !source.ends_with("index.md") {
        return None;
    }
    let path = source.with_file_name("snapshot.html");
    let metadata = path.symlink_metadata().ok()?;
    if !metadata.is_file() || metadata.len() > MAX {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if !bytes.starts_with(b"<!-- INN Wayback v3 -->") || bytes.len() as u64 > MAX {
        return None;
    }
    let mut result = SNAPSHOT_PREFIX.to_owned();
    STANDARD.encode_string(bytes, &mut result);
    Some(result)
}

// B19. 글 폴더의 이미지 또는 단일 파일 전용 .assets 폴더만 읽는다.
fn inline_image(name: &str, source: &Path) -> Option<String> {
    let decoded = percent_decode_str(name).decode_utf8().ok()?;
    let name = decoded.strip_prefix("./").unwrap_or(&decoded);
    let parts: Vec<_> = name.split('/').collect();
    if parts.iter().any(|s| {
        s.is_empty() || s.starts_with('.') || s.contains(['\\', ':']) || s.ends_with([' ', '.'])
    }) {
        return None;
    }
    if source.ends_with("index.md") {
        if parts.len() > 1 && parts[0] != "images" {
            return None;
        }
    } else if parts.len() < 2
        || parts[0] != source.with_extension("assets").file_name()?.to_str()?
    {
        return None;
    }
    let mime = match name.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "png" => "png",
        "jpg" | "jpeg" => "jpeg",
        "gif" => "gif",
        "webp" => "webp",
        "svg" => "svg+xml",
        _ => return None,
    };
    let mut file = source.parent()?.to_owned();
    for part in &parts[..parts.len() - 1] {
        file.push(part);
        if !file.symlink_metadata().ok()?.is_dir() {
            return None;
        }
    }
    file.push(parts.last()?);
    if !file.symlink_metadata().ok()?.is_file() {
        return None;
    }
    Some(format!(
        "data:image/{mime};base64,{}",
        STANDARD.encode(fs::read(file).ok()?)
    ))
}
