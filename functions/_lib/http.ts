export function jsonResponse(
  body: unknown,
  status = 200,
  extraHeaders: Record<string, string> = {},
): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: {
      "content-type": "application/json; charset=utf-8",
      "cache-control": "no-store",
      "access-control-allow-origin": "*",
      "x-content-type-options": "nosniff",
      ...extraHeaders,
    },
  });
}

export function optionsResponse(methods = "GET, POST, OPTIONS"): Response {
  return new Response(null, {
    status: 204,
    headers: {
      "access-control-allow-origin": "*",
      "access-control-allow-methods": methods,
      "access-control-allow-headers": "content-type, authorization, if-none-match",
      "access-control-max-age": "86400",
    },
  });
}

/**
 * Lightweight per-IP rate limiter backed by the Cloudflare Cache API (zero cost).
 */
export async function checkIpRateLimit(
  request: Request,
  bucket: string,
  maxRequests: number,
  windowSeconds: number,
): Promise<boolean> {
  const cache = (globalThis as { caches?: { default?: Cache } }).caches?.default;
  if (!cache) return false;

  const ip = request.headers.get("CF-Connecting-IP") || "local";
  const key = new Request(
    `https://diff-ratelimit.internal/${encodeURIComponent(bucket)}/${encodeURIComponent(ip)}`,
    { method: "GET" },
  );

  const hit = await cache.match(key);
  const count = hit ? Number.parseInt(await hit.text(), 10) || 0 : 0;
  if (count >= maxRequests) return true;

  await cache.put(
    key,
    new Response(String(count + 1), {
      headers: { "Cache-Control": `max-age=${windowSeconds}` },
    }),
  );
  return false;
}

export async function sha256Hex(data: ArrayBuffer | Uint8Array): Promise<string> {
  const bytes = data instanceof Uint8Array ? data : new Uint8Array(data);
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  const digest = await crypto.subtle.digest("SHA-256", copy);
  return Array.from(new Uint8Array(digest))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

export async function gzipString(input: string): Promise<{ bytes: Uint8Array; compressed: boolean }> {
  const raw = new TextEncoder().encode(input);
  if (typeof CompressionStream === "undefined") {
    return { bytes: raw, compressed: false };
  }
  const stream = new Blob([raw]).stream().pipeThrough(new CompressionStream("gzip"));
  const buf = await new Response(stream).arrayBuffer();
  return { bytes: new Uint8Array(buf), compressed: true };
}

export async function gunzipToString(
  bytes: ArrayBuffer,
  compressed: boolean,
): Promise<string> {
  if (!compressed || typeof DecompressionStream === "undefined") {
    return new TextDecoder().decode(bytes);
  }
  const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip"));
  return await new Response(stream).text();
}
