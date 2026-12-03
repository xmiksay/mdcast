// The workspace: one IndexedDB database per browser origin. `files` holds
// `{ path, text }` (editable) or `{ path, bytes }` (binary) records keyed by
// the slash-separated path, which is also the asset manifest key; `options`
// holds the toolbar settings per document path.

const DB_NAME = "mdcast-editor";
let dbPromise = null;

function request(req) {
  return new Promise((resolve, reject) => {
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

function open() {
  dbPromise ??= new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, 1);
    req.onupgradeneeded = () => {
      req.result.createObjectStore("files", { keyPath: "path" });
      req.result.createObjectStore("options", { keyPath: "path" });
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
    req.onblocked = () => reject(new Error("workspace database is open in an older tab"));
  });
  return dbPromise;
}

async function run(stores, mode, body) {
  const db = await open();
  const tx = db.transaction(stores, mode);
  const done = new Promise((resolve, reject) => {
    tx.oncomplete = resolve;
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error ?? new Error("transaction aborted"));
  });
  // Awaited together so a failing body cannot leave `done` rejecting unhandled.
  const [result] = await Promise.all([body(tx), done]);
  return result;
}

export const listFiles = () =>
  run(["files"], "readonly", (tx) => request(tx.objectStore("files").getAll()));

export const putFile = (record) =>
  run(["files"], "readwrite", (tx) => request(tx.objectStore("files").put(record)));

export const deleteFile = (path) =>
  run(["files", "options"], "readwrite", (tx) =>
    Promise.all([
      request(tx.objectStore("files").delete(path)),
      request(tx.objectStore("options").delete(path)),
    ]),
  );

export const renameFile = (from, to) =>
  run(["files", "options"], "readwrite", async (tx) => {
    for (const name of ["files", "options"]) {
      const store = tx.objectStore(name);
      const record = await request(store.get(from));
      if (!record) continue;
      await request(store.delete(from));
      await request(store.put({ ...record, path: to }));
    }
  });

export const getOptions = async (path) =>
  (await run(["options"], "readonly", (tx) => request(tx.objectStore("options").get(path))))?.options ?? null;

export const putOptions = (path, options) =>
  run(["options"], "readwrite", (tx) => request(tx.objectStore("options").put({ path, options })));
