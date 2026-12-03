// The only CodeMirror surface the live editor (src/bin/mdcast-server/editor/)
// imports. Bundled by `make vendor-codemirror`; keep it to what app code uses.
// `markdown()` is deliberately not exported: it pulls in lang-html (+ CSS and
// JavaScript parsers) for embedded HTML, tripling the bundle.
export { basicSetup } from "codemirror";
export { EditorView, keymap } from "@codemirror/view";
export { EditorState, Compartment } from "@codemirror/state";
export { LanguageSupport, StreamLanguage, syntaxHighlighting } from "@codemirror/language";
export { indentWithTab } from "@codemirror/commands";
export { markdownLanguage, markdownKeymap } from "@codemirror/lang-markdown";
export { toml } from "@codemirror/legacy-modes/mode/toml";
export { classHighlighter } from "@lezer/highlight";
