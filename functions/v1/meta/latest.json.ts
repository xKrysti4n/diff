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

  const obj = await env.STORAGE.get("meta/latest.json");
  if (!obj) {
    return jsonResponse({ error: "Meta manifest has not been published yet." }, 404);
  }

  const ifNoneMatch = request.headers.get("if-none-match");
  if (ifNoneMatch && ifNoneMatch === obj.httpEtag) {
    return new Response(null, {
      status: 304,
      headers: {
        etag: obj.httpEtag,
        "cache-control": "public, max-age=300",
        "access-control-allow-origin": "*",
      },
    });
  }

  return new Response(obj.body, {
    status: 200,
    headers: {
      "content-type": "application/json; charset=utf-8",
      etag: obj.httpEtag,
      "cache-control": "public, max-age=300",
      "access-control-allow-origin": "*",
      "x-content-type-options": "nosniff",
    },
  });
}
