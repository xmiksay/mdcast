//! Prose escaping and inline emphasis, compiled through typst (issues #109,
//! #110) — split from `tests.rs`, which is at the file-size cap.

use std::collections::BTreeMap;

use super::md_to_typst;
use super::tests::{rendered_runs, rendered_text};

// Issue #109: `~` became a non-breaking space and `//` / `/*` opened a
// comment that dropped the rest of the line.
#[test]
fn tilde_and_slashes_in_prose_survive_compile() {
    for (md, expected) in [
        ("A: beyond ~30 ok\n", "A:beyond~30ok"),
        ("C: path a // b ok\n", "C:patha//bok"),
        ("D: a /* b */ c\n", "D:a/*b*/c"),
        ("E: see https://x.org/a ok\n", "E:seehttps://x.org/aok"),
        ("F: tick ` here\n", "F:tick`here"),
        ("| H |\n|---|\n| a // b ~1 |\n", "Ha//b~1"),
        ("[a // b ~1](https://x.org)\n", "a//b~1"),
        ("_a // b_ c\n", "a//bc"),
    ] {
        assert_eq!(rendered_text(md), expected, "{md:?}");
    }
}

#[test]
fn markup_characters_at_line_start_stay_literal() {
    let md = "\\= h\n\n\\+ p\n\n\\- m\n\n/ term: x\n\n// not a comment\n";
    assert_eq!(
        rendered_runs(md),
        ["= h", "+ p", "- m", "/ term: x", "// not a comment"]
    );
}

// Issue #110: typst's `_…_` / `*…*` shorthand does not apply inside a word,
// so intraword emphasis printed its markers.
#[test]
fn intraword_emphasis_and_strong_render_without_markers() {
    for (md, expected) in [
        ("B: a*b*c and x**y**z ok\n", "B:abcandxyzok"),
        ("D: 2*3*4 ok\n", "D:234ok"),
        ("a***b***c\n", "abc"),
        ("**bold** and _em_ then; (x)\n", "boldandemthen;(x)"),
    ] {
        assert_eq!(rendered_text(md), expected, "{md:?}");
    }
}

#[test]
fn emphasis_and_strong_emit_function_form() {
    let out = md_to_typst("a*b*c x**y**z a***b***c\n", &BTreeMap::new());
    assert_eq!(
        out.trim_end(),
        "a#emph[b];c x#strong[y];z a#emph[#strong[b];];c"
    );
}

#[test]
fn emphasis_is_a_separate_styled_run() {
    // A style change splits shaped text into its own run.
    assert_eq!(rendered_runs("a*b*c\n"), ["a", "b", "c"]);
}
