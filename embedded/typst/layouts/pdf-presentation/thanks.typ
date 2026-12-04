// Closing slide: the slide's own content, centred and large. No chrome.
#import "/theme.typ": bare-page, prose

#let layout(body) = bare-page(paper: "presentation-16-9", margin: 24mm, align(
  center + horizon,
  prose(size: 26pt, eval(body, mode: "markup")),
))
