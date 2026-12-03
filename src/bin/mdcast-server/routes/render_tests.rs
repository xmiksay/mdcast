//! Unit tests for `render.rs`'s pure pipeline pieces. Split out to keep
//! `render.rs` under the size cap.

use super::*;

async fn resolve(markdown: &str, options: RenderOptions) -> (ResolvedDoc, Vec<(String, Bytes)>) {
    resolve_doc(
        markdown,
        DocMeta::default(),
        None,
        &options,
        &EmbeddedAssets,
    )
    .await
}

async fn doc(markdown: &str, options: RenderOptions) -> ResolvedDoc {
    resolve(markdown, options).await.0
}

#[tokio::test]
async fn frontmatter_wins_over_the_requests_meta() {
    let meta = DocMeta {
        title: Some("from the request".into()),
        author: Some("kept".into()),
        ..DocMeta::default()
    };
    let markdown = "---\ntitle: from the document\n---\n\n# Body";

    let (doc, _) = resolve_doc(
        markdown,
        meta,
        None,
        &RenderOptions::default(),
        &EmbeddedAssets,
    )
    .await;

    assert_eq!(doc.meta.title.as_deref(), Some("from the document"));
    assert_eq!(
        doc.meta.author.as_deref(),
        Some("kept"),
        "a field the frontmatter does not mention must survive"
    );
}

#[tokio::test]
async fn options_land_on_the_resolved_doc() {
    let options = RenderOptions {
        toc_depth: Some(3),
        layout_assets: vec!["branding/logo.svg".into()],
        layout_fonts: vec!["fonts/Brand-Regular.ttf".into()],
        ..RenderOptions::default()
    };

    let doc = doc("# Hi", options).await;

    assert_eq!(doc.toc, Some(3));
    assert_eq!(
        doc.assets
            .iter()
            .map(|a| a.key.as_str())
            .collect::<Vec<_>>(),
        vec!["branding/logo.svg"]
    );
    assert_eq!(
        doc.fonts.iter().map(|a| a.key.as_str()).collect::<Vec<_>>(),
        vec!["fonts/Brand-Regular.ttf"]
    );
}

#[tokio::test]
async fn html_image_tags_is_off_unless_asked_for() {
    let markdown = "<img src=\"img/a.png\" alt=\"A\">";

    assert!(
        doc(markdown, RenderOptions::default()).await.pages[0]
            .body
            .contains("<img")
    );
    let rewritten = doc(
        markdown,
        RenderOptions {
            html_image_tags: true,
            ..RenderOptions::default()
        },
    )
    .await;
    assert!(rewritten.pages[0].body.contains("![A](img/a.png)"));
}

#[tokio::test]
async fn mermaid_fences_become_image_refs_with_their_svgs_alongside() {
    let markdown = "```mermaid\npie\n\"A\" : 1\n```\n";

    let (plain, none) = resolve(markdown, RenderOptions::default()).await;
    assert!(plain.pages[0].body.contains("```mermaid"));
    assert!(none.is_empty());

    let options = RenderOptions {
        mermaid: true,
        ..RenderOptions::default()
    };
    let (rendered, diagrams) = resolve(markdown, options).await;
    assert!(
        rendered.pages[0]
            .body
            .contains("![](mermaid/diagram-0.svg)")
    );
    assert_eq!(diagrams.len(), 1);
    assert_eq!(diagrams[0].0, "mermaid/diagram-0.svg");
}

#[tokio::test]
async fn qr_blocks_render_only_when_asked_and_read_paths_through_the_provider() {
    let markdown = "```qr\nSPD*1.0\n```\n\n<qr path=\"pay.txt\">\n";
    let assets = mdcast::sync_provider(|key| {
        Ok((key == "pay.txt").then(|| Bytes::from_static(b"SPD*1.0*AM:1")))
    });

    let (plain, none) = resolve(markdown, RenderOptions::default()).await;
    assert!(plain.pages[0].body.contains("```qr"));
    assert!(none.is_empty());

    let options = RenderOptions {
        qr: true,
        ..RenderOptions::default()
    };
    let (rendered, svgs) = resolve_doc(markdown, DocMeta::default(), None, &options, &assets).await;
    let body = &rendered.pages[0].body;
    assert!(body.contains("![](qr/qr-0.svg)"), "{body}");
    assert!(body.contains("![](qr/qr-1.svg)"), "{body}");
    let keys: Vec<_> = svgs.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["qr/qr-0.svg", "qr/qr-1.svg"]);
}

#[tokio::test]
async fn chess_blocks_render_only_when_asked_and_read_paths_through_the_provider() {
    let markdown = "```fen\n8/8/8/4k3/8/8/8/4K3\n```\n\n<pgn path=\"game.pgn\" move=\"1\">\n";
    let assets = mdcast::sync_provider(|key| {
        Ok((key == "game.pgn").then(|| Bytes::from_static(b"1. e4 e5")))
    });

    let (plain, none) = resolve(markdown, RenderOptions::default()).await;
    assert!(plain.pages[0].body.contains("```fen"));
    assert!(none.is_empty());

    let options = RenderOptions {
        chess: true,
        ..RenderOptions::default()
    };
    let (rendered, svgs) = resolve_doc(markdown, DocMeta::default(), None, &options, &assets).await;
    let body = &rendered.pages[0].body;
    assert!(body.contains("![](chess/fen-0.svg)"), "{body}");
    assert!(body.contains("![](chess/pgn-0.svg)"), "{body}");
    let keys: Vec<_> = svgs.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["chess/fen-0.svg", "chess/pgn-0.svg"]);
}

#[tokio::test]
async fn the_provider_stack_prefers_diagrams_then_blobs_then_embedded() {
    let store = Arc::new(crate::blobs::BlobStore::new(1 << 20, 3, 32).unwrap());
    let digest = crate::blobs::store::sha256(b"OVERRIDDEN");
    store.put(&digest, b"OVERRIDDEN").unwrap();
    let manifest = mdcast::mdcast_api::AssetManifest::from_iter([(
        "reference/reference.docx".to_string(),
        digest,
    )]);
    let blobs = BlobAssets::resolve(store, manifest).await.ok().unwrap();

    let provider = provider_stack(
        over_embedded(blobs),
        vec![(
            "mermaid/diagram-0.svg".into(),
            Bytes::from_static(b"<svg/>"),
        )],
    );

    assert_eq!(
        provider
            .get("mermaid/diagram-0.svg")
            .await
            .unwrap()
            .unwrap(),
        &b"<svg/>"[..]
    );
    assert_eq!(
        provider
            .get("reference/reference.docx")
            .await
            .unwrap()
            .unwrap(),
        &b"OVERRIDDEN"[..],
        "a manifest entry must shadow the embedded catalog"
    );
    assert!(
        provider
            .get("typst/layouts/pdf/hero.typ")
            .await
            .unwrap()
            .is_some(),
        "anything the manifest does not name still resolves to the built-in catalog"
    );
}

#[test]
fn brand_toml_is_parsed_into_the_brand() {
    let brand = resolve_brand(None, Some("name = \"Acme\"".into()))
        .ok()
        .flatten()
        .expect("valid brand.toml parses");
    assert_eq!(brand.name, "Acme");
}

#[test]
fn a_plain_brand_or_none_passes_through() {
    let spec = BrandSpec {
        name: "Acme".into(),
        ..BrandSpec::default()
    };
    assert_eq!(
        resolve_brand(Some(spec.clone()), None).ok().flatten(),
        Some(spec)
    );
    assert!(matches!(resolve_brand(None, None), Ok(None)));
}

#[test]
fn brand_toml_over_the_size_cap_is_refused_before_parsing() {
    let mut at_cap = "name = \"Acme\"\n".to_string();
    at_cap.push('#');
    at_cap.push_str(&"x".repeat(MAX_BRAND_TOML_BYTES - at_cap.len()));
    assert_eq!(at_cap.len(), MAX_BRAND_TOML_BYTES);
    assert!(
        matches!(resolve_brand(None, Some(at_cap.clone())), Ok(Some(_))),
        "exactly at the cap still parses"
    );

    at_cap.push('x');
    let Err(ApiError::BadRequest(message)) = resolve_brand(None, Some(at_cap)) else {
        panic!("one byte over the cap must be a BadRequest");
    };
    assert_eq!(message, "brand_toml exceeds 65536 bytes");
}
