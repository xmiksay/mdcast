// Entry point: wires the workspace, file list, editor, toolbar and the build.

import * as api from "./api.js";
import * as store from "./store.js";
import { Workspace, isMarkdown, isText, isImage } from "./workspace.js";
import { FilesUi } from "./files-ui.js";
import { EditorPane } from "./editor-pane.js";
import { Toolbar, DEFAULT_OPTIONS } from "./toolbar.js";
import { brandFor, buildRequest, showError, showInfo, showPending, showResult } from "./build.js";
import { askToken, forgetToken, loadToken } from "./token.js";

const $ = (id) => document.getElementById(id);
const LAST_OPEN = "mdcast-editor-open";

const ws = new Workspace((err) => report(err));
let caps = null;
let token = loadToken();
let active = null; // file shown in the right pane
let docPath = null; // markdown document Build renders
let building = false;

const report = (err) => showError(err, caps);

const toolbar = new Toolbar((options) => {
  if (docPath) store.putOptions(docPath, options).catch(report);
});

const editor = new EditorPane($("editor"), {
  onChange: (path, text) => ws.edit(path, text),
  onBuild: () => build(),
});

const files = new FilesUi(ws, {
  open: (path) => open(path),
  renamed: (from, to) => {
    editor.forget(from);
    if (docPath === from) docPath = to;
    open(active === from ? to : active);
  },
  removed: (path) => {
    editor.forget(path);
    if (docPath === path) docPath = null;
    open(active === path ? null : active);
  },
  error: report,
  warn: (message) => showInfo(`Warning: ${message}`),
  maxUploadBytes: () => caps?.max_upload_bytes ?? null,
});

function refreshHeader() {
  $("doc-name").textContent = docPath ?? "none — open a .md file";
  $("brand-used").textContent = (docPath && brandFor(ws, docPath)) ?? "none";
  $("build").disabled = !docPath || building;
}

// A data: URL rather than a blob: one, so "open image in new tab" cannot
// turn an SVG into a document running on this origin.
const IMAGE_TYPES = { png: "image/png", jpg: "image/jpeg", jpeg: "image/jpeg", gif: "image/gif", webp: "image/webp", svg: "image/svg+xml" };
let previewSeq = 0;

function dataUrl(path) {
  const type = IMAGE_TYPES[path.split(".").pop().toLowerCase()] ?? "application/octet-stream";
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result);
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(new Blob([ws.bytes(path)], { type }));
  });
}

function showBinary(path) {
  $("binary-name").textContent = path;
  $("binary-size").textContent = `${(ws.size(path) / 1024).toFixed(1)} KiB`;
  $("binary-ref").textContent = isImage(path) ? `![](${path})` : path;
  const img = $("binary-preview");
  img.hidden = !isImage(path);
  img.removeAttribute("src");
  // A ticket, not a path check: re-uploading the same name must not let the
  // older, slower read win.
  const ticket = ++previewSeq;
  if (isImage(path)) {
    dataUrl(path)
      .then((url) => {
        if (ticket === previewSeq) img.src = url;
      })
      .catch(report);
  }
}

async function open(path) {
  ws.flush().catch(report);
  if (path && !ws.has(path)) path = null;
  active = path;
  try {
    localStorage.setItem(LAST_OPEN, path ?? "");
  } catch {
    // Not remembering the open file across reloads is harmless.
  }
  const text = path && isText(path);
  $("editor").hidden = !text;
  $("binary-view").hidden = !path || text;
  $("empty-view").hidden = Boolean(path);
  if (text) editor.show(path, ws.get(path).text);
  else editor.clear();
  if (path && !text) showBinary(path);
  if (path && isMarkdown(path) && path !== docPath) {
    docPath = path;
    toolbar.set((await store.getOptions(path).catch(report)) ?? DEFAULT_OPTIONS);
  }
  files.render(active);
  refreshHeader();
  if (text) editor.focus();
}

async function build(retried = false) {
  if (!docPath) return showInfo("Open a Markdown (.md) file to build it.");
  if (building) return;
  building = true;
  refreshHeader();
  const started = performance.now();
  const options = toolbar.get();
  try {
    showPending(`Hashing workspace for ${docPath}…`);
    await ws.flush();
    const { body, blobFor } = await buildRequest(ws, docPath, ws.get(docPath).text, options);
    showPending(`Rendering ${docPath} as ${options.target}…`);
    const result = await api.render(body, blobFor, token);
    showResult(result, docPath, options.target, performance.now() - started);
  } catch (err) {
    if (err.status === 401) forgetToken();
    if (err.status === 401 && !retried) {
      building = false;
      token = await askToken("The server rejected the token. Enter a valid one to build.");
      if (token) return await build(true);
      return showError(err, caps);
    }
    showError(err, caps);
  } finally {
    building = false;
    refreshHeader();
  }
}

async function init() {
  $("build").addEventListener("click", () => build());
  window.addEventListener("pagehide", () => ws.flush().catch(report));
  // Mobile browsers may kill a backgrounded tab without ever firing pagehide.
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") ws.flush().catch(report);
  });
  $("forget-token").addEventListener("click", () => {
    forgetToken();
    token = null;
    showInfo("Token forgotten. You will be asked again when the server needs one.");
  });
  document.addEventListener("keydown", (e) => {
    // The editor binds the same chord itself and marks the event handled.
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey) && !e.defaultPrevented) {
      e.preventDefault();
      build();
    }
  });

  try {
    caps = await api.capabilities();
    $("version").textContent = `server v${caps.version}`;
  } catch (err) {
    report(err);
  }
  // Without capabilities only the always-present typst targets are offered.
  toolbar.configure(caps ?? { targets: ["pdf", "pdf-presentation"], generators: [] });

  try {
    await ws.load();
  } catch (err) {
    showError(new Error(`Cannot open the browser workspace (IndexedDB): ${err.message}`));
    return;
  }
  let last = null;
  try {
    last = localStorage.getItem(LAST_OPEN);
  } catch {
    // Fall through to the first Markdown file.
  }
  await open(ws.has(last) ? last : (ws.paths().find(isMarkdown) ?? null));

  if (caps?.auth_required && !token) {
    token = await askToken("This server requires a token for rendering.");
  }
}

init().catch(report);
