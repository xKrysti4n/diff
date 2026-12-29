import type { PagesContext } from "../../_lib/env";
import { jsonResponse, optionsResponse } from "../../_lib/http";
import { getMatchDetail } from "../../_lib/store";

export function onRequestOptions(): Response {
  return optionsResponse("GET, OPTIONS");
}

export async function onRequestGet(
  context: PagesContext<{ matchId: string }>,
): Promise<Response> {
  const { env, params } = context;
  const matchId = params.matchId?.trim();
  if (!matchId || !/^[A-Z0-9]+_[0-9]+$/i.test(matchId)) {
    return jsonResponse({ error: "Invalid matchId format." }, 400);
  }

  const detail = await getMatchDetail(env, matchId.toUpperCase());
  if (!detail) {
    return jsonResponse({ error: "Match not found in cache." }, 404);
  }

  return jsonResponse(detail, 200, {
    "cache-control": "public, max-age=86400",
  });
}
