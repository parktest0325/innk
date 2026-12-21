//! B96. Only a theme's public assets tree is reachable here.
use crate::files;
use axum::{
    body::Body,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use flate2::{Compression, write::GzEncoder};
use std::{
    io::{Read, Write},
    path::Path,
};

fn mime(name: &str) -> Option<&'static str> {
    Some(
        match name.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
            "js" | "mjs" => "text/javascript; charset=utf-8",
            "css" => "text/css; charset=utf-8",
            "json" => "application/json",
            "gltf" => "model/gltf+json",
            "glb" => "model/gltf-binary",
            "bin" => "application/octet-stream",
            "ktx2" => "image/ktx2",
            "woff" => "font/woff",
            "woff2" => "font/woff2",
            "ttf" => "font/ttf",
            "otf" => "font/otf",
            "svg" => "image/svg+xml",
            "webp" => "image/webp",
            "png" => "image/png",
            "avif" => "image/avif",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "ico" => "image/x-icon",
            "mp3" => "audio/mpeg",
            "wav" => "audio/wav",
            "ogg" => "audio/ogg",
            "m4a" => "audio/mp4",
            "glsl" | "vert" | "frag" => "text/plain; charset=utf-8",
            _ => return None,
        },
    )
}

fn gzip(headers: &HeaderMap) -> bool {
    headers
        .get_all(header::ACCEPT_ENCODING)
        .iter()
        .filter_map(|h| h.to_str().ok())
        .flat_map(|h| h.split(','))
        .any(|part| {
            let mut fields = part.split(';').map(str::trim);
            fields
                .next()
                .is_some_and(|v| v.eq_ignore_ascii_case("gzip"))
                && fields.all(|v| {
                    v.strip_prefix("q=")
                        .and_then(|q| q.parse::<f32>().ok())
                        .is_some_and(|q| q > 0. && q <= 1.)
                })
        })
}

pub fn serve(root: &Path, name: &str, headers: &HeaderMap) -> Option<Response> {
    if name.split('/').any(|p| {
        p.is_empty()
            || p.starts_with('.')
            || p.ends_with(['.', ' '])
            || p.contains(['\\', ':'])
            || p.chars().any(char::is_control)
    }) {
        return None;
    }
    let mime = mime(name)?;
    let file = files::open_file(root, &root.join("assets").join(name))?;
    let meta = file.metadata().ok()?;
    let (etag, matched) = files::validator(&meta, headers)?;
    let size = meta.len();
    let compress = (mime.starts_with("text/") || mime.ends_with("json") || mime == "image/svg+xml")
        && (512..=2 * 1024 * 1024).contains(&size)
        && gzip(headers);
    let mut response = if matched {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        let (body, length) = if compress {
            let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
            std::io::copy(&mut file.take(size), &mut encoder).ok()?;
            encoder.flush().ok()?;
            let data = encoder.finish().ok()?;
            let n = data.len() as u64;
            (Body::from(data), n)
        } else {
            (files::stream_body(file, size), size)
        };
        let mut res = body.into_response();
        res.headers_mut()
            .insert(header::CONTENT_LENGTH, length.into());
        res
    };
    let h = response.headers_mut();
    h.insert(header::CONTENT_TYPE, mime.parse().ok()?);
    h.insert(header::ETAG, etag);
    h.insert(
        header::CACHE_CONTROL,
        "public, no-cache, must-revalidate".parse().ok()?,
    );
    h.insert(header::VARY, "Accept-Encoding".parse().ok()?);
    h.insert("cross-origin-resource-policy", "same-origin".parse().ok()?);
    if compress {
        h.insert(header::CONTENT_ENCODING, "gzip".parse().ok()?);
    }
    Some(response)
}
