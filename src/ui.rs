//! The built interface of an app, served from its folder for every path outside the API.

use axum::{
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use std::path::{Component, Path};

/// Whether the browser takes a gzip answer. A weight of zero refuses it.
fn accepts_gzip(headers: &HeaderMap) -> bool {
    headers
        .get_all(header::ACCEPT_ENCODING)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|item| {
            let (coding, weight) = item.split_once(';').unwrap_or((item, "q=1"));
            coding.trim().eq_ignore_ascii_case("gzip")
                && weight
                    .trim()
                    .strip_prefix("q=")
                    .and_then(|weight| weight.parse::<f32>().ok())
                    .is_some_and(|weight| weight > 0.0)
        })
}

/// The gzip copy the package keeps beside a file, when the browser takes it and it is there.
async fn compressed(file: &Path, headers: &HeaderMap) -> Option<Vec<u8>> {
    if !accepts_gzip(headers) {
        return None;
    }
    let mut copy = file.as_os_str().to_owned();
    copy.push(".gz");
    tokio::fs::read(copy).await.ok()
}

/// Answers `path` with the file under `ui_dir`, `index.html` for `/`. The API is never a file, and
/// a path that leaves the folder is refused. `headers`, those of the request, say whether the gzip
/// copy of the file can be sent.
pub async fn serve_static(ui_dir: &Path, path: &str, headers: &HeaderMap) -> Response {
    if path.starts_with("/api/") || path == "/api" {
        return StatusCode::NOT_FOUND.into_response();
    }
    let requested = if path == "/" {
        "index.html"
    } else {
        path.strip_prefix('/').unwrap_or(path)
    };
    let relative = Path::new(requested);
    if !relative
        .components()
        .all(|component| matches!(component, Component::Normal(_)))
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let file = ui_dir.join(relative);
    let mime = match file
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
    {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    };
    // Hashed assets are cached for good, every other file is revalidated.
    let cache = if requested.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let gzip = compressed(&file, headers).await;
    let encoded = gzip.is_some();
    let bytes = match gzip {
        Some(bytes) => bytes,
        None => match tokio::fs::read(&file).await {
            Ok(bytes) => bytes,
            Err(_) => return StatusCode::NOT_FOUND.into_response(),
        },
    };
    let mut response = (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, cache),
            (header::VARY, "accept-encoding"),
        ],
        bytes,
    )
        .into_response();
    if encoded {
        response
            .headers_mut()
            .insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
    }
    response
}

#[cfg(test)]
#[path = "../tests/ui.rs"]
mod tests;
