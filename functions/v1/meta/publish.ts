import type { PagesContext } from "../../_lib/env";
import { jsonResponse, sha256Hex } from "../../_lib/http";

const MAX_META_BYTES = 16 * 1024 * 1024; // 16 MiB safety cap
const CHAMPION_SHARD_COUNT = 16;

function constantTimeEquals(a: string, b: string): boolean {
  if (a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i += 1) {
    diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  }
  return diff === 0;
}

interface RawMetaSnapshot {
  patch?: string;
  total_matches?: number;
  totalMatches?: number;
  tier_lists?: Record<string, Array<Record<string, unknown>>>;
  tierLists?: Record<string, Array<Record<string, unknown>>>;
  builds?: Record<string, Record<string, unknown>>;
}

interface ChampionShardEntry {
  championId: number;
  patch: string;
  totalMatches: number;
  tierEntries: Record<string, Array<Record<string, unknown>>>;
  builds: Array<Record<string, unknown>>;
}

export async function onRequestPost(context: PagesContext): Promise<Response> {
  const { request, env } = context;

  const expectedToken = env.META_PUBLISH_TOKEN?.trim();
  if (!expectedToken) {
    return jsonResponse({ error: "META_PUBLISH_TOKEN secret is not configured." }, 503);
  }
  const auth = request.headers.get("authorization") ?? "";
  const provided = auth.startsWith("Bearer ") ? auth.slice(7).trim() : "";
  if (!provided || !constantTimeEquals(provided, expectedToken)) {
    return jsonResponse({ error: "Unauthorized." }, 401);
  }

  if (!env.STORAGE) {
    return jsonResponse({ error: "R2 storage binding STORAGE is not configured." }, 503);
  }

  const rawBuf = await request.arrayBuffer();
  if (rawBuf.byteLength === 0 || rawBuf.byteLength > MAX_META_BYTES) {
    return jsonResponse({ error: "Dataset payload is empty or exceeds 16 MiB." }, 413);
  }

  let parsed: RawMetaSnapshot;
  try {
    parsed = JSON.parse(new TextDecoder().decode(rawBuf)) as RawMetaSnapshot;
  } catch {
    return jsonResponse({ error: "Invalid JSON dataset payload." }, 400);
  }

  const patch = String(parsed.patch || "unknown").trim();
  const totalMatches = Number(parsed.totalMatches ?? parsed.total_matches ?? 0) || 0;
  const sha256 = await sha256Hex(rawBuf);
  const updatedAt = Math.floor(Date.now() / 1000);
  const tierLists = parsed.tierLists ?? parsed.tier_lists ?? {};
  const buildsMap = parsed.builds ?? {};

  const patchKey = /^[0-9]+\.[0-9]+(\.[0-9]+)?$/.test(patch)
    ? `meta/patches/${patch}.json`
    : null;

  // Build 16 sharded champion lookup maps so publish stays well under the 50 R2 subrequest cap
  // while individual `/v1/meta/champions/:id` requests stay lightweight (~10 KB responses).
  const shards: Array<Record<string, ChampionShardEntry>> = Array.from(
    { length: CHAMPION_SHARD_COUNT },
    () => ({}),
  );
  const indexedChampions = new Set<number>();

  const ensureEntry = (championId: number): ChampionShardEntry => {
    indexedChampions.add(championId);
    const shard = shards[championId % CHAMPION_SHARD_COUNT];
    const key = String(championId);
    if (!shard[key]) {
      shard[key] = {
        championId,
        patch,
        totalMatches,
        tierEntries: {},
        builds: [],
      };
    }
    return shard[key];
  };

  for (const [mode, entries] of Object.entries(tierLists)) {
    if (!Array.isArray(entries)) continue;
    for (const entry of entries) {
      const id = Number(entry.championId ?? entry.champion_id ?? 0);
      if (!Number.isFinite(id) || id <= 0) continue;
      const target = ensureEntry(id);
      if (!target.tierEntries[mode]) target.tierEntries[mode] = [];
      target.tierEntries[mode].push(entry);
    }
  }

  for (const build of Object.values(buildsMap)) {
    if (!build || typeof build !== "object") continue;
    const id = Number(build.championId ?? build.champion_id ?? 0);
    if (!Number.isFinite(id) || id <= 0) continue;
    ensureEntry(id).builds.push(build);
  }

  const tierlistPayload = JSON.stringify({
    patch,
    totalMatches,
    updatedAt,
    tierLists,
  });

  const manifest = {
    patch,
    totalMatches,
    championsIndexed: indexedChampions.size,
    sha256,
    sizeBytes: rawBuf.byteLength,
    updatedAt,
    datasetUrl: "/v1/meta/dataset",
    tierlistUrl: "/v1/meta/tierlist",
    championUrlTemplate: "/v1/meta/champions/{id}",
    patchUrl: patchKey ? `/v1/meta/dataset?patch=${encodeURIComponent(patch)}` : null,
  };

  const puts: Array<Promise<unknown>> = [
    env.STORAGE.put("meta/meta-dataset.json", rawBuf, {
      httpMetadata: {
        contentType: "application/json; charset=utf-8",
        cacheControl: "public, max-age=600",
      },
      customMetadata: { sha256, patch },
    }),
    env.STORAGE.put("meta/tierlist.json", tierlistPayload, {
      httpMetadata: {
        contentType: "application/json; charset=utf-8",
        cacheControl: "public, max-age=600",
      },
      customMetadata: { patch },
    }),
    env.STORAGE.put("meta/latest.json", JSON.stringify(manifest), {
      httpMetadata: {
        contentType: "application/json; charset=utf-8",
        cacheControl: "public, max-age=300",
      },
    }),
  ];

  if (patchKey) {
    puts.push(
      env.STORAGE.put(patchKey, rawBuf, {
        httpMetadata: {
          contentType: "application/json; charset=utf-8",
          cacheControl: "public, max-age=86400",
        },
        customMetadata: { sha256, patch },
      }),
    );
  }

  for (let i = 0; i < CHAMPION_SHARD_COUNT; i += 1) {
    puts.push(
      env.STORAGE.put(`meta/champions-shard/${i}.json`, JSON.stringify(shards[i]), {
        httpMetadata: {
          contentType: "application/json; charset=utf-8",
          cacheControl: "public, max-age=600",
        },
        customMetadata: { patch },
      }),
    );
  }

  await Promise.all(puts);

  if (env.DB) {
    await env.DB.prepare(
      `INSERT INTO meta_index (key, patch, r2_key, sha256, total_matches, updated_at)
       VALUES ('latest', ?, 'meta/meta-dataset.json', ?, ?, ?)
       ON CONFLICT(key) DO UPDATE SET
         patch = excluded.patch,
         r2_key = excluded.r2_key,
         sha256 = excluded.sha256,
         total_matches = excluded.total_matches,
         updated_at = excluded.updated_at`,
    )
      .bind(patch, sha256, totalMatches, updatedAt)
      .run();
  }

  return jsonResponse({ ok: true, manifest });
}
