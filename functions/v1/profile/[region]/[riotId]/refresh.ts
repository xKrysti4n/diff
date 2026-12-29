import type { PagesContext } from "../../../../_lib/env";
import { checkIpRateLimit, jsonResponse, optionsResponse } from "../../../../_lib/http";
import { parseRiotIdParam, resolveRegion } from "../../../../_lib/regions";
import { RiotApiError } from "../../../../_lib/riot";
import { refreshProfileFromRiot } from "../../../../_lib/store";

export function onRequestOptions(): Response {
  return optionsResponse("POST, OPTIONS");
}

export async function onRequestPost(
  context: PagesContext<{ region: string; riotId: string }>,
): Promise<Response> {
  const { request, env, params } = context;

  if (await checkIpRateLimit(request, "profile-refresh", 12, 300)) {
    return jsonResponse(
      { error: "Too many refresh requests from your IP. Please wait a few minutes." },
      429,
    );
  }

  const region = resolveRegion(params.region);
  if (!region) {
    return jsonResponse({ error: "Unsupported region." }, 400);
  }

  const parsed = parseRiotIdParam(params.riotId);
  if (!parsed) {
    return jsonResponse(
      { error: "Invalid Riot ID. Expected format: GameName-TagLine." },
      400,
    );
  }

  try {
    const result = await refreshProfileFromRiot(
      env,
      region,
      parsed.gameName,
      parsed.tagLine,
    );

    if (result.status === "cooldown") {
      return jsonResponse(
        {
          status: "cooldown",
          retryAfterSec: result.retryAfterSec,
          profile: result.profile,
        },
        429,
        { "retry-after": String(result.retryAfterSec) },
      );
    }

    return jsonResponse({
      status: "refreshed",
      newMatchesFetched: result.newMatchesFetched,
      retryAfterSec: result.retryAfterSec,
      profile: result.profile,
    });
  } catch (err) {
    if (err instanceof RiotApiError) {
      const headers: Record<string, string> = {};
      if (err.retryAfter) headers["retry-after"] = String(err.retryAfter);
      return jsonResponse({ error: err.message, retryAfter: err.retryAfter }, err.status, headers);
    }
    return jsonResponse({ error: "Unexpected error while refreshing profile." }, 502);
  }
}
