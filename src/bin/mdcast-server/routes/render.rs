//! `POST /v1/render` — the markdown pipeline over HTTP.
//!
//! Every step here has a `mdcast render` flag behind it (see
//! `bin/mdcast/main.rs`): frontmatter extraction, the `HtmlImageTags`
//! preprocessor, the mermaid and QR pre-steps, page splitting and classification,
//! layout assets/fonts, TOC depth. Nothing the CLI cannot do is reachable
//! through the wire protocol, and nothing it does is skipped.

use std::collections::HashMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::response::Response;
use bytes::Bytes;
use mdcast::mdcast_api::wire::{RenderMarkdownRequest, RenderOptions};
use mdcast::mdcast_api::{BrandSpec, DocMeta};
use mdcast::pages::auto::classify;
use mdcast::{
    AssetProvider, AssetRef, BrandHandle, DefaultSplitter, EmbeddedAssets, HtmlImageTags, Identity,
    LayeredAssets, MarkdownPreprocessor, PageSplitter, ResolvedDoc, sync_provider,
};

use crate::blobs::BlobAssets;
use crate::error::{ApiError, json_body, render_failed};

use super::{AppState, artifact_response, content_type};

pub async fn markdown(
    State(state): State<Arc<AppState>>,
    body: Result<Json<RenderMarkdownRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let RenderMarkdownRequest {
        markdown,
        meta,
        brand,
        brand_toml,
        target,
        assets,
        options,
    } = json_body(body)?;
    let brand = resolve_brand(brand, brand_toml)?;

    if let Some(depth) = options.toc_depth
        && !(1..=6).contains(&depth)
    {
        return Err(ApiError::BadRequest(format!(
            "toc_depth must be between 1 and 6, got {depth}"
        )));
    }

    // The manifest is checked in full before any work happens, so a caller
    // missing three blobs learns about all three from one response.
    let blobs = BlobAssets::resolve(state.store.clone(), assets)
        .await
        .map_err(ApiError::MissingBlobs)?;
    // Only now: a 400 or a 409 round trip never occupies a render slot.
    let _slot = state.render_gate.enter().await?;
    blobs.recheck().map_err(ApiError::MissingBlobs)?;

    // Blobs over the built-in catalog — also what a `<qr path="…">` tag reads
    // through, so it resolves the same keys the render itself will.
    let base = over_embedded(blobs);
    let (doc, generated) = resolve_doc(&markdown, meta, brand, &options, &base).await;
    let provider = provider_stack(base, generated);

    tracing::info!(
        target = target.as_str(),
        pages = doc.pages.len(),
        "rendering"
    );
    let artifact = state
        .registry
        .render_to_bytes(target, &doc, &provider)
        .await
        .map_err(render_failed(state.expose_diagnostics))?;

    Ok(artifact_response(content_type(target), artifact))
}

/// Far above any real `brand.toml`. Checked before parsing because toml's
/// error echoes the offending line, so an unbounded single-line value would
/// come back nearly whole in the 400 — and the parse runs on the async worker.
const MAX_BRAND_TOML_BYTES: usize = 64 * 1024;

/// `brand_toml` is `brand` for a caller without a TOML parser, so the two
/// are one setting: both at once is ambiguous, and either way the result is
/// what `resolve_doc` takes. A parse error describes the caller's own text,
/// so it is echoed in full.
fn resolve_brand(
    brand: Option<BrandSpec>,
    brand_toml: Option<String>,
) -> Result<Option<BrandSpec>, ApiError> {
    match (brand, brand_toml) {
        (Some(_), Some(_)) => Err(ApiError::BadRequest(
            "set either `brand` or `brand_toml`, not both".to_string(),
        )),
        (None, Some(text)) if text.len() > MAX_BRAND_TOML_BYTES => Err(ApiError::BadRequest(
            format!("brand_toml exceeds {MAX_BRAND_TOML_BYTES} bytes"),
        )),
        (None, Some(text)) => mdcast::brand::from_toml(&text)
            .map(Some)
            .map_err(|e| ApiError::BadRequest(format!("{e:#}"))),
        (brand, None) => Ok(brand),
    }
}

/// The CLI's `load_doc`, minus the filesystem. Returns the document plus any
/// SVGs the mermaid/QR/chess pre-steps produced, which the caller has to layer over
/// the provider stack for the render to resolve them.
async fn resolve_doc(
    markdown: &str,
    meta: DocMeta,
    brand: Option<BrandSpec>,
    options: &RenderOptions,
    assets: &dyn AssetProvider,
) -> (ResolvedDoc, Vec<(String, Bytes)>) {
    // Frontmatter in the submitted body wins over the request's `meta` field:
    // it travels with the document, so it is the more specific statement.
    let (front_matter, markdown) = mdcast::frontmatter::extract(markdown);
    let meta = merge_meta(meta, front_matter);
    let brand = brand.unwrap_or_default();

    let preprocessor: Box<dyn MarkdownPreprocessor> = if options.html_image_tags {
        Box::new(HtmlImageTags)
    } else {
        Box::new(Identity)
    };
    let markdown = preprocessor.preprocess(&markdown);

    let (markdown, mut generated) = if options.mermaid {
        let rendered = mdcast::mermaid::render_diagrams(&markdown);
        (rendered.markdown, rendered.svgs)
    } else {
        (markdown, Vec::new())
    };
    let markdown = if options.qr {
        let rendered = mdcast::generators::qr::render_qr_codes(&markdown, assets).await;
        generated.extend(rendered.svgs);
        rendered.markdown
    } else {
        markdown
    };
    let markdown = if options.chess {
        let rendered = mdcast::generators::chess::render_chess(&markdown, assets).await;
        generated.extend(rendered.svgs);
        rendered.markdown
    } else {
        markdown
    };

    let pages = classify(DefaultSplitter.split(&markdown), &brand.auto_layout);
    let doc = ResolvedDoc {
        pages,
        meta,
        brand: BrandHandle(Arc::new(brand)),
        assets: as_refs(&options.layout_assets),
        fonts: as_refs(&options.layout_fonts),
        toc: options.toc_depth,
    };
    (doc, generated)
}

fn as_refs(keys: &[String]) -> Vec<AssetRef> {
    keys.iter()
        .map(|key| AssetRef { key: key.clone() })
        .collect()
}

fn merge_meta(base: DocMeta, front_matter: DocMeta) -> DocMeta {
    let mut extra = base.extra;
    extra.extend(front_matter.extra);
    DocMeta {
        title: front_matter.title.or(base.title),
        author: front_matter.author.or(base.author),
        date: front_matter.date.or(base.date),
        extra,
    }
}

fn over_embedded(blobs: BlobAssets) -> Box<dyn AssetProvider> {
    Box::new(LayeredAssets {
        over: blobs,
        base: EmbeddedAssets,
    })
}

/// `provider` is the request's blobs over the built-in catalog; the generated
/// (mermaid/QR) SVGs go over both. Layering blobs *over* `EmbeddedAssets` is
/// what lets a request override `reference/reference.docx` or a typst layout
/// while everything it does not mention still resolves to the built-in.
fn provider_stack(
    provider: Box<dyn AssetProvider>,
    generated: Vec<(String, Bytes)>,
) -> Box<dyn AssetProvider> {
    if generated.is_empty() {
        return provider;
    }
    let svgs: HashMap<String, Bytes> = generated.into_iter().collect();
    Box::new(LayeredAssets {
        over: sync_provider(move |key| Ok(svgs.get(key).cloned())),
        base: provider,
    })
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;
