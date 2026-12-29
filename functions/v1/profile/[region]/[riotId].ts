import type { PagesContext } from "../../../_lib/env";
import { jsonResponse, optionsResponse } from "../../../_lib/http";
import { parseRiotIdParam, resolveRegion } from "../../../_lib/regions";
import { RiotApiError } from "../../../_lib/riot";
import {
  buildProfileView,
  findSummoner,
  getCooldownSec,
  refreshProfileFromRiot,
} from "../../../_lib/store";

export function onRequestOptions(): Response {
  return optionsResponse("GET, OPTIONS");
}

export async function onRequestGet(
  context: PagesContext<{ region: string; riotId: string }>,
): Promise<Response> {
  const { request, env, params } = context;
  if (!env.DB) {
    return jsonResponse({ error: "Database binding DB is not configured." }, 503);
  }

  const region = resolveRegion(params.region);
  if (!region) {
    return jsonResponse({ error: "Unsupported region." }, 400);
  }

  const parsed = parseRiotIdParam(params.riotId);
  if (!parsed) {
    return jsonResponse(
      { error: "Invalid Riot ID. Expected format: GameName-TagLine (e.g. Krysti4n-2137)." },
      400,
    );
  }

  const summoner = await findSummoner(env.DB, region.slug, parsed.riotIdLower);
  if (summoner) {
    const profile = await buildProfileView(env.DB, summoner, getCooldownSec(env));
    return jsonResponse({ found: true, cached: true, profile }, 200, {
      "cache-control": "public, max-age=30",
    });
  }

  // Optional auto-fetch on first visit (`?auto=1`) so brand-new profiles load smoothly.
  const url = new URL(request.url);
  if (url.searchParams.get("auto") === "1") {
    try {
      const result = await refreshProfileFromRiot(
        env,
        region,
        parsed.gameName,
        parsed.tagLine,
      );
      return jsonResponse({
        found: true,
        cached: false,
        newMatchesFetched: result.newMatchesFetched,
        profile: result.profile,
      });
    } catch (err) {
      if (err instanceof RiotApiError) {
        return jsonResponse(
          { error: err.message, retryAfter: err.retryAfter },
          err.status,
        );
      }
      return jsonResponse({ error: "Failed to fetch summoner from Riot API." }, 502);
    }
  }

  return jsonResponse({ found: false, region: region.slug, ...parsed }, 404);
}
