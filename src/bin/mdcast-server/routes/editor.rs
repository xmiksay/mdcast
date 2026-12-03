//! `GET /edit` + `GET /edit/{file}` (issue #114) — the browser-only live
//! editor. Static frontend files compiled into the binary from `../editor/`,
//! never server data, so unauthenticated like `/`: the page itself asks for
//! the token and sends it on the `/v1` calls it makes. The workspace lives in
//! the browser's IndexedDB; the server stores nothing per user.

use axum::extract::Path;
use axum::http::StatusCode;
use axum::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS,
};
use axum::response::{IntoResponse, Response};

/// Everything is same-origin: scripts and styles are files under `/edit/`,
/// `connect-src` reaches only this server's `/v1` routes, and `blob:` images
/// are the binary-file previews. No inline script or style — CodeMirror's
/// own styles go through constructed stylesheets (see `editor-pane.js`).
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; \
     img-src 'self' blob: data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

const JS: &str = "text/javascript; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";

const INDEX: &[u8] = include_bytes!("../editor/index.html");

/// The only files `/edit/{file}` serves; any other name is a `404`.
const FILES: &[(&str, &str, &[u8])] = &[
    ("api.js", JS, include_bytes!("../editor/api.js")),
    ("app.js", JS, include_bytes!("../editor/app.js")),
    ("build.js", JS, include_bytes!("../editor/build.js")),
    (
        "codemirror.min.js",
        JS,
        include_bytes!("../editor/codemirror.min.js"),
    ),
    (
        "editor-pane.js",
        JS,
        include_bytes!("../editor/editor-pane.js"),
    ),
    ("editor.css", CSS, include_bytes!("../editor/editor.css")),
    ("files-ui.js", JS, include_bytes!("../editor/files-ui.js")),
    ("sample.js", JS, include_bytes!("../editor/sample.js")),
    ("sha256.js", JS, include_bytes!("../editor/sha256.js")),
    ("store.js", JS, include_bytes!("../editor/store.js")),
    ("token.js", JS, include_bytes!("../editor/token.js")),
    ("toolbar.js", JS, include_bytes!("../editor/toolbar.js")),
    ("workspace.js", JS, include_bytes!("../editor/workspace.js")),
];

fn serve(content_type: &'static str, body: &'static [u8]) -> Response {
    (
        [
            (CONTENT_TYPE, content_type),
            (X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (CONTENT_SECURITY_POLICY, CSP),
            // The modules import each other by fixed name, so after an
            // upgrade a cached mix of old and new files would break the page.
            (CACHE_CONTROL, "no-cache"),
        ],
        body,
    )
        .into_response()
}

pub async fn page() -> Response {
    serve("text/html; charset=utf-8", INDEX)
}

pub async fn file(Path(name): Path<String>) -> Response {
    match FILES.iter().find(|(file, _, _)| *file == name) {
        Some((_, content_type, body)) => serve(content_type, body),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file added to `editor/` but not to `FILES` would 404 in the browser
    /// while every router test still passed.
    #[test]
    fn every_editor_file_is_served() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/bin/mdcast-server/editor");
        let mut on_disk: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name != "index.html")
            .collect();
        on_disk.sort();
        let served: Vec<&str> = FILES.iter().map(|(name, _, _)| *name).collect();
        assert_eq!(on_disk, served, "FILES must list editor/ exactly, sorted");
    }

    #[test]
    fn the_page_loads_only_same_origin_files_and_no_inline_code() {
        let page = std::str::from_utf8(INDEX).unwrap();
        assert!(!page.contains("://"), "external URL in the editor page");
        assert!(!page.contains("<style"));
        assert!(!page.contains(" style="));
        assert_eq!(page.matches("<script").count(), 1);
        assert!(page.contains(r#"<script type="module" src="/edit/app.js"></script>"#));
        for (name, _, body) in FILES {
            if name.ends_with(".js") && *name != "codemirror.min.js" {
                let source = std::str::from_utf8(body).unwrap();
                assert!(!source.contains("://"), "{name} reaches off-origin");
            }
        }
    }
}
