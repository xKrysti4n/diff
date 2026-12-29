import type { PagesContext } from "../../_lib/env";
import { jsonResponse, optionsResponse } from "../../_lib/http";

export function onRequestOptions(): Response {
  return optionsResponse("GET, OPTIONS");
}

export async function onRequestGet(context: PagesContext): Promise<Response> {
  const { request, env } = context;
  if (!env.STORAGE) {
    return jsonResponse({ error: "R2 storage binding STORAGE is not configured." }, 503);
  }

  const url = new URL(request.url);
  const patch = url.searchParams.get("patch")?.trim();
  const key =
    patch && /^[0-9]+\.[0-9]+(\.[0-9]+)?$/.test(patch)
      ? `meta/patches/${patch}.json`
      : "meta/meta-dataset.json";

  const obj = await env.STORAGE.get(key);
  if (!obj) {
    return jsonResponse({ error: `Meta dataset not found for key '${key}'.` }, 404);
  }

  const ifNoneMatch = request.headers.get("if-none-match");
  if (ifNoneMatch && ifNoneMatch === obj.httpEtag) {
    return new Response(null, {
      status: 304,
      headers: {
        etag: obj.httpEtag,
        "cache-control": "public, max-age=600",
        "access-control-allow-origin": "*",
      },
    });
  }

  const headers: Record<string, string> = {
    "content-type": "application/json; charset=utf-8",
    etag: obj.httpEtag,
    "cache-control": "public, max-age=600",
    "access-control-allow-origin": "*",
    "x-content-type-options": "nosniff",
  };
  if (obj.customMetadata?.sha256) {
    headers["x-diff-sha256"] = obj.customMetadata.sha256;
  }

  return new Response(obj.body, { status: 200, headers });
}
