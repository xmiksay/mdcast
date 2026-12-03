// mdcast-server's HTTP protocol, as `mdcast-client` speaks it: render with a
// manifest, on 409 upload exactly the named blobs, retry exactly once.

export class ApiError extends Error {
  constructor(status, code, message, { detail = [], retryAfter = null } = {}) {
    super(message);
    this.status = status;
    this.code = code;
    this.detail = detail;
    this.retryAfter = retryAfter;
  }
}

function headers(token, extra = {}) {
  return token ? { ...extra, Authorization: `Bearer ${token}` } : extra;
}

async function send(path, init) {
  try {
    return await fetch(path, init);
  } catch (err) {
    throw new ApiError(0, "network", `Cannot reach the server: ${err.message}`);
  }
}

async function toError(res) {
  let body = null;
  try {
    body = await res.json();
  } catch {
    // A proxy's HTML error page or an empty body: fall back to the status.
  }
  const retry = Number.parseInt(res.headers.get("retry-after") ?? "", 10);
  return new ApiError(
    res.status,
    typeof body?.code === "string" ? body.code : "http",
    typeof body?.message === "string" ? body.message : `HTTP ${res.status} ${res.statusText}`,
    {
      detail: Array.isArray(body?.detail) ? body.detail.map(String) : [],
      retryAfter: Number.isFinite(retry) ? retry : null,
    },
  );
}

export async function capabilities() {
  const res = await send("/v1/capabilities", { headers: { Accept: "application/json" } });
  if (!res.ok) throw await toError(res);
  return res.json();
}

// `blobFor(digest)` returns the Blob for a digest the manifest declared, or
// null. Duplicate digests (two keys, same bytes) are uploaded once.
async function upload(missing, blobFor, token) {
  const form = new FormData();
  const seen = new Set();
  for (const { key, digest } of missing) {
    if (seen.has(digest)) continue;
    seen.add(digest);
    const blob = await blobFor(digest);
    if (!blob) {
      throw new ApiError(0, "unknown_digest", `Server asked for ${key} (${digest}), which this workspace does not have`);
    }
    form.append(digest, blob, key.split("/").pop());
  }
  const res = await send("/v1/blobs", { method: "POST", headers: headers(token), body: form });
  if (!res.ok) throw await toError(res);
}

function postRender(body, token) {
  return send("/v1/render", {
    method: "POST",
    headers: headers(token, { "Content-Type": "application/json" }),
    body: JSON.stringify(body),
  });
}

function dispositionFilename(value) {
  const match = /filename="([^"]*)"/i.exec(value ?? "");
  return match ? match[1] : null;
}

// Resolves to `{ blob, filename, contentType, uploaded }`; every failure is an
// ApiError. `uploaded` counts the blobs a 409 made us send.
export async function render(body, blobFor, token) {
  let res = await postRender(body, token);
  let uploaded = 0;
  if (res.status === 409) {
    const { missing } = await res.json();
    await upload(missing, blobFor, token);
    uploaded = new Set(missing.map((m) => m.digest)).size;
    res = await postRender(body, token);
    if (res.status === 409) {
      const again = await res.json();
      const keys = again.missing.map((m) => m.key).join(", ");
      throw new ApiError(409, "blobs_still_missing", `Blobs still missing after upload: ${keys}`);
    }
  }
  if (!res.ok) throw await toError(res);
  return {
    blob: await res.blob(),
    filename: dispositionFilename(res.headers.get("content-disposition")),
    contentType: res.headers.get("content-type") ?? "application/octet-stream",
    uploaded,
  };
}
