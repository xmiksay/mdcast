// Cover page: white, a large title under the accent rule, then the author
// and date from the frontmatter. No page chrome.
#import "/theme.typ": accent-rule, bare-page, byline, ink-muted, prose

#let layout(body) = bare-page(margin: (x: 25mm, top: 30mm, bottom: 30mm), {
  v(1fr)
  prose(size: 13pt, {
    set text(fill: ink-muted)
    show heading.where(level: 1): it => block(below: 18pt, {
      accent-rule(width: 18mm, weight: 2.5pt)
      v(14pt)
      text(size: 34pt, it.body)
    })
    eval(body, mode: "markup")
  })
  v(10pt)
  byline(12pt)
  v(2fr)
})
