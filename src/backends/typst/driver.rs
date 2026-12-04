//! The driver `main.typ`: one `#import` per used layout class, an optional
//! table of contents, then one layout call per page with its typst-markup
//! body as a string. Split out of `mod.rs` for the file-size cap.

use super::THEME_VIRTUAL_PATH;
use super::markdown::typst_string;
use crate::pages::Page;

/// The driver `main.typ` as a render without `/theme.typ` builds it.
pub fn build_driver(pages: &[Page], typst_bodies: &[String], toc_depth: Option<u8>) -> String {
    driver_source(pages, typst_bodies, toc_depth, false)
}

/// `themed`: `/theme.typ` is registered, so a TOC is its `toc` helper — a
/// page of its own in the built-in style, with no chrome — instead of a bare
/// `#outline()` in typst's default look.
pub(super) fn driver_source(
    pages: &[Page],
    typst_bodies: &[String],
    toc_depth: Option<u8>,
    themed: bool,
) -> String {
    let mut s = String::new();

    // Import every used layout once under a sanitized alias.
    let mut classes: Vec<&str> = pages.iter().map(|p| p.class.as_str()).collect();
    classes.sort();
    classes.dedup();
    for class in &classes {
        s.push_str(&format!(
            "#import \"layouts/{}.typ\": layout as {}\n",
            sanitize_class(class),
            alias_for(class),
        ));
    }
    s.push('\n');

    // Rendered as its own page ahead of the document body — a bare
    // `#outline()` call would otherwise share the first page's flow (and
    // that page's own `#set page(...)`) since none of the per-class layouts
    // are wrapped in anything that starts a fresh page on their own.
    match toc_depth {
        Some(depth) if themed => s.push_str(&format!(
            "#import \"/{THEME_VIRTUAL_PATH}\": toc as mdcast_toc\n#mdcast_toc(depth: {depth})\n\n"
        )),
        Some(depth) => s.push_str(&format!("#outline(depth: {depth})\n#pagebreak()\n\n")),
        None => {}
    }

    // One call per page. The body is a typst-markup string; the layout calls
    // `eval(body, mode: "markup")` to actually parse and lay it out.
    for (page, body) in pages.iter().zip(typst_bodies) {
        let alias = alias_for(&page.class);
        let escaped = typst_string(body);
        s.push_str(&format!("#{alias}({escaped})\n"));
    }
    s
}

fn alias_for(class: &str) -> String {
    let mut out = String::from("layout_");
    for c in class.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c)
        } else {
            out.push('_')
        }
    }
    out
}

/// Flatten a page/layout class name into a safe typst import path segment.
/// Distinct from `images::sanitize_key` (image provider keys) — different
/// input domain, kept separate deliberately rather than reused.
pub(super) fn sanitize_class(class: &str) -> String {
    class.replace(['/', '\\'], "_")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::PageOrigin;

    fn p(class: &str, body: &str) -> Page {
        Page {
            class: class.into(),
            body: body.into(),
            origin: PageOrigin::Explicit,
        }
    }

    #[test]
    fn no_toc_request_omits_outline() {
        let pages = vec![p("content", "# Hi")];
        let bodies = vec!["= Hi".to_string()];
        let driver = build_driver(&pages, &bodies, None);
        assert!(!driver.contains("#outline"));
    }

    #[test]
    fn themed_toc_calls_the_theme_helper_before_pages() {
        let pages = vec![p("content", "# Hi")];
        let bodies = vec!["= Hi".to_string()];
        let driver = driver_source(&pages, &bodies, Some(2), true);
        assert!(
            driver.contains(r#"#import "/theme.typ": toc as mdcast_toc"#),
            "{driver}"
        );
        assert!(driver.contains("#mdcast_toc(depth: 2)"), "{driver}");
        assert!(!driver.contains("#outline"), "{driver}");
        assert!(driver.find("#mdcast_toc").unwrap() < driver.find("#layout_content(").unwrap());
    }

    #[test]
    fn toc_request_emits_outline_with_requested_depth_before_pages() {
        let pages = vec![p("content", "# Hi")];
        let bodies = vec!["= Hi".to_string()];
        let driver = build_driver(&pages, &bodies, Some(2));
        assert!(driver.contains("#outline(depth: 2)"), "{driver}");
        assert!(driver.contains("#pagebreak()"), "{driver}");
        let outline_pos = driver.find("#outline").unwrap();
        let page_call_pos = driver.find("#layout_content").unwrap();
        assert!(
            outline_pos < page_call_pos,
            "outline must precede the first page's layout call:\n{driver}"
        );
    }
}
