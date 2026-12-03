// The CodeMirror text editor. It lives in a shadow root on purpose: with a
// document root CodeMirror injects a `<style>` element, which the page's CSP
// (`style-src 'self'`, no 'unsafe-inline') blocks; in a shadow root it uses
// constructed stylesheets instead. Colours come in as CSS variables, which
// inherit across the shadow boundary from `editor.css`.

import {
  EditorView, EditorState, Compartment, LanguageSupport, StreamLanguage, basicSetup, classHighlighter,
  indentWithTab, keymap, markdownKeymap, markdownLanguage, syntaxHighlighting, toml,
} from "./codemirror.min.js";

const theme = EditorView.theme({
  "&": { height: "100%", color: "var(--ink)", backgroundColor: "var(--card)", fontSize: "14px" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { fontFamily: "var(--mono)", lineHeight: "1.55" },
  ".cm-content": { caretColor: "var(--accent)" },
  ".cm-cursor": { borderLeftColor: "var(--accent)" },
  ".cm-gutters": { backgroundColor: "var(--panel)", color: "var(--muted)", borderRight: "1px solid var(--line)" },
  ".cm-activeLine": { backgroundColor: "var(--active-line)" },
  ".cm-activeLineGutter": { backgroundColor: "var(--active-line)" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": {
    backgroundColor: "var(--selection) !important",
  },
  ".cm-panels": { backgroundColor: "var(--panel)", color: "var(--ink)" },
  ".cm-tooltip": { backgroundColor: "var(--panel)", color: "var(--ink)", border: "1px solid var(--line)" },
  ".tok-heading": { color: "var(--accent)", fontWeight: "700" },
  ".tok-emphasis": { fontStyle: "italic" },
  ".tok-strong": { fontWeight: "700" },
  ".tok-link, .tok-url": { color: "var(--link)" },
  ".tok-keyword, .tok-meta, .tok-processingInstruction": { color: "var(--muted)" },
  ".tok-string, .tok-string2": { color: "var(--string)" },
  ".tok-number, .tok-bool, .tok-atom": { color: "var(--number)" },
  ".tok-comment": { color: "var(--muted)", fontStyle: "italic" },
  ".tok-monospace": { fontFamily: "var(--mono)", color: "var(--string)" },
  ".tok-propertyName, .tok-variableName, .tok-typeName": { color: "var(--link)" },
  ".tok-quote": { color: "var(--muted)" },
});

function languageFor(path) {
  if (/\.(md|markdown)$/i.test(path)) return new LanguageSupport(markdownLanguage);
  if (/\.toml$/i.test(path)) return StreamLanguage.define(toml);
  return [];
}

export class EditorPane {
  // `onChange(path, text)` fires on every edit of the open file;
  // `onBuild()` on Ctrl/Cmd+Enter inside the editor.
  constructor(host, { onChange, onBuild }) {
    const root = host.attachShadow({ mode: "open" });
    this.language = new Compartment();
    this.states = new Map();
    this.path = null;
    this.onChange = onChange;
    this.extensions = [
      keymap.of([{ key: "Mod-Enter", run: () => (onBuild(), true) }, indentWithTab, ...markdownKeymap]),
      basicSetup,
      syntaxHighlighting(classHighlighter),
      EditorView.lineWrapping,
      theme,
      EditorView.updateListener.of((update) => {
        if (update.docChanged && this.path) this.onChange(this.path, update.state.doc.toString());
      }),
    ];
    this.view = new EditorView({ parent: root, root });
  }

  // Each file keeps its own EditorState so switching back preserves its
  // undo history and cursor.
  show(path, text) {
    if (this.path) this.states.set(this.path, this.view.state);
    let state = this.states.get(path);
    if (!state || state.doc.toString() !== text) {
      state = EditorState.create({
        doc: text,
        extensions: [...this.extensions, this.language.of(languageFor(path))],
      });
    }
    this.path = path;
    this.view.setState(state);
  }

  clear() {
    if (this.path) this.states.set(this.path, this.view.state);
    this.path = null;
    this.view.setState(EditorState.create({ doc: "", extensions: [EditorState.readOnly.of(true), theme] }));
  }

  forget(path) {
    this.states.delete(path);
    if (this.path === path) this.path = null;
  }

  text() {
    return this.view.state.doc.toString();
  }

  focus() {
    this.view.focus();
  }
}
