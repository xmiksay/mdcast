// Default slide: the shared minimalist style (`/theme.typ`) at slide sizes.
// From slide 2 a thin footer shows the title and `N / M`.
#import "/theme.typ": page-chrome, prose

#let layout(body) = page-chrome(
  paper: "presentation-16-9",
  margin: (x: 20mm, top: 22mm, bottom: 18mm),
  size: 9pt,
  prose(size: 17pt, eval(body, mode: "markup")),
)
