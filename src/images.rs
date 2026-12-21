//! [B87](../docs/implementation/b87.md) · only files referenced by the owning article.
use crate::files::open_file;
use crate::reload::Stamp;
use axum::{
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, Weak},
};

use uuid::Uuid;

// B94. Share only overlapping reads of the same document version.
#[derive(Default)]
struct Verification(Mutex<Option<(Stamp, Weak<OnceLock<bool>>)>>);
impl Verification {
    fn pending(&self, stamp: &Stamp) -> Option<Arc<OnceLock<bool>>> {
        let mut state = self.0.lock().ok()?;
        if let Some((known, weak)) = state.as_ref()
            && stamp == known
            && let Some(active) = weak.upgrade()
        {
            return Some(active);
        }
        let active = Arc::new(OnceLock::new());
        *state = Some((stamp.clone(), Arc::downgrade(&active)));
        Some(active)
    }
}

pub struct Collection {
    verification: Verification,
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
            verification: Verification::default(),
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

    pub fn response(&self, root: &Path, public_request: Option<&HeaderMap>) -> Option<Response> {
        let file = open_file(root, &self.path)?;
        let meta = file.metadata().ok()?;
        let size = meta.len();
        let validator = public_request.and_then(|headers| crate::files::validator(&meta, headers));
        let mut response = crate::files::stream_body(file, size).into_response();
        if let Some((tag, matched)) = validator {
            if matched {
                response = StatusCode::NOT_MODIFIED.into_response();
            }
            let headers = response.headers_mut();
            headers.insert(header::ETAG, tag);
            headers.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, no-cache, must-revalidate"),
            );
        }
        if response.status() != StatusCode::NOT_MODIFIED {
            response
                .headers_mut()
                .insert(header::CONTENT_LENGTH, size.into());
        }
        let headers = response.headers_mut();
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(self.mime));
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

impl Collection {
    pub fn current(&self, root: &Path, source: &Path) -> bool {
        self.verify(root, source).unwrap_or(false)
    }

    fn verify(&self, root: &Path, source: &Path) -> Option<bool> {
        let mut file = open_file(root, source)?;
        let stamp = Stamp::read(&file.metadata().ok()?).ok()?;
        let check = self.verification.pending(&stamp)?;
        let valid = *check.get_or_init(|| {
            let mut hash = Sha256::new();
            io::copy(&mut file, &mut hash).is_ok()
                && <[u8; 32]>::from(hash.finalize()) == self.revision
        });
        Some(valid && Stamp::read(&source.symlink_metadata().ok()?).ok()? == stamp)
    }
}

// B94. A completed verification is never reused across sequential requests.
#[test]
fn b94_overlapping_verification() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let stamp = Stamp::read(&file.as_file().metadata().unwrap()).unwrap();
    let state = Verification::default();
    let first = state.pending(&stamp).unwrap();
    let second = state.pending(&stamp).unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    first.set(true).unwrap();
    drop((first, second));
    assert!(state.pending(&stamp).unwrap().get().is_none());
    file.as_file().set_len(4).unwrap();
    let a = state.pending(&stamp).unwrap();
    let changed = Stamp::read(&file.as_file().metadata().unwrap()).unwrap();
    assert!(!Arc::ptr_eq(&a, &state.pending(&changed).unwrap()));
}
