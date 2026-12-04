// Section divider: the heading alone, centred on its page.
#import "/theme.typ": page-chrome, prose

#let layout(body) = page-chrome(align(center + horizon, prose(
  size: 14pt,
  eval(body, mode: "markup"),
)))
