// Title slide: white, a large title under the accent rule, then the author
// and date from the frontmatter. No chrome.
#import "/theme.typ": accent-rule, bare-page, byline, ink-muted, prose

#let layout(body) = bare-page(paper: "presentation-16-9", margin: (x: 26mm, y: 20mm), {
  v(1fr)
  prose(size: 20pt, {
    set text(fill: ink-muted)
    show heading.where(level: 1): it => block(below: 18pt, {
      accent-rule(width: 22mm, weight: 3pt)
      v(16pt)
      text(size: 46pt, it.body)
    })
    eval(body, mode: "markup")
  })
  v(12pt)
  byline(16pt)
  v(1.4fr)
})
