// Seeded into an empty workspace so the first Build produces something.

export const SAMPLE_PATH = "README.md";

export const SAMPLE_TEXT = `---
title: Hello, mdcast
author: You
---

# Hello, mdcast

Write Markdown here, pick a target, press **Build** (Ctrl+Enter). Links
look like [this one](#), in the accent colour.

## What a page can hold

| Element | Markdown           | Notes                                  |
|---------|--------------------|----------------------------------------|
| Table   | pipes and dashes   | Columns are fitted to their content    |
| Code    | fenced, \`inline\`   | On a light surface, in Source Code Pro |
| Quote   | \`> text\`           | A thin accent rule on the left         |

- Files live in this browser only (IndexedDB) — nothing is stored on the server.
- Reference uploaded images by path: \`![logo](img/logo.png)\`.
- A \`brand.toml\` next to (or above) this document sets colours, fonts and a logo.

> A \`---\` thematic break starts a new page; \`<page class="hero">…</page>\`
> picks a layout class explicitly.

\`\`\`rust
fn main() {
    println!("hello, mdcast");
}
\`\`\`

---

<page class="thanks">

Thanks for trying **mdcast**.

</page>
`;
