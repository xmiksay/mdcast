// In-memory view of the IndexedDB workspace, plus the per-file digest cache
// the build needs. Every mutation is persisted before it resolves, except
// editor keystrokes: `edit()` updates memory at once and writes to IndexedDB
// debounced; `flush()` forces the pending writes out.

import * as store from "./store.js";
import { sha256 } from "./sha256.js";
import { SAMPLE_PATH, SAMPLE_TEXT } from "./sample.js";

const TEXT_EXT = new Set(["md", "markdown", "toml", "typ", "css", "json", "txt", "csv", "yaml", "yml"]);
const encoder = new TextEncoder();
const PERSIST_DELAY_MS = 300;

const extension = (path) => /\.([^./]+)$/.exec(path)?.[1].toLowerCase() ?? "";
export const isText = (path) => TEXT_EXT.has(extension(path));
export const isMarkdown = (path) => ["md", "markdown"].includes(extension(path));
export const isFont = (path) => ["ttf", "otf"].includes(extension(path));
export const isImage = (path) => ["png", "jpg", "jpeg", "gif", "webp", "svg"].includes(extension(path));

// Manifest keys are flat slash-separated paths; reject anything that would
// read like a filesystem escape or an empty segment.
export function normalizePath(input) {
  const path = input.trim().replace(/^\/+/, "");
  const parts = path.split("/");
  if (!path || path.includes("\\") || parts.some((p) => p === "" || p === "." || p === "..")) {
    throw new Error(`Invalid path "${input}": use slash-separated names like img/logo.png`);
  }
  return path;
}

export class Workspace {
  // `onError` receives failures of the debounced background writes.
  constructor(onError) {
    this.files = new Map();
    this.versions = new Map();
    this.digests = new Map();
    // One workspace-wide clock, so a path deleted and re-added can never
    // reuse a version and match a stale cached digest.
    this.clock = 0;
    this.dirty = new Set();
    this.timer = null;
    this.onError = onError;
  }

  async load() {
    for (const record of await store.listFiles()) {
      this.files.set(record.path, record);
      this.versions.set(record.path, ++this.clock);
    }
    if (this.files.size === 0) await this.put({ path: SAMPLE_PATH, text: SAMPLE_TEXT });
  }

  paths() {
    return [...this.files.keys()].sort();
  }

  has(path) {
    return this.files.has(path);
  }

  get(path) {
    return this.files.get(path);
  }

  bytes(path) {
    const record = this.files.get(path);
    return record.text !== undefined ? encoder.encode(record.text) : record.bytes;
  }

  size(path) {
    return this.bytes(path).length;
  }

  async put(record) {
    this.files.set(record.path, record);
    this.versions.set(record.path, ++this.clock);
    this.dirty.delete(record.path);
    await store.putFile(record);
  }

  edit(path, text) {
    this.files.set(path, { path, text });
    this.versions.set(path, ++this.clock);
    this.dirty.add(path);
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.flush().catch(this.onError), PERSIST_DELAY_MS);
  }

  async flush() {
    clearTimeout(this.timer);
    const paths = [...this.dirty];
    this.dirty.clear();
    for (const path of paths) {
      if (this.files.has(path)) await store.putFile(this.files.get(path));
    }
  }

  async rename(from, to) {
    if (this.files.has(to)) throw new Error(`${to} already exists`);
    await this.flush();
    await store.renameFile(from, to);
    this.files.set(to, { ...this.files.get(from), path: to });
    this.files.delete(from);
    this.versions.set(to, ++this.clock);
    this.versions.delete(from);
    this.digests.delete(from);
  }

  async remove(path) {
    await this.flush();
    await store.deleteFile(path);
    this.files.delete(path);
    this.versions.delete(path);
    this.digests.delete(path);
  }

  // `{ digest, bytes }` taken at one instant, so an upload sends exactly the
  // bytes that were hashed even if the file changes or goes away meanwhile.
  // Digests are cached per content version: a build only rehashes what changed.
  async snapshot(path) {
    const version = this.versions.get(path);
    const bytes = this.bytes(path);
    const cached = this.digests.get(path);
    if (cached && cached.version === version) return { digest: cached.digest, bytes };
    const digest = await sha256(bytes);
    this.digests.set(path, { version, digest });
    return { digest, bytes };
  }
}
