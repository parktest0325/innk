//! B73, B84, B188. Render a Wayback capture in a separate, sandboxed document.
use axum::{
    Extension,
    http::header,
    response::{IntoResponse, Response},
};
use std::{
    fs::File,
    io::{Read, Seek},
    path::Path,
};

const SIGNATURE: &[u8] = b"<!-- INN Wayback v3 -->";
pub const LINK: &str = "./snapshot.html";
pub const PREFIX: &str = "/_inn/snapshot/";
pub const ROUTE: &str = "/_inn/snapshot/{key}";

// This marker travels with the response, so theme policies and development
// reload never turn an archived document into a page of the blog itself.
#[derive(Clone)]
struct Inline;

pub fn is_inline(response: &Response) -> bool {
    response.extensions().get::<Inline>().is_some()
}

pub struct Snapshot {
    file: File,
    len: u64,
}

impl Snapshot {
    pub fn open(root: &Path, source: &Path) -> Option<Self> {
        if !source.ends_with("index.md") {
            return None;
        }
        let mut file = crate::files::open_file(root, &source.with_file_name("snapshot.html"))?;
        let len = file.metadata().ok()?.len();
        let mut signature = [0; SIGNATURE.len()];
        file.read_exact(&mut signature).ok()?;
        if signature != SIGNATURE {
            return None;
        }
        file.rewind().ok()?;
        Some(Self { file, len })
    }

    // B188. Only offline styles, embedded resources and normal user navigation.
    // No scripts, blog origin privileges, forms, frames or network subresources.
    pub fn response(self) -> Response {
        let mut response = (
            Extension(Inline),
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                (header::CONTENT_DISPOSITION, "inline"),
                (header::CACHE_CONTROL, "private, no-store"),
                (
                    header::CONTENT_SECURITY_POLICY,
                    concat!(
                        "sandbox; default-src 'none'; img-src data:; font-src data:; ",
                        "style-src 'unsafe-inline' data:; base-uri 'none'; form-action 'none'; ",
                        "frame-ancestors 'none'"
                    ),
                ),
                (
                    header::HeaderName::from_static("x-robots-tag"),
                    "noindex, nofollow, noarchive",
                ),
                (
                    header::HeaderName::from_static("cross-origin-resource-policy"),
                    "same-origin",
                ),
                (
                    header::HeaderName::from_static("cross-origin-opener-policy"),
                    "same-origin",
                ),
            ],
            crate::files::stream_body(self.file, self.len),
        )
            .into_response();
        response
            .headers_mut()
            .insert(header::CONTENT_LENGTH, self.len.into());
        response
    }
}
