//! `GET /edit` + `GET /edit/{file}` router-level tests (issue #114). `app()`
//! builds the router with a token, so every `200` here also proves the
//! editor sits outside the bearer layer.

use super::*;

const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; \
     img-src 'self' blob: data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// Every allow-listed file and the content type it must be served with.
const FILES: &[(&str, &str)] = &[
    ("api.js", "text/javascript; charset=utf-8"),
    ("app.js", "text/javascript; charset=utf-8"),
    ("build.js", "text/javascript; charset=utf-8"),
    ("codemirror.min.js", "text/javascript; charset=utf-8"),
    ("editor-pane.js", "text/javascript; charset=utf-8"),
    ("editor.css", "text/css; charset=utf-8"),
    ("files-ui.js", "text/javascript; charset=utf-8"),
    ("sample.js", "text/javascript; charset=utf-8"),
    ("sha256.js", "text/javascript; charset=utf-8"),
    ("store.js", "text/javascript; charset=utf-8"),
    ("token.js", "text/javascript; charset=utf-8"),
    ("toolbar.js", "text/javascript; charset=utf-8"),
    ("workspace.js", "text/javascript; charset=utf-8"),
];

fn get(uri: &str) -> Request<Body> {
    Request::builder()
        .method("GET")
        .uri(uri)
        .body(Body::empty())
        .unwrap()
}

async fn assert_served(app: &Router, uri: &str, content_type: &str) -> Bytes {
    let (status, response) = send(app, get(uri)).await;
    assert_eq!(status, StatusCode::OK, "{uri}");
    let headers = response.headers().clone();
    assert_eq!(headers[header::CONTENT_TYPE], content_type, "{uri}");
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff", "{uri}");
    assert_eq!(headers[header::CONTENT_SECURITY_POLICY], CSP, "{uri}");
    assert_eq!(headers[header::CACHE_CONTROL], "no-cache", "{uri}");
    let body = body_bytes(response).await;
    assert!(!body.is_empty(), "{uri} is empty");
    body
}

#[tokio::test]
async fn editor_page_is_public_html_loading_the_app_module() {
    let (app, _) = app();

    let body = assert_served(&app, "/edit", "text/html; charset=utf-8").await;

    let page = String::from_utf8(body.to_vec()).unwrap();
    assert!(page.starts_with("<!doctype html>"));
    assert!(page.contains(r#"src="/edit/app.js""#));
    assert!(page.contains(r#"href="/edit/editor.css""#));
}

#[tokio::test]
async fn every_allow_listed_file_is_public_with_its_content_type() {
    let (app, _) = app();

    for (name, content_type) in FILES {
        assert_served(&app, &format!("/edit/{name}"), content_type).await;
    }
}

#[tokio::test]
async fn files_outside_the_allow_list_are_not_found() {
    let (app, _) = app();

    for uri in [
        "/edit/index.html",
        "/edit/missing.js",
        "/edit/..%2Flanding.html",
        "/edit/sub/app.js",
        "/edit/APP.JS",
    ] {
        assert_eq!(send(&app, get(uri)).await.0, StatusCode::NOT_FOUND, "{uri}");
    }
}

#[tokio::test]
async fn editor_routes_are_get_only() {
    let (app, _) = app();

    for uri in ["/edit", "/edit/app.js"] {
        let post = authorized("POST", uri).body(Body::empty()).unwrap();
        assert_eq!(
            send(&app, post).await.0,
            StatusCode::METHOD_NOT_ALLOWED,
            "{uri}"
        );
    }
}
