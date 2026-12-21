//! B87, B94, B96. Common file transport, after caller-specific access checks.
use crate::reload::Stamp;
use axum::{
    body::Body,
    http::{HeaderMap, HeaderValue, header},
};
use futures_util::stream;
use std::{
    fs::File,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::Path,
};
use tokio::io::AsyncReadExt;

pub fn validator(meta: &std::fs::Metadata, request: &HeaderMap) -> Option<(HeaderValue, bool)> {
    let mut hash = DefaultHasher::new();
    Stamp::read(meta).ok()?.hash(&mut hash);
    let tag = format!("\"{:016x}\"", hash.finish());
    let matched = request
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|s| s.split(','))
        .map(str::trim)
        .any(|v| v == "*" || v.strip_prefix("W/").unwrap_or(v) == tag);
    Some((HeaderValue::from_str(&format!("W/{tag}")).ok()?, matched))
}

pub fn stream_body(file: File, size: u64) -> Body {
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
    Body::from_stream(data)
}
// Recheck every directory on the way to the file, even on a cached catalog hit.
pub fn open_file(root: &Path, path: &Path) -> Option<File> {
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
