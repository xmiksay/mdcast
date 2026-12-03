// The render options row. Holds no state of its own beyond the form
// controls; `app.js` loads and saves the values per document.

const TARGET_LABELS = {
  pdf: "PDF",
  "pdf-presentation": "PDF slides",
  docx: "DOCX",
  odt: "ODT",
  pptx: "PPTX",
  "html-reveal": "reveal.js HTML",
};

export const DEFAULT_OPTIONS = {
  target: "pdf",
  mermaid: true,
  qr: false,
  chess: false,
  htmlImageTags: false,
  toc: "",
  layoutAssets: "",
};

const $ = (id) => document.getElementById(id);

export class Toolbar {
  constructor(onChange) {
    this.target = $("target");
    this.toc = $("toc");
    this.layoutAssets = $("layout-assets");
    this.checks = { mermaid: $("opt-mermaid"), qr: $("opt-qr"), chess: $("opt-chess"), htmlImageTags: $("opt-html-image-tags") };
    this.available = { mermaid: true, qr: false, chess: false, htmlImageTags: true };
    for (const el of [this.target, this.toc, this.layoutAssets, ...Object.values(this.checks)]) {
      el.addEventListener("change", () => onChange(this.get()));
    }
  }

  configure(caps) {
    this.target.replaceChildren(
      ...caps.targets.map((t) => new Option(TARGET_LABELS[t] ?? t, t)),
    );
    this.available.qr = caps.generators.includes("qr");
    this.available.chess = caps.generators.includes("fen") || caps.generators.includes("pgn");
    for (const [name, el] of Object.entries(this.checks)) {
      el.closest("label").hidden = !this.available[name];
    }
  }

  set(options) {
    const opts = { ...DEFAULT_OPTIONS, ...options };
    const targets = [...this.target.options].map((o) => o.value);
    this.target.value = targets.includes(opts.target) ? opts.target : (targets[0] ?? "");
    for (const [name, el] of Object.entries(this.checks)) el.checked = Boolean(opts[name]);
    this.toc.value = opts.toc;
    this.layoutAssets.value = opts.layoutAssets;
  }

  get() {
    const options = { target: this.target.value, toc: this.toc.value, layoutAssets: this.layoutAssets.value };
    for (const [name, el] of Object.entries(this.checks)) options[name] = this.available[name] && el.checked;
    return options;
  }
}
