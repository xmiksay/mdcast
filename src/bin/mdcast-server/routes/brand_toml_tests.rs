//! `POST /v1/render`'s `brand_toml` field (issue #113), driven through the
//! real router. Split out of `tests.rs` to keep it under the size cap.

use super::*;

const BRAND_TOML: &str = "name = \"Acme\"\n\n[palette]\naccent = \"#ff6600\"\n";

fn render(target: &str, extra: serde_json::Value) -> Request<Body> {
    let mut body = serde_json::json!({ "markdown": "# Hello\n\nBody.\n", "target": target });
    body.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    json_request("/v1/render", body)
}

#[tokio::test]
async fn a_valid_brand_toml_renders() {
    let (app, _) = app();

    let (status, response) = send(
        &app,
        render("pdf", serde_json::json!({ "brand_toml": BRAND_TOML })),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert!(body_bytes(response).await.starts_with(b"%PDF-"));
}

/// html-reveal projects the palette into the artifact as `--brand-<key>`, so
/// it shows the parsed brand actually reached the render. Skips without
/// `pandoc`, like the other pandoc-backed router test.
#[tokio::test]
async fn the_parsed_brand_reaches_the_artifact() {
    if !pandoc_available() {
        eprintln!("skipping the_parsed_brand_reaches_the_artifact: `pandoc` not on PATH");
        return;
    }
    let (app, _) = app();

    let (status, response) = send(
        &app,
        render(
            "html-reveal",
            serde_json::json!({ "brand_toml": BRAND_TOML }),
        ),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    let html = String::from_utf8(body_bytes(response).await.to_vec()).unwrap();
    assert!(
        html.contains("--brand-accent"),
        "brand palette missing from output"
    );
    assert!(
        html.contains("#ff6600"),
        "brand palette value missing from output"
    );
}

#[tokio::test]
async fn invalid_brand_toml_is_a_400_echoing_the_parse_error() {
    let (app, _) = app();

    let (status, response) = send(
        &app,
        render("pdf", serde_json::json!({ "brand_toml": "name = [" })),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    let body = body_json(response).await;
    assert_eq!(body["code"], "bad_request");
    let message = body["message"].as_str().unwrap();
    assert!(message.starts_with("invalid brand.toml: "), "{message}");
}

#[tokio::test]
async fn brand_and_brand_toml_together_are_a_400() {
    let (app, _) = app();

    let (status, response) = send(
        &app,
        render(
            "pdf",
            serde_json::json!({ "brand": { "name": "Acme" }, "brand_toml": BRAND_TOML }),
        ),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body_json(response).await["code"], "bad_request");
}

/// Validation runs before manifest resolution: a bad brand is a 400 even
/// when the manifest names blobs the server lacks (otherwise a 409).
#[tokio::test]
async fn a_bad_brand_toml_wins_over_missing_blobs() {
    let (app, _) = app();

    let (status, _) = send(
        &app,
        render(
            "pdf",
            serde_json::json!({
                "brand_toml": "name = [",
                "assets": { "img/a.svg": sha256(b"absent").as_str() },
            }),
        ),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
}
