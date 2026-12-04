// Closing page: the page's own content, centred and large. No page chrome.
#import "/theme.typ": bare-page, prose

#let layout(body) = bare-page(margin: 30mm, align(center + horizon, prose(
  size: 16pt,
  eval(body, mode: "markup"),
)))
