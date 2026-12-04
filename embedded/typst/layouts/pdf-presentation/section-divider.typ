// Section divider slide: the heading alone, centred.
#import "/theme.typ": page-chrome, prose

#let layout(body) = page-chrome(
  paper: "presentation-16-9",
  margin: (x: 20mm, top: 22mm, bottom: 18mm),
  size: 9pt,
  align(center + horizon, prose(size: 22pt, eval(body, mode: "markup"))),
)
