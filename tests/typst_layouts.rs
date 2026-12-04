//! The built-in typst layouts and their shared `/theme.typ` (issue #121),
//! against the real in-process compiler: every class of both targets
//! compiles, the bundled fonts reach an unbranded render, and a brand logo
//! reaches the layouts through `asset-path(brand.logo)`.
#![cfg(feature = "typst")]

use std::collections::BTreeMap;
use std::sync::Arc;

use bytes::Bytes;
use mdcast::backends::Registry;
use mdcast::brand::{LogoPosition, LogoSpec};
use mdcast::pages::auto::classify;
use mdcast::{
    AutoLayout, BrandHandle, BrandSpec, DefaultSplitter, DocMeta, EmbeddedAssets, LayeredAssets,
    MemoryAssets, Page, PageOrigin, PageSplitter, ResolvedDoc, Target,
};

const CLASSES: [&str; 6] = [
    "hero",
    "content",
    "section-divider",
    "image-full",
    "callout",
    "thanks",
];

const LOGO_SVG: &[u8] =
    br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="10"><rect width="40" height="10" fill="#1f4e8c"/></svg>"##;

fn doc(pages: Vec<Page>, meta: DocMeta, brand: BrandSpec) -> ResolvedDoc {
    ResolvedDoc {
        pages,
        meta,
        brand: BrandHandle(Arc::new(brand)),
        assets: Vec::new(),
        fonts: Vec::new(),
        toc: None,
    }
}

fn page(class: &str, body: &str) -> Page {
    Page {
        class: class.into(),
        body: body.into(),
        origin: PageOrigin::Explicit,
    }
}

/// One page per built-in class, each carrying what that class is for, plus
/// the markdown the theme styles (table, list, code, quote, link, footnote).
fn every_class() -> Vec<Page> {
    CLASSES
        .iter()
        .map(|class| {
            let body = match *class {
                "hero" => "# Quarterly review\n\nSubtitle line",
                "section-divider" => "# Section",
                "image-full" => "![chart](img/logo.svg)",
                "callout" => "> A simple plan, decisively executed.",
                "thanks" => "# Questions?\n\nmail@example.com",
                _ => {
                    "# Agenda\n\n## Numbers\n\n| Period | Focus |\n|---|---|\n| 2025 | A long \
                     description that has to wrap inside its column |\n\n- one\n- **two**\n\n1. \
                     first\n\n`inline` and a [link](https://example.com).[^1]\n\n```rust\nfn \
                     main() {}\n```\n\n> quoted\n\n[^1]: A footnote."
                }
            };
            page(class, body)
        })
        .collect()
}

fn meta() -> DocMeta {
    DocMeta {
        title: Some("Quarterly review".into()),
        author: Some("Jane Doe".into()),
        date: Some("2026-10-01".into()),
        extra: BTreeMap::from([
            ("classification".to_string(), "internal".to_string()),
            ("lang".to_string(), "en-GB".to_string()),
        ]),
    }
}

fn logo_brand() -> BrandSpec {
    BrandSpec {
        logo: Some(LogoSpec {
            key: "img/logo.svg".into(),
            position: LogoPosition::default(),
            width: None,
        }),
        ..Default::default()
    }
}

fn memory(key: &str, bytes: &'static [u8]) -> MemoryAssets {
    MemoryAssets(BTreeMap::from([(
        key.to_string(),
        Bytes::from_static(bytes),
    )]))
}

fn assets() -> LayeredAssets<MemoryAssets, EmbeddedAssets> {
    LayeredAssets {
        over: memory("img/logo.svg", LOGO_SVG),
        base: EmbeddedAssets,
    }
}

async fn render(target: Target, doc: &ResolvedDoc, assets: &dyn mdcast::AssetProvider) -> Bytes {
    Registry::with_defaults()
        .render_to_bytes(target, doc, assets)
        .await
        .unwrap_or_else(|e| panic!("{target:?} render failed: {e:#}"))
        .primary
}

#[tokio::test]
async fn every_builtin_class_compiles_on_both_typst_targets() {
    let doc = doc(every_class(), meta(), logo_brand());
    for target in [Target::Pdf, Target::PdfPresentation] {
        let pdf = render(target, &doc, &assets()).await;
        assert!(pdf.starts_with(b"%PDF-"), "{target:?}: not a PDF");
    }
}

#[tokio::test]
async fn an_unbranded_render_embeds_the_bundled_fonts() {
    let doc = doc(
        vec![page("content", "# Title\n\nBody and `code`.")],
        DocMeta::default(),
        BrandSpec::default(),
    );
    let pdf = render(Target::Pdf, &doc, &EmbeddedAssets).await;
    let contains = |needle: &[u8]| pdf.windows(needle.len()).any(|w| w == needle);
    assert!(contains(b"SourceSans3"), "Source Sans 3 not embedded");
    assert!(contains(b"SourceCodePro"), "Source Code Pro not embedded");
}

/// A stand-in `content` layout that fails the compile unless the brand logo
/// resolved to a registered virtual file.
#[tokio::test]
async fn the_brand_logo_reaches_typst_layouts() {
    const ASSERTING_LAYOUT: &str = r#"#import "/context.typ": brand, asset-path
#let layout(body) = {
  assert(brand.logo == "img/logo.svg", message: "logo key: " + brand.logo)
  let path = asset-path(brand.logo)
  assert(path != none, message: "logo not registered")
  image(path)
}
"#;
    let provider = LayeredAssets {
        over: memory("typst/layouts/pdf/content.typ", ASSERTING_LAYOUT.as_bytes()),
        base: assets(),
    };
    let doc = doc(vec![page("content", "x")], DocMeta::default(), logo_brand());
    render(Target::Pdf, &doc, &provider).await;
}

#[test]
fn a_one_page_document_is_content_by_default() {
    let raw = DefaultSplitter.split("# CV\n\n| a | b |\n|---|---|\n| 1 | 2 |\n");
    let pages = classify(raw, &AutoLayout::default());
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].class, "content");
}

/// Frontmatter `lang` typst would reject must degrade to `en`, a script
/// subtag must not be read as a region, and a `| | |` header row with no
/// labels is dropped rather than drawn — each must still compile.
#[tokio::test]
async fn theme_edge_cases_compile() {
    let table = "| | |\n|---|---|\n| **email** | a@b.c |\n";
    for lang in ["123", "zh-Hant-TW", "pt_BR", ""] {
        let meta = DocMeta {
            extra: BTreeMap::from([("lang".to_string(), lang.to_string())]),
            ..DocMeta::default()
        };
        let doc = doc(vec![page("content", table)], meta, BrandSpec::default());
        for target in [Target::Pdf, Target::PdfPresentation] {
            let pdf = render(target, &doc, &EmbeddedAssets).await;
            assert!(pdf.starts_with(b"%PDF-"), "lang {lang:?}, {target:?}");
        }
    }
}

#[tokio::test]
async fn a_toc_renders_through_the_theme() {
    let mut doc = doc(every_class(), meta(), BrandSpec::default());
    doc.toc = Some(2);
    let pdf = render(Target::Pdf, &doc, &assets()).await;
    assert!(pdf.starts_with(b"%PDF-"));
}
