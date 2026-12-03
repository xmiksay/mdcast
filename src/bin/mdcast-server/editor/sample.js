// Seeded into an empty workspace so the first Build produces something.

export const SAMPLE_PATH = "README.md";

export const SAMPLE_TEXT = `---
title: Hello, mdcast
author: You
---

<page class="hero">

# Hello, mdcast

Write Markdown here, pick a target, press **Build** (Ctrl+Enter).

</page>

## Pages and classes

A \`---\` thematic break starts a new page. Wrap a page in
\`<page class="NAME">…</page>\` to choose its layout class explicitly.

- Files live in this browser only (IndexedDB) — nothing is stored on the server.
- Add images with **Upload** or drag & drop, then reference them by path:
  \`![logo](img/logo.png)\`.
- A \`brand.toml\` next to (or above) this document is sent as its brand.

---

## Diagrams

\`\`\`mermaid
flowchart LR
  md[Markdown] --> mdcast --> pdf[PDF / DOCX / slides]
\`\`\`

---

# Thanks
`;
