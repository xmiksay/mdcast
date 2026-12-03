// The left pane: file list and the new / rename / delete / upload actions,
// including drag & drop anywhere on the page.

import { isText, normalizePath } from "./workspace.js";

export class FilesUi {
  // `hooks`: open(path), renamed(from, to), removed(path), error(err),
  // warn(message), maxUploadBytes() (null while capabilities are unknown).
  constructor(workspace, hooks) {
    this.ws = workspace;
    this.hooks = hooks;
    this.active = null;
    this.list = document.getElementById("file-list");
    this.input = document.getElementById("upload-input");

    this.list.addEventListener("click", (e) => {
      const item = e.target.closest("[data-path]");
      if (item) this.hooks.open(item.dataset.path);
    });
    document.getElementById("new-file").addEventListener("click", () => this.guard(() => this.create()));
    document.getElementById("rename-file").addEventListener("click", () => this.guard(() => this.rename()));
    document.getElementById("delete-file").addEventListener("click", () => this.guard(() => this.remove()));
    document.getElementById("upload-file").addEventListener("click", () => this.input.click());
    this.input.addEventListener("change", () =>
      this.guard(async () => {
        await this.addFiles(this.input.files);
        this.input.value = "";
      }),
    );
    this.watchDrops();
  }

  async guard(action) {
    try {
      await action();
    } catch (err) {
      this.hooks.error(err);
    }
  }

  render(active) {
    this.active = active;
    this.list.replaceChildren(
      ...this.ws.paths().map((path) => {
        const li = document.createElement("li");
        const button = document.createElement("button");
        button.type = "button";
        button.dataset.path = path;
        button.className = path === active ? "file active" : "file";
        if (!isText(path)) button.classList.add("asset");
        const slash = path.lastIndexOf("/");
        if (slash >= 0) {
          const dir = document.createElement("span");
          dir.className = "dir";
          dir.textContent = path.slice(0, slash + 1);
          button.append(dir);
        }
        button.append(path.slice(slash + 1));
        button.title = path;
        li.append(button);
        return li;
      }),
    );
    for (const id of ["rename-file", "delete-file"]) document.getElementById(id).disabled = !active;
  }

  async create() {
    const answer = prompt("New file path (e.g. slides.md, brand.toml, layouts/hero.typ):", "untitled.md");
    if (answer === null) return;
    const path = normalizePath(answer);
    if (this.ws.has(path)) throw new Error(`${path} already exists`);
    if (!isText(path)) throw new Error(`${path} is not a text file type; upload binary files instead`);
    await this.ws.put({ path, text: "" });
    this.hooks.open(path);
  }

  async rename() {
    const from = this.active;
    const answer = prompt(`Rename ${from} to:`, from);
    if (answer === null) return;
    const to = normalizePath(answer);
    if (to === from) return;
    if (isText(from) !== isText(to)) throw new Error("Renaming cannot change a file between text and binary");
    await this.ws.rename(from, to);
    this.hooks.renamed(from, to);
  }

  async remove() {
    const path = this.active;
    if (!confirm(`Delete ${path}? This cannot be undone.`)) return;
    await this.ws.remove(path);
    this.hooks.removed(path);
  }

  // A dropped or picked file lands at the workspace root under its own
  // name; Rename moves it into a folder.
  async addFiles(files) {
    let last = null;
    const limit = this.hooks.maxUploadBytes();
    const oversized = [];
    for (const file of files) {
      const path = normalizePath(file.name);
      if (this.ws.has(path) && !confirm(`${path} already exists. Replace it?`)) continue;
      const record = isText(path)
        ? { path, text: await file.text() }
        : { path, bytes: new Uint8Array(await file.arrayBuffer()) };
      await this.ws.put(record);
      last = path;
      if (limit !== null && file.size > limit) oversized.push(path);
    }
    if (last) this.hooks.open(last);
    // Not refused: the user may still rename it out of the way, or build a
    // document that does not need it uploaded.
    if (oversized.length) {
      const mib = (limit / 1048576).toFixed(1);
      this.hooks.warn(`${oversized.join(", ")} exceeds the server's ${mib} MiB request limit; a build that uploads it will fail.`);
    }
  }

  watchDrops() {
    const body = document.body;
    let depth = 0;
    const isFileDrag = (e) => e.dataTransfer?.types.includes("Files");
    body.addEventListener("dragenter", (e) => {
      if (!isFileDrag(e)) return;
      depth++;
      body.classList.add("dropping");
    });
    body.addEventListener("dragleave", (e) => {
      if (!isFileDrag(e)) return;
      if (--depth <= 0) {
        depth = 0;
        body.classList.remove("dropping");
      }
    });
    body.addEventListener("dragover", (e) => {
      if (isFileDrag(e)) e.preventDefault();
    });
    // Capture phase: CodeMirror would otherwise insert the dropped file's
    // bytes into the open document as text.
    body.addEventListener(
      "drop",
      (e) => {
        if (!isFileDrag(e)) return;
        e.preventDefault();
        e.stopPropagation();
        depth = 0;
        body.classList.remove("dropping");
        this.guard(() => this.addFiles(e.dataTransfer.files));
      },
      { capture: true },
    );
  }
}
