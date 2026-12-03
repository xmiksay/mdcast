// Turns the workspace + toolbar options into a `RenderMarkdownRequest`, and
// a render outcome into the status area.

import { isFont } from "./workspace.js";

const EXTENSIONS = { pdf: "pdf", "pdf-presentation": "pdf", docx: "docx", odt: "odt", pptx: "pptx", "html-reveal": "html" };
// Only a PDF is safe to open: an opened HTML blob would run under this origin
// and could read the stored token. Office formats just download anyway.
const OPENABLE = new Set(["pdf", "pdf-presentation"]);

// Nearest `brand.toml`, walking up from the document's directory to the root.
export function brandFor(ws, docPath) {
  const dirs = docPath.split("/").slice(0, -1);
  for (let n = dirs.length; n >= 0; n--) {
    const candidate = [...dirs.slice(0, n), "brand.toml"].join("/");
    if (ws.has(candidate)) return candidate;
  }
  return null;
}

export async function buildRequest(ws, docPath, markdown, options) {
  const brandPath = brandFor(ws, docPath);
  const assets = {};
  const snapshots = new Map();
  for (const path of ws.paths()) {
    if (path === docPath || path === brandPath) continue;
    const { digest, bytes } = await ws.snapshot(path);
    assets[path] = digest;
    snapshots.set(digest, bytes);
  }
  const body = {
    markdown,
    target: options.target,
    assets,
    options: {
      html_image_tags: options.htmlImageTags,
      mermaid: options.mermaid,
      qr: options.qr,
      chess: options.chess,
      toc_depth: options.toc ? Number(options.toc) : null,
      layout_assets: options.layoutAssets.split(",").map((s) => s.trim()).filter(Boolean),
      layout_fonts: ws.paths().filter(isFont),
    },
  };
  if (brandPath) body.brand_toml = ws.get(brandPath).text;
  const blobFor = (digest) => (snapshots.has(digest) ? new Blob([snapshots.get(digest)]) : null);
  return { body, brandPath, blobFor };
}

const $ = (id) => document.getElementById(id);
let objectUrl = null;

function setStatus(kind, message, detail = []) {
  const status = $("status");
  status.className = `status ${kind}`;
  status.textContent = message;
  const pre = $("detail");
  pre.hidden = detail.length === 0;
  pre.textContent = detail.join("\n");
}

function link(label, href, attrs) {
  const a = document.createElement("a");
  a.className = "button";
  a.textContent = label;
  a.href = href;
  Object.assign(a, attrs);
  return a;
}

export function showPending(message) {
  setStatus("pending", message);
  $("result").replaceChildren();
}

export function showResult(result, docPath, target, ms) {
  if (objectUrl) URL.revokeObjectURL(objectUrl);
  // A non-PDF keeps no content type of its own: "open link in new tab" on
  // the Download link must not render html-reveal output on this origin.
  const blob = OPENABLE.has(target) ? result.blob : new Blob([result.blob], { type: "application/octet-stream" });
  objectUrl = URL.createObjectURL(blob);
  const headerExt = /\.([A-Za-z0-9]+)$/.exec(result.filename ?? "")?.[1];
  const base = docPath.split("/").pop().replace(/\.[^.]+$/, "");
  const filename = `${base}.${headerExt ?? EXTENSIONS[target] ?? "bin"}`;
  const kib = (result.blob.size / 1024).toFixed(1);
  const uploaded = result.uploaded ? `, uploaded ${result.uploaded} blob(s)` : "";
  setStatus("ok", `Built ${filename} (${kib} KiB) in ${(ms / 1000).toFixed(1)} s${uploaded}.`);
  const links = [];
  if (OPENABLE.has(target)) links.push(link("Open", objectUrl, { target: "_blank", rel: "noopener" }));
  links.push(link("Download", objectUrl, { download: filename }));
  $("result").replaceChildren(...links);
}

export function showError(err, caps) {
  $("result").replaceChildren();
  if (err.status === 503) {
    const wait = err.retryAfter ?? 1;
    setStatus("error", `Server busy — retry after ${wait} s. (${err.message})`);
  } else if (err.status === 413) {
    const limit = caps ? ` (server limit ${(caps.max_upload_bytes / 1048576).toFixed(1)} MiB)` : "";
    setStatus("error", `Request too large${limit}: ${err.message}`);
  } else if (err.status) {
    setStatus("error", `${err.status} ${err.code}: ${err.message}`, err.detail ?? []);
  } else {
    setStatus("error", err.message ?? String(err), err.detail ?? []);
  }
}

export function showInfo(message) {
  setStatus("info", message);
}
