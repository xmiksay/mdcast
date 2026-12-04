// Callout / pull-quote page: the quote centred on its page, larger, in the
// shared quote style (thin accent rule, light surface).
#import "/theme.typ": page-chrome, prose

#let layout(body) = page-chrome(align(center + horizon, block(width: 82%, {
  set align(left)
  prose(size: 15pt, eval(body, mode: "markup"))
})))
