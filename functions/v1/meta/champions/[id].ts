import type { PagesContext } from "../../../_lib/env";
import { jsonResponse, optionsResponse } from "../../../_lib/http";

const CHAMPION_SHARD_COUNT = 16;

export function onRequestOptions(): Response {
  return optionsResponse("GET, OPTIONS");
}

export async function onRequestGet(
  context: PagesContext<{ id: string }>,
): Promise<Response> {
  const { request, env, params } = context;
  if (!env.STORAGE) {
    return jsonResponse({ error: "R2 storage binding STORAGE is not configured." }, 503);
  }

  const id = Number.parseInt(params.id ?? "", 10);
  if (!Number.isFinite(id) || id <= 0) {
    return jsonResponse({ error: "Champion id must be a positive integer." }, 400);
  }

  const shardIndex = id % CHAMPION_SHARD_COUNT;
  const obj = await env.STORAGE.get(`meta/champions-shard/${shardIndex}.json`);
  if (!obj) {
    return jsonResponse({ error: "Champion meta shards have not been published yet." }, 404);
  }

  const etag = `"${obj.etag}-c${id}"`;
  const ifNoneMatch = request.headers.get("if-none-match");
  if (ifNoneMatch && ifNoneMatch === etag) {
    return new Response(null, {
      status: 304,
      headers: {
        etag,
        "cache-control": "public, max-age=600",
        "access-control-allow-origin": "*",
      },
    });
  }

  const shard = await obj.json<Record<string, unknown>>();
  const championData = shard[String(id)];
  if (!championData) {
    return jsonResponse({ error: `No meta build data found for champion ${id}.` }, 404);
  }

  return jsonResponse(championData, 200, {
    etag,
    "cache-control": "public, max-age=600",
  });
}
