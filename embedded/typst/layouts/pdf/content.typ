// Default page: flowing A4 prose in the shared minimalist style
// (`/theme.typ`). Page 1 carries no chrome; from page 2 a thin footer shows
// the title and `N / M`, plus a header when the brand has a logo or the
// frontmatter a `classification`.
#import "/theme.typ": page-chrome, prose

#let layout(body) = page-chrome(prose(eval(body, mode: "markup")))
