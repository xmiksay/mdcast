// Full-bleed image slide: no margin, no chrome, the image fitted to the
// slide.
#import "/theme.typ": bare-page, prose

#let layout(body) = bare-page(paper: "presentation-16-9", margin: 0pt, prose({
  set image(width: 100%, height: 100%, fit: "contain")
  show image: it => place(center + horizon, it)
  eval(body, mode: "markup")
}))
