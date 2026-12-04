// The shared style of mdcast's built-in layouts (issue #121), imported as
// `/theme.typ` by every class of both targets (`pdf`, `pdf-presentation`).
//
// Why a file of its own: mdcast compiles only the layouts a document uses,
// plus `/context.typ`, so a layout cannot import another layout (a document
// without a `content` page has no `/layouts/content.typ`). The backend
// registers this file with every markdown compile instead, under the asset
// key `typst/theme.typ` — a provider can override it to restyle every class
// at once.
//
// Minimalist on purpose: ink text, one accent used only for links and thin
// rules, hairline tables, code and callouts on a light surface. Every token
// comes from brand.toml through /context.typ and falls back to a neutral
// default, so a document with no brand renders the same everywhere.

#import "/context.typ": brand, brand-color, brand-font, asset-path, doc-meta, doc-meta-get

// --- Palette ---------------------------------------------------------------

#let ink = brand-color("ink", default: rgb("#1b1f24"))
#let ink-muted = brand-color("ink-muted", default: rgb("#5c6670"))
#let accent = brand-color("accent", default: rgb("#1f4e8c"))
#let rule-color = brand-color("rule", default: rgb("#d4d8dd"))
#let surface = brand-color("surface", default: rgb("#f3f4f6"))

// --- Fonts -----------------------------------------------------------------
// Source Sans 3 and Source Code Pro ship with mdcast (`embedded/fonts/`,
// OFL) and are registered after the brand's own fonts, so naming a brand
// family here wins and the bundled face is the fallback for missing glyphs.
// `sans` is the pre-#121 key, still honoured for the body.

#let font-body-name = brand-font("body", default: brand-font("sans", default: "Source Sans 3"))
#let font-body = (font-body-name, "Source Sans 3")
#let font-headline = (brand-font("headline", default: font-body-name), "Source Sans 3")
// DejaVu Sans Mono is built into typst: code never drops to a proportional
// face even if the bundled mono one is overridden by a missing family.
#let font-mono = (brand-font("mono", default: "Source Code Pro"), "Source Code Pro", "DejaVu Sans Mono")

// --- Language --------------------------------------------------------------
// Frontmatter `lang` (`en`, `cs`, `en-GB`, `pt_BR`); anything typst would
// reject as a language code falls back to `en` instead of failing the render.

#let lang-parts = lower(doc-meta-get("lang", default: "en")).split(regex("[-_]"))
#let is-code(s, lens) = s.len() in lens and s.match(regex("^[a-z]+$")) != none
#let text-lang = if is-code(lang-parts.first(), (2, 3)) { lang-parts.first() } else { "en" }
#let text-region = if lang-parts.len() > 1 and is-code(lang-parts.at(1), (2,)) {
  upper(lang-parts.at(1))
} else { none }

// --- Small pieces ----------------------------------------------------------

#let logo-path = {
  let key = brand.at("logo", default: "")
  if key != "" { asset-path(key) } else { none }
}

// The one decorative element: a short accent rule above a title.
#let accent-rule(width: 14mm, weight: 2pt) = box(width: width, height: weight, fill: accent)

// An uppercase label (classification).
#let tag(body, size: 7.5pt) = text(size: size, weight: 600, fill: ink-muted, tracking: 0.08em, upper(body))

// --- Tables ----------------------------------------------------------------
// The converter emits `columns: n` — n `auto` tracks — and those starve the
// text columns: the longest column eats the width, the others wrap after
// every word. A table that fits on one line per row stays `auto`; otherwise
// a short column (a date, a name) keeps its natural width and the long ones
// share the rest in proportion to their longest cell. Must run inside
// `layout`, so `measure` has the context it needs.

#let cell-body(c) = if c.func() == table.cell { c.body } else { c }

#let table-tracks(n, children, width, size, padding) = {
  let cells = children.map(c => if c.func() == table.header { c.children } else { (c,) }).flatten()
  let natural = (0pt,) * n
  for (i, c) in cells.enumerate() {
    let col = calc.rem(i, n)
    natural.at(col) = calc.max(natural.at(col), measure(text(size: size, cell-body(c))).width)
  }
  if natural.sum() + n * padding <= width { return (auto,) * n }
  natural.map(w => if w <= 0.18 * width { auto } else { calc.max(calc.min(w / width, 1), 0.35) * 1fr })
}

// A markdown `| | |` header row with no labels is dropped, not drawn.
#let empty-header(c) = c.func() == table.header and c.children.all(h => cell-body(h) == [])

// The converter's `align: (auto, …)` pins every cell to the default; keep a
// column's horizontal alignment and put every cell on its top edge.
#let top-align(a) = if a == auto { left + top } else if a.axis() == "horizontal" { a + top } else { a }

#let fitted-table(it, size, inset) = {
  let fields = it.fields()
  let children = fields.remove("children").filter(c => not empty-header(c))
  let n = fields.remove("columns").len()
  fields.remove("label", default: none)
  let aligns = fields.remove("align", default: auto)
  if type(aligns) == array { aligns = aligns.map(top-align) } else if aligns == auto { aligns = left + top }
  let has-header = children.any(c => c.func() == table.header)
  show table.cell: c => if has-header and c.y == 0 { text(weight: 600, c) } else { c }
  layout(region => [#table(
    ..fields,
    columns: table-tracks(n, children, region.width, size, 2 * inset.x),
    align: aligns,
    inset: inset,
    stroke: (_, y) => (
      bottom: if has-header and y == 0 { 0.75pt + ink-muted } else { 0.4pt + rule-color },
    ),
    ..children,
  )<fitted>])
}

// --- Prose -----------------------------------------------------------------
// Everything inside a page body, scaled from one base `size` so the slide
// target reuses it at presentation sizes.

#let prose(body, size: 10.5pt) = {
  let flow = size
  set text(
    font: font-body, size: size, fill: ink, lang: text-lang, region: text-region,
    hyphenate: false,
  )
  set par(leading: 0.62em, spacing: 1.1em, justify: false)

  show heading: set text(font: font-headline, fill: ink, weight: 600)
  show heading: set block(sticky: true)
  show heading.where(level: 1): it => block(above: 2 * flow, below: 1.1 * flow, {
    accent-rule(width: 1.4 * flow, weight: 0.2 * flow)
    v(0.55 * flow)
    text(size: 2.1 * size, it.body)
  })
  show heading.where(level: 2): it => block(
    above: 1.9 * flow, below: 0.8 * flow, text(size: 1.4 * size, it.body),
  )
  show heading.where(level: 3): it => block(
    above: 1.5 * flow, below: 0.6 * flow, text(size: 1.15 * size, it.body),
  )
  show heading.where(level: 4): it => block(
    above: 1.3 * flow, below: 0.5 * flow, text(size: size, fill: ink-muted, it.body),
  )

  // Semibold, not bold: `strong` adds its delta to the regular 400.
  set strong(delta: 200)
  show link: set text(fill: accent)

  set list(marker: (text(fill: ink-muted)[•], text(fill: ink-muted)[–]), indent: 0.3em,
    body-indent: 0.6em, spacing: 0.6em)
  set enum(indent: 0.3em, body-indent: 0.6em, spacing: 0.6em)

  show raw: set text(font: font-mono, size: 0.9em)
  show raw.where(block: false): it => box(
    fill: surface, inset: (x: 0.25 * flow), outset: (y: 0.25 * flow), radius: 0.2 * flow, it,
  )
  show raw.where(block: true): it => block(
    width: 100%, fill: surface, inset: 0.8 * flow, radius: 0.25 * flow, it,
  )

  // A blockquote: a thin accent rule on its left, a light surface, muted ink.
  show quote.where(block: true): it => block(
    width: 100%, breakable: true, fill: surface, inset: (x: 0.9 * flow, y: 0.65 * flow),
    stroke: (left: 0.15 * flow + accent), text(fill: ink-muted, it.body),
  )

  let table-size = 0.92 * size
  show table: it => {
    if it.at("label", default: none) == <fitted> { return it }
    fitted-table(it, table-size, (x: 0.5 * flow, y: 0.42 * flow))
  }
  show table: set text(size: table-size)
  show table: set par(leading: 0.5em, justify: false)
  show table: set block(above: 1.2 * flow, below: 1.3 * flow)

  set footnote.entry(separator: line(length: 25%, stroke: 0.5pt + rule-color))
  show footnote.entry: set text(size: 0.85 * size, fill: ink-muted)

  body
}

// --- Page chrome -----------------------------------------------------------
// Nothing on the first page. From the second: a thin footer with the
// document title on the left and `N / M` on the right; a header only when
// there is something to put in it — the brand logo, the frontmatter
// `classification`.

#let classification = doc-meta-get("classification", default: "")

#let page-chrome(body, paper: "a4", margin: (top: 20mm, bottom: 20mm, x: 20mm), size: 8pt) = {
  set page(
    paper: paper,
    margin: margin,
    fill: white,
    header: context if here().page() > 1 and (logo-path != none or classification != "") {
      set text(font: font-body, size: size, fill: ink-muted)
      grid(
        columns: (1fr, 1fr),
        align: (left + horizon, right + horizon),
        if logo-path != none { image(logo-path, height: 2.6 * size) },
        if classification != "" { tag(classification, size: size) },
      )
    },
    footer: context if here().page() > 1 {
      set text(font: font-body, size: size, fill: ink-muted)
      line(length: 100%, stroke: 0.4pt + rule-color)
      v(-0.3 * size)
      grid(
        columns: (1fr, auto),
        doc-meta.title,
        [#counter(page).display() / #counter(page).final().first()],
      )
    },
  )
  body
}

// A page with no chrome at all (cover, closing, full-bleed image).
#let bare-page(body, paper: "a4", margin: 20mm) = {
  set page(paper: paper, margin: margin, fill: white, header: none, footer: none)
  body
}

// The author · date line under a cover title.
#let byline(size) = {
  let parts = (doc-meta.author, doc-meta.date).filter(p => p != "")
  if parts.len() > 0 { text(font: font-body, size: size, fill: ink-muted, parts.join("  ·  ")) }
}

// The table of contents the driver emits for `ResolvedDoc.toc` (pdf only):
// a page of its own in the prose style, without chrome — like a cover, it
// is front matter. The pages after it carry chrome from page 2 as usual.
#let toc(depth: 3) = bare-page(margin: 20mm, prose({
  set outline.entry(fill: box(width: 1fr, repeat(gap: 0.25em, text(fill: rule-color)[.])))
  show outline.entry.where(level: 1): set block(above: 1.1em)
  show outline.entry.where(level: 1): set text(weight: 600)
  outline(depth: depth)
}))
