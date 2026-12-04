// Callout / pull-quote slide: the quote centred, in the shared quote style
// (thin accent rule, light surface).
#import "/theme.typ": page-chrome, prose

#let layout(body) = page-chrome(
  paper: "presentation-16-9",
  margin: (x: 20mm, top: 22mm, bottom: 18mm),
  size: 9pt,
  align(center + horizon, block(width: 78%, {
    set align(left)
    prose(size: 24pt, eval(body, mode: "markup"))
  })),
)
