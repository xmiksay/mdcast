//! Markdown → Typst-markup conversion, split out of `typst/mod.rs` to keep
//! that file under the project's line-count cap.

use std::collections::BTreeMap;

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, LinkType, Options, Parser, Tag, TagEnd};

use markers::{push_item, push_text};
use table::TableBuilder;

mod markers;
mod table;

/// Convert markdown to a Typst-markup string suitable for `eval(.., mode: "markup")`.
/// Image refs use the `images` map produced by `collect_images_for_typst`. Anything
/// the converter doesn't know about (raw HTML blocks, …) is dropped — v1 scope,
/// expanded as concrete fixtures demand it.
///
/// Footnote definitions commonly appear *after* their reference site in
/// document order, so footnotes are resolved with two passes over the same
/// event list: the first only harvests `label -> rendered body` (its `out` is
/// discarded), the second does the real render using that map to expand each
/// `FootnoteReference` inline as `#footnote[...]`.
pub fn md_to_typst(md: &str, images: &BTreeMap<String, String>) -> String {
    let options = Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES;
    let events: Vec<Event> = Parser::new_ext(md, options).collect();
    let (_, footnote_defs) = render_events(&events, images, &BTreeMap::new());
    let (out, _) = render_events(&events, images, &footnote_defs);
    out
}

/// Runs the conversion state machine once over `events`. Returns the rendered
/// Typst markup together with whatever footnote definitions it collected
/// along the way (`label -> rendered body`), so callers can do the two-pass
/// dance in `md_to_typst`. `footnote_defs` supplies bodies for
/// `FootnoteReference` lookups (from a prior pass); pass an empty map to only
/// harvest definitions.
fn render_events(
    events: &[Event],
    images: &BTreeMap<String, String>,
    footnote_defs: &BTreeMap<String, String>,
) -> (String, BTreeMap<String, String>) {
    let mut out = String::new();
    let mut in_image = 0i32;
    // `Some((lang, body))` while inside a code block: the body is buffered
    // rather than streamed, because the emitted fence must be sized to the
    // content — typst ends a raw block at the first matching backtick run
    // anywhere (it has no notion of CommonMark's line-start-only closing),
    // so a body containing ``` needs a longer fence.
    let mut code_block: Option<(String, String)> = None;
    // Generic capture stack: while non-empty, inline content (text/emphasis/
    // code/links/…) is appended to its top buffer instead of `out`. Table
    // cells, link text, and footnote-definition bodies each push one frame at
    // Start and pop it at End, so nested captures (a link inside a table
    // cell, say) compose without special-casing.
    let mut stack: Vec<String> = Vec::new();
    let mut link_dest_stack: Vec<String> = Vec::new();
    let mut footnote_label_stack: Vec<String> = Vec::new();
    let mut table: Option<TableBuilder> = None;
    let mut collected_defs = BTreeMap::new();
    // Per open list: `Some(next number)` for an ordered list, `None` for a
    // bullet list. `item_stack` holds each open item's start offset in `out`.
    let mut list_stack: Vec<Option<u64>> = Vec::new();
    let mut item_stack: Vec<usize> = Vec::new();

    for ev in events {
        match ev {
            Event::Start(Tag::Heading { level, .. }) => {
                out.push_str(&"=".repeat(heading_depth(*level)));
                out.push(' ');
            }
            Event::End(TagEnd::Heading(_)) => out.push_str("\n\n"),

            Event::Start(Tag::Paragraph) => {}
            // Through the capture stack, so a multi-paragraph footnote body
            // keeps its paragraph break instead of fusing the paragraphs.
            Event::End(TagEnd::Paragraph) => push_str(&mut out, &mut stack, "\n\n"),

            // Function form, never the `_…_` / `*…*` shorthand: typst
            // ignores the shorthand inside a word, so CommonMark's intraword
            // `a*b*c` printed its markers literally (issue #110).
            Event::Start(Tag::Emphasis | Tag::Strong) => stack.push(String::new()),
            Event::End(TagEnd::Emphasis) => {
                let body = stack.pop().unwrap_or_default();
                push_call(&mut out, &mut stack, &format!("#emph[{body}]"));
            }
            Event::End(TagEnd::Strong) => {
                let body = stack.pop().unwrap_or_default();
                push_call(&mut out, &mut stack, &format!("#strong[{body}]"));
            }

            // Lists (issue #105): an ordered list's items get explicit
            // `N. ` markers counted from the markdown start number, so a
            // `3.`-started list keeps its numbering and nothing leaks into
            // the next list; bullets stay `- `. Each item's body is buffered
            // in `out` from its start offset and re-emitted at `End(Item)`
            // with its continuation lines indented past the marker, which is
            // how typst attaches nested lists / further paragraphs to it.
            // Everything goes to the innermost capture buffer, so a list in a
            // footnote definition stays inside that footnote's body.
            Event::Start(Tag::List(start)) => {
                let buf = target(&mut out, &mut stack);
                if !buf.is_empty() && !buf.ends_with('\n') {
                    buf.push('\n');
                }
                list_stack.push(*start);
            }
            Event::End(TagEnd::List(_)) => {
                list_stack.pop();
                push_char(&mut out, &mut stack, '\n');
            }
            Event::Start(Tag::Item) => item_stack.push(target(&mut out, &mut stack).len()),
            Event::End(TagEnd::Item) => {
                let buf = target(&mut out, &mut stack);
                let body = buf.split_off(item_stack.pop().unwrap_or(buf.len()));
                let marker = match list_stack.last_mut() {
                    Some(Some(n)) => {
                        let m = format!("{n}. ");
                        *n += 1;
                        m
                    }
                    _ => "- ".to_string(),
                };
                push_item(buf, &marker, &body);
            }

            Event::Start(Tag::BlockQuote(_)) => out.push_str("#quote(block: true)[\n"),
            Event::End(TagEnd::BlockQuote(_)) => out.push_str("\n]\n\n"),

            Event::Start(Tag::Image { dest_url, .. }) => {
                in_image += 1;
                match images.get(dest_url.as_ref()) {
                    Some(vpath) => {
                        push_call(
                            &mut out,
                            &mut stack,
                            &format!("#image({})", typst_string(vpath)),
                        );
                    }
                    // No placeholder prose in the artifact — an unresolved
                    // image (remote fetch skipped, missing provider key) is
                    // dropped from the rendered output; the warning is the
                    // only trace of it.
                    None => {
                        tracing::warn!(url = %dest_url, "image unresolved; dropping from render")
                    }
                }
            }
            Event::End(TagEnd::Image) => {
                in_image -= 1;
            }

            Event::Start(Tag::Link {
                link_type,
                dest_url,
                ..
            }) => {
                // pulldown-cmark leaves `<jane@example.com>`'s dest_url as
                // the bare address — its HTML writer prepends `mailto:`
                // itself, so we must too, or the link would just open the
                // address as a (nonsensical) relative URL.
                let dest = if *link_type == LinkType::Email {
                    format!("mailto:{dest_url}")
                } else {
                    dest_url.to_string()
                };
                link_dest_stack.push(dest);
                stack.push(String::new());
            }
            Event::End(TagEnd::Link) => {
                let text = stack.pop().unwrap_or_default();
                let dest = link_dest_stack.pop().unwrap_or_default();
                push_call(
                    &mut out,
                    &mut stack,
                    &format!("#link({})[{text}]", typst_string(&dest)),
                );
            }

            Event::Start(Tag::FootnoteDefinition(label)) => {
                footnote_label_stack.push(label.to_string());
                stack.push(String::new());
            }
            Event::End(TagEnd::FootnoteDefinition) => {
                let body = stack.pop().unwrap_or_default();
                if let Some(label) = footnote_label_stack.pop() {
                    collected_defs.insert(label, body.trim().to_string());
                }
            }
            Event::FootnoteReference(label) => {
                if let Some(body) = footnote_defs.get(label.as_ref()) {
                    push_call(&mut out, &mut stack, &format!("#footnote[{body}]"));
                }
            }

            Event::Start(Tag::CodeBlock(kind)) => {
                let lang = match kind {
                    CodeBlockKind::Fenced(lang) => lang.to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
                code_block = Some((lang, String::new()));
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some((lang, body)) = code_block.take() {
                    let fence = "`".repeat((longest_backtick_run(&body) + 1).max(3));
                    out.push_str(&fence);
                    out.push_str(&lang);
                    out.push('\n');
                    out.push_str(&body);
                    if !body.ends_with('\n') {
                        out.push('\n');
                    }
                    out.push_str(&fence);
                    out.push_str("\n\n");
                }
            }

            Event::Start(Tag::Table(alignments)) => {
                table = Some(TableBuilder {
                    alignments: alignments.clone(),
                    ..Default::default()
                });
            }
            Event::End(TagEnd::Table) => {
                if let Some(t) = table.take() {
                    out.push_str(&t.render());
                }
            }
            Event::Start(Tag::TableHead) => {}
            Event::End(TagEnd::TableHead) => {
                if let Some(t) = table.as_mut() {
                    t.header = std::mem::take(&mut t.current_row);
                }
            }
            Event::Start(Tag::TableRow) => {}
            Event::End(TagEnd::TableRow) => {
                if let Some(t) = table.as_mut() {
                    let row = std::mem::take(&mut t.current_row);
                    t.rows.push(row);
                }
            }
            Event::Start(Tag::TableCell) => stack.push(String::new()),
            Event::End(TagEnd::TableCell) => {
                let cell = stack.pop().unwrap_or_default();
                if let Some(t) = table.as_mut() {
                    t.current_row.push(cell);
                }
            }

            Event::Text(t) => {
                if let Some((_, body)) = code_block.as_mut() {
                    body.push_str(t);
                } else if in_image == 0 {
                    push_text(target(&mut out, &mut stack), &escape_typst_inline(t));
                }
            }
            Event::Code(c) => {
                // `raw()` sidesteps the backtick-delimiter counting rules of
                // Typst's ` `code` ` shorthand, which cannot represent a
                // backtick inside inline (non-block) raw text at all.
                push_call(&mut out, &mut stack, &format!("#raw({})", typst_string(c)));
            }
            Event::SoftBreak => push_char(&mut out, &mut stack, ' '),
            Event::HardBreak => push_str(&mut out, &mut stack, "\\\n"),

            _ => {}
        }
    }
    (out, collected_defs)
}

/// The innermost open capture buffer (table cell / link text / footnote
/// body), or `out` when none is open.
fn target<'a>(out: &'a mut String, stack: &'a mut [String]) -> &'a mut String {
    match stack.last_mut() {
        Some(buf) => buf,
        None => out,
    }
}

/// Writes into the innermost open capture buffer (table cell / link text /
/// footnote body) if one is open, `out` otherwise.
fn push_str(out: &mut String, stack: &mut [String], s: &str) {
    match stack.last_mut() {
        Some(buf) => buf.push_str(s),
        None => out.push_str(s),
    }
}

/// Writes an inline embedded-code expression (`#raw(..)`, `#link(..)[..]`,
/// `#footnote[..]`, `#image(..)`, `#emph[..]`, `#strong[..]`) followed by an explicit `;` terminator
/// (issue #104). Without it typst keeps parsing whatever markup follows as
/// part of the expression: a directly following `;` is swallowed as the
/// terminator, `(` / `[` continue it as call arguments / a trailing content
/// block, and `.ident` as a field or method access. The emitted `;` is the
/// one typst consumes, so the next character is plain markup again.
fn push_call(out: &mut String, stack: &mut [String], call: &str) {
    push_str(out, stack, call);
    push_char(out, stack, ';');
}

fn push_char(out: &mut String, stack: &mut [String], c: char) {
    match stack.last_mut() {
        Some(buf) => buf.push(c),
        None => out.push(c),
    }
}

/// Longest run of consecutive backticks in `s`. The raw fence emitted around
/// a code block must be strictly longer than this, or typst would close the
/// block at the first inner run (issue #88).
fn longest_backtick_run(s: &str) -> usize {
    let (mut max, mut run) = (0usize, 0usize);
    for c in s.chars() {
        if c == '`' {
            run += 1;
            max = max.max(run);
        } else {
            run = 0;
        }
    }
    max
}

fn heading_depth(level: HeadingLevel) -> usize {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// Escape characters that have special meaning in Typst markup. This only
/// ever runs over literal `Event::Text` content, so escaping `_` / `*` can't
/// defang intentional emphasis (emitted as `#emph[..]` / `#strong[..]`).
/// `~` is a non-breaking space and `/` would open a `//` / `/*` comment that
/// silently drops the rest of the text (issue #109); a backtick opens raw
/// text. `[` / `]` are
/// escaped because table cells (and link text) wrap their content in a
/// `[...]` literal — an unescaped bracket there would unbalance the enclosing
/// content block instead of rendering as a literal character.
fn escape_typst_inline(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '#' | '@' | '<' | '>' | '$' | '\\' | '[' | ']' | '_' | '*' | '~' | '/' | '`' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

pub(super) fn typst_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod escape_tests;
#[cfg(test)]
mod tests;
