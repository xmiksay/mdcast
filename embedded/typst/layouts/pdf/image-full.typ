// Full-page image: no margin, no chrome, the image fitted to the page.
#import "/theme.typ": bare-page, prose

#let layout(body) = bare-page(margin: 0pt, prose({
  set image(width: 100%, height: 100%, fit: "contain")
  show image: it => place(center + horizon, it)
  eval(body, mode: "markup")
}))
