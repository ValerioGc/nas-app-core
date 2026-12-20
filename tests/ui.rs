use super::*;
use axum::http::StatusCode;
use std::path::PathBuf;

fn interface(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("nas-app-core-ui-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("assets")).expect("folder");
    std::fs::write(folder.join("index.html"), "<main></main>").expect("index");
    std::fs::write(folder.join("assets/app-1a2b.js"), "export {}").expect("asset");
    std::fs::write(folder.join("assets/app-1a2b.js.gz"), "gzip copy").expect("gzip copy");
    folder
}

fn header(response: &Response, name: header::HeaderName) -> String {
    response.headers()[name]
        .to_str()
        .expect("header")
        .to_owned()
}

#[tokio::test]
async fn serves_the_interface_and_nothing_outside_it() {
    let folder = interface("files");

    let index = serve_static(&folder, "/", &HeaderMap::new()).await;
    assert_eq!(index.status(), StatusCode::OK);
    assert_eq!(
        header(&index, header::CONTENT_TYPE),
        "text/html; charset=utf-8"
    );
    assert_eq!(header(&index, header::CACHE_CONTROL), "no-cache");

    let asset = serve_static(&folder, "/assets/app-1a2b.js", &HeaderMap::new()).await;
    assert_eq!(asset.status(), StatusCode::OK);
    assert_eq!(
        header(&asset, header::CACHE_CONTROL),
        "public, max-age=31536000, immutable"
    );

    assert_eq!(
        serve_static(&folder, "/api", &HeaderMap::new())
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        serve_static(&folder, "/api/rules", &HeaderMap::new())
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        serve_static(&folder, "/missing.css", &HeaderMap::new())
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        serve_static(&folder, "/../secret", &HeaderMap::new())
            .await
            .status(),
        StatusCode::BAD_REQUEST
    );
    std::fs::remove_dir_all(&folder).expect("cleanup");
}

async fn fetch(folder: &Path, path: &str, accepted: &str) -> (Option<String>, String) {
    let mut headers = HeaderMap::new();
    headers.insert(header::ACCEPT_ENCODING, accepted.parse().expect("header"));
    let response = serve_static(folder, path, &headers).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(header(&response, header::VARY), "accept-encoding");
    let encoding = response
        .headers()
        .get(header::CONTENT_ENCODING)
        .map(|value| value.to_str().expect("encoding").to_owned());
    let body = axum::body::to_bytes(response.into_body(), 1024)
        .await
        .expect("body");
    (encoding, String::from_utf8_lossy(&body).into_owned())
}

#[tokio::test]
async fn sends_the_gzip_copy_only_to_a_browser_that_takes_it() {
    let folder = interface("gzip");
    let script = "/assets/app-1a2b.js";

    for accepted in ["gzip", "br, GZIP;q=0.5", "deflate,gzip"] {
        let answer = fetch(&folder, script, accepted).await;
        assert_eq!(answer, (Some("gzip".to_owned()), "gzip copy".to_owned()));
    }
    for accepted in ["identity", "br", "gzip;q=0", "gzip;q=0.0", "gzip;q=high"] {
        let answer = fetch(&folder, script, accepted).await;
        assert_eq!(answer, (None, "export {}".to_owned()), "{accepted}");
    }
    let index = fetch(&folder, "/", "gzip").await;
    assert_eq!(index, (None, "<main></main>".to_owned()));
    std::fs::remove_dir_all(&folder).expect("cleanup");
}
