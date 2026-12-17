//! [B87](../docs/implementation/b87.md) · only files referenced by the owning article.
use axum::{
    body::Body,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use futures_util::stream;
use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io,
    path::{Path, PathBuf},
    sync::OnceLock,
};
use tokio::io::AsyncReadExt;
use uuid::Uuid;

pub struct Collection {
    pub key: String,
    pub revision: [u8; 32],
    pub files: OnceLock<BTreeMap<String, Image>>,
}

impl Collection {
    pub fn new(id: Option<Uuid>, route: &str, text: &str, private: bool, protected: bool) -> Self {
        // Do not publish the comment ID. Moving an article keeps the public image
        // namespace, but a previous public URL stops working when visibility changes.
        let mut key = Sha256::new();
        key.update(b"innk-images-v1\0");
        key.update([private as u8, protected as u8]);
        if let Some(id) = id {
            key.update(id.as_bytes());
        } else {
            key.update(route.as_bytes());
        }
        Self {
            key: format!("{:x}", key.finalize())[..32].to_owned(),
            revision: Sha256::digest(text).into(),
            files: OnceLock::new(),
        }
    }

    pub fn url(&self, name: &str) -> String {
        const ESCAPE: &percent_encoding::AsciiSet = &NON_ALPHANUMERIC
            .remove(b'-')
            .remove(b'_')
            .remove(b'.')
            .remove(b'/');
        format!("/images/{}/{}", self.key, utf8_percent_encode(name, ESCAPE))
    }
}

pub struct Image {
    pub name: String,
    path: PathBuf,
    mime: &'static str,
}

// B19. Resolve Markdown only. The name sent by a client is never a filesystem path.
impl Image {
    pub fn resolve(raw: &str, source: &Path) -> Option<Self> {
        let decoded = percent_decode_str(raw).decode_utf8().ok()?;
        let path = decoded.strip_prefix("./").unwrap_or(&decoded);
        if path.split('/').any(|part| {
            part.is_empty()
                || part.starts_with('.')
                || part.ends_with([' ', '.'])
                || part.contains(['\\', ':'])
                || part.chars().any(char::is_control)
        }) {
            return None;
        }
        let name = if source.ends_with("index.md") {
            if path.contains('/') && !path.starts_with("images/") {
                return None;
            }
            path
        } else {
            let (folder, name) = path.split_once('/')?;
            if folder != source.with_extension("assets").file_name()?.to_str()? {
                return None;
            }
            name
        };
        let mime = match name.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "svg" => "image/svg+xml",
            _ => return None,
        };
        let mut file = source.parent()?.to_owned();
        for part in path.split('/') {
            file.push(part);
            let ty = file.symlink_metadata().ok()?.file_type();
            if !ty.is_dir() && !ty.is_file() {
                return None;
            }
        }
        if !file.is_file() {
            return None;
        }
        Some(Self {
            name: name.to_owned(),
            path: file,
            mime,
        })
    }

    pub fn response(&self, root: &Path) -> Option<Response> {
        let file = open_file(root, &self.path)?;
        let size = file.metadata().ok()?.len();
        let data = stream::try_unfold(
            (tokio::fs::File::from(file), size),
            |(mut file, left)| async move {
                if left == 0 {
                    return Ok::<_, io::Error>(None);
                }
                let n = left.min(64 * 1024);
                let mut buf = vec![0; n as usize];
                file.read_exact(&mut buf).await?;
                Ok(Some((buf, (file, left - n))))
            },
        );
        let mut response = Body::from_stream(data).into_response();
        let headers = response.headers_mut();
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(self.mime));
        headers.insert(header::CONTENT_LENGTH, size.into());
        headers.insert(
            "x-robots-tag",
            HeaderValue::from_static("noindex, nofollow"),
        );
        headers.insert(
            "cross-origin-resource-policy",
            HeaderValue::from_static("same-origin"),
        );
        Some(response)
    }
}

// Recheck every directory on the way to the file, even on a cached catalog hit.
fn open_file(root: &Path, path: &Path) -> Option<File> {
    let mut safe = root.to_owned();
    for part in path.parent()?.strip_prefix(root).ok()?.components() {
        safe.push(part);
        if !safe.symlink_metadata().ok()?.is_dir() {
            return None;
        }
    }
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let file = File::open(path).ok()?;
    file.metadata().ok()?.is_file().then_some(file)
}

pub fn current(root: &Path, source: &Path, revision: &[u8; 32]) -> bool {
    let Some(mut file) = open_file(root, source) else {
        return false;
    };
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash).is_ok() && &<[u8; 32]>::from(hash.finalize()) == revision
}
