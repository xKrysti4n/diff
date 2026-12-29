import type { PagesContext } from "../_lib/env";
import { jsonResponse } from "../_lib/http";

export async function onRequestGet(context: PagesContext): Promise<Response> {
  const { env } = context;

  let storedSummoners = 0;
  let storedMatches = 0;
  let metaPatch: string | null = null;
  let dbOk = false;

  if (env.DB) {
    try {
      const [sRow, mRow, metaRow] = await Promise.all([
        env.DB.prepare("SELECT COUNT(*) AS cnt FROM summoners").first<{ cnt: number }>(),
        env.DB.prepare("SELECT COUNT(*) AS cnt FROM matches").first<{ cnt: number }>(),
        env.DB.prepare("SELECT patch FROM meta_index WHERE key = 'latest' LIMIT 1").first<{
          patch: string;
        }>(),
      ]);
      storedSummoners = sRow?.cnt ?? 0;
      storedMatches = mRow?.cnt ?? 0;
      metaPatch = metaRow?.patch ?? null;
      dbOk = true;
    } catch {
      dbOk = false;
    }
  }

  return jsonResponse(
    {
      status: dbOk ? "ok" : "degraded",
      bindings: {
        db: Boolean(env.DB),
        storage: Boolean(env.STORAGE),
        riotKeyConfigured: Boolean(env.RIOT_API_KEY?.trim()),
      },
      storedSummoners,
      storedMatches,
      metaPatch,
    },
    dbOk ? 200 : 503,
  );
}
