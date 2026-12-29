import type { PagesContext } from "../../../../_lib/env";
import { jsonResponse, optionsResponse } from "../../../../_lib/http";
import { parseRiotIdParam, resolveRegion } from "../../../../_lib/regions";
import { RiotApiError } from "../../../../_lib/riot";
import { findSummoner, getOrComputeWrapped } from "../../../../_lib/store";

export function onRequestOptions(): Response {
  return optionsResponse("GET, OPTIONS");
}

export async function onRequestGet(
  context: PagesContext<{ year: string; region: string; riotId: string }>,
): Promise<Response> {
  const { request, env, params } = context;
  if (!env.DB) {
    return jsonResponse({ error: "Database binding DB is not configured." }, 503);
  }

  const year = Number.parseInt(params.year ?? "", 10);
  if (!Number.isFinite(year) || year < 2023 || year > 2035) {
    return jsonResponse({ error: "Unsupported Wrapped year." }, 400);
  }

  const region = resolveRegion(params.region);
  if (!region) {
    return jsonResponse({ error: "Unsupported region." }, 400);
  }

  const parsed = parseRiotIdParam(params.riotId);
  if (!parsed) {
    return jsonResponse({ error: "Invalid Riot ID." }, 400);
  }

  const summoner = await findSummoner(env.DB, region.slug, parsed.riotIdLower);
  if (!summoner) {
    return jsonResponse(
      { error: "Summoner not indexed yet. Open and refresh their profile first." },
      404,
    );
  }

  const force = new URL(request.url).searchParams.get("force") === "1";
  try {
    const wrapped = await getOrComputeWrapped(env, summoner, year, force);
    return jsonResponse(wrapped, 200, {
      "cache-control": "public, max-age=300",
    });
  } catch (err) {
    if (err instanceof RiotApiError) {
      return jsonResponse({ error: err.message }, err.status);
    }
    return jsonResponse({ error: "Failed to compute Wrapped summary." }, 500);
  }
}
