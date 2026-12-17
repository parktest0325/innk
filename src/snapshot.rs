//! [B73](../docs/implementation/b73.md) · [B84](../docs/implementation/b84.md)
//! Keep the attachment inside the already authorized HTML response. The theme
//! renders only a unique placeholder, never the contents of the archive.
use axum::{
    body::{Body, Bytes},
    http::header,
    response::{Html, IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::stream;
use std::{
    collections::VecDeque,
    fs::File,
    io::{self, Read, Seek},
    path::Path,
};
use tokio::io::AsyncReadExt;
use uuid::Uuid;

const SIGNATURE: &[u8] = b"<!-- INN Wayback v3 -->";
// All but the final Base64 block must be divisible by three.
const CHUNK: usize = 48 * 1024;

pub struct Snapshot {
    slot: String,
    file: File,
    len: u64,
}

impl Snapshot {
    pub const PREFIX: &str = "data:application/octet-stream;base64,";

    pub fn open(source: &Path) -> Option<Self> {
        if !source.ends_with("index.md") {
            return None;
        }
        let path = source.with_file_name("snapshot.html");
        if !path.symlink_metadata().ok()?.is_file() {
            return None;
        }
        let mut file = File::open(path).ok()?;
        let len = file.metadata().ok()?.len();
        let mut signature = [0; SIGNATURE.len()];
        file.read_exact(&mut signature).ok()?;
        if signature != SIGNATURE {
            return None;
        }
        file.rewind().ok()?;
        Some(Self {
            slot: format!("{}{}", Self::PREFIX, Uuid::new_v4()),
            file,
            len,
        })
    }

    pub fn slot(&self) -> &str {
        &self.slot
    }
}

enum Part {
    Html(Bytes),
    Archive(tokio::fs::File, u64),
}

// A custom theme may omit the body or reorder projects. Only fill a slot that
// survived rendering, using the same file handle that passed the signature check.
pub fn html(page: String, snapshots: impl IntoIterator<Item = Snapshot>) -> Response {
    let mut slots: Vec<_> = snapshots
        .into_iter()
        .filter_map(|s| page.find(s.slot()).map(|at| (at, s)))
        .collect();
    if slots.is_empty() {
        return Html(page).into_response();
    }
    slots.sort_unstable_by_key(|(at, _)| *at);
    let page = Bytes::from(page);
    let mut parts = VecDeque::new();
    let mut offset = 0;
    for (at, snapshot) in slots {
        parts.push_back(Part::Html(page.slice(offset..at + Snapshot::PREFIX.len())));
        parts.push_back(Part::Archive(snapshot.file.into(), snapshot.len));
        offset = at + snapshot.slot.len();
    }
    parts.push_back(Part::Html(page.slice(offset..)));
    let body = stream::try_unfold(parts, |mut parts| async move {
        let next = match parts.pop_front() {
            None => return Ok::<_, io::Error>(None),
            Some(Part::Html(bytes)) => bytes,
            Some(Part::Archive(mut file, remaining)) => {
                let size = remaining.min(CHUNK as u64);
                let mut buf = vec![0; size as usize];
                file.read_exact(&mut buf).await?;
                if remaining > size {
                    parts.push_front(Part::Archive(file, remaining - size));
                }
                Bytes::from(STANDARD.encode(buf))
            }
        };
        Ok(Some((next, parts)))
    });
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        Body::from_stream(body),
    )
        .into_response()
}
