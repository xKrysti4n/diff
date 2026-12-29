import type { ApiEnv, D1Database, R2Bucket } from "./env";
import { gunzipToString, gzipString } from "./http";
import type { RegionInfo } from "./regions";
import {
  extractPatch,
  fetchAccountByRiotId,
  fetchLeagueEntriesByPuuid,
  fetchMatchById,
  fetchMatchIdsByPuuid,
  fetchSummonerByPuuid,
  fetchTopMasteriesByPuuid,
  RiotApiError,
  type RiotLeagueEntry,
  type RiotMatchPayload,
} from "./riot";

export interface SummonerRow {
  puuid: string;
  region: string;
  platform: string;
  game_name: string;
  tag_line: string;
  riot_id_lower: string;
  profile_icon_id: number;
  summoner_level: number;
  last_refreshed_at: number;
}

export interface RankEntryView {
  queueType: string;
  tier: string;
  rank: string;
  lp: number;
  wins: number;
  losses: number;
  winRate: number;
  hotStreak: boolean;
  recordedAt: number;
}

export interface ChampionStatView {
  championId: number;
  championName: string;
  games: number;
  wins: number;
  winRate: number;
  avgKills: number;
  avgDeaths: number;
  avgAssists: number;
  avgCs: number;
}

export interface MatchSummaryView {
  matchId: string;
  queueId: number;
  patch: string;
  gameCreation: number;
  gameDuration: number;
  championId: number;
  championName: string;
  role: string;
  win: boolean;
  kills: number;
  deaths: number;
  assists: number;
  cs: number;
  goldEarned: number;
  damageDealt: number;
  visionScore: number;
  items: number[];
  summoner1Id: number;
  summoner2Id: number;
  primaryRune: number;
  subStyle: number;
  pingsMissing: number;
  soloKills: number;
  pentaKills: number;
  quadraKills: number;
}

export interface ProfileView {
  summoner: {
    puuid: string;
    region: string;
    platform: string;
    gameName: string;
    tagLine: string;
    profileIconId: number;
    summonerLevel: number;
    lastRefreshedAt: number;
  };
  ranks: RankEntryView[];
  lpHistory: Array<{
    queueType: string;
    tier: string;
    rank: string;
    lp: number;
    recordedAt: number;
  }>;
  masteries: Array<{
    championId: number;
    championLevel: number;
    championPoints: number;
    lastPlayTime: number;
  }>;
  championStats: ChampionStatView[];
  recentMatches: MatchSummaryView[];
  totalStoredMatches: number;
  cooldownRemainingSec: number;
}

export interface WrappedSummary {
  year: number;
  generatedAt: number;
  summoner: {
    region: string;
    gameName: string;
    tagLine: string;
    profileIconId: number;
  };
  totalGames: number;
  wins: number;
  losses: number;
  winRate: number;
  totalHoursPlayed: number;
  totals: {
    kills: number;
    deaths: number;
    assists: number;
    avgKda: number;
    soloKills: number;
    missingPings: number;
    pentas: number;
    quadras: number;
    firstBloods: number;
    surrenders: number;
    skillshotsDodged: number;
    turretPlatesTaken: number;
    epicMonsterSteals: number;
    alliesSaved: number;
  };
  peakRank: {
    queueType: string;
    tier: string;
    rank: string;
    lp: number;
  } | null;
  topChampions: ChampionStatView[];
  favoriteDuos: Array<{
    gameName: string;
    tagLine: string;
    games: number;
    wins: number;
    winRate: number;
  }>;
  bestGame: {
    matchId: string;
    championName: string;
    kills: number;
    deaths: number;
    assists: number;
    damageDealt: number;
    gameCreation: number;
  } | null;
  hourHistogramUtc: number[];
}

const TIER_ORDER: Record<string, number> = {
  IRON: 1,
  BRONZE: 2,
  SILVER: 3,
  GOLD: 4,
  PLATINUM: 5,
  EMERALD: 6,
  DIAMOND: 7,
  MASTER: 8,
  GRANDMASTER: 9,
  CHALLENGER: 10,
};

const DIV_ORDER: Record<string, number> = {
  IV: 1,
  III: 2,
  II: 3,
  I: 4,
};

function rankScore(tier: string, rank: string, lp: number): number {
  const t = TIER_ORDER[tier.toUpperCase()] ?? 0;
  const d = DIV_ORDER[rank.toUpperCase()] ?? 0;
  return t * 10000 + d * 1000 + lp;
}

export function getCooldownSec(env: ApiEnv): number {
  const parsed = Number.parseInt(env.PROFILE_REFRESH_COOLDOWN_SEC ?? "", 10);
  return Number.isFinite(parsed) && parsed >= 10 ? parsed : 120;
}

export function getMaxNewMatches(env: ApiEnv): number {
  const parsed = Number.parseInt(env.PROFILE_MAX_NEW_MATCHES ?? "", 10);
  return Number.isFinite(parsed) && parsed >= 1 && parsed <= 20 ? parsed : 10;
}

export async function findSummoner(
  db: D1Database,
  regionSlug: string,
  riotIdLower: string,
): Promise<SummonerRow | null> {
  return db
    .prepare(
      `SELECT puuid, region, platform, game_name, tag_line, riot_id_lower,
              profile_icon_id, summoner_level, last_refreshed_at
       FROM summoners
       WHERE region = ? AND riot_id_lower = ?
       LIMIT 1`,
    )
    .bind(regionSlug, riotIdLower)
    .first<SummonerRow>();
}

export async function buildProfileView(
  db: D1Database,
  summoner: SummonerRow,
  cooldownSec: number,
): Promise<ProfileView> {
  const nowSec = Math.floor(Date.now() / 1000);
  const cooldownRemainingSec = Math.max(
    0,
    summoner.last_refreshed_at + cooldownSec - nowSec,
  );

  const [ranksRes, lpRes, masteriesRes, champStatsRes, recentRes, countRow] =
    await Promise.all([
      db
        .prepare(
          `SELECT r.queue_type, r.tier, r.rank, r.lp, r.wins, r.losses, r.hot_streak, r.recorded_at
           FROM rank_snapshots r
           INNER JOIN (
             SELECT queue_type, MAX(recorded_at) AS max_ts
             FROM rank_snapshots
             WHERE puuid = ?
             GROUP BY queue_type
           ) latest
             ON r.queue_type = latest.queue_type AND r.recorded_at = latest.max_ts
           WHERE r.puuid = ?`,
        )
        .bind(summoner.puuid, summoner.puuid)
        .all<{
          queue_type: string;
          tier: string;
          rank: string;
          lp: number;
          wins: number;
          losses: number;
          hot_streak: number;
          recorded_at: number;
        }>(),
      db
        .prepare(
          `SELECT queue_type, tier, rank, lp, recorded_at
           FROM rank_snapshots
           WHERE puuid = ?
           ORDER BY recorded_at DESC
           LIMIT 30`,
        )
        .bind(summoner.puuid)
        .all<{
          queue_type: string;
          tier: string;
          rank: string;
          lp: number;
          recorded_at: number;
        }>(),
      db
        .prepare(
          `SELECT champion_id, champion_level, champion_points, last_play_time
           FROM champion_masteries
           WHERE puuid = ?
           ORDER BY champion_points DESC
           LIMIT 8`,
        )
        .bind(summoner.puuid)
        .all<{
          champion_id: number;
          champion_level: number;
          champion_points: number;
          last_play_time: number;
        }>(),
      db
        .prepare(
          `SELECT champion_id,
                  MAX(champion_name) AS champion_name,
                  COUNT(*) AS games,
                  SUM(win) AS wins,
                  AVG(kills) AS avg_kills,
                  AVG(deaths) AS avg_deaths,
                  AVG(assists) AS avg_assists,
                  AVG(cs) AS avg_cs
           FROM match_participants
           WHERE puuid = ?
           GROUP BY champion_id
           ORDER BY games DESC, wins DESC
           LIMIT 12`,
        )
        .bind(summoner.puuid)
        .all<{
          champion_id: number;
          champion_name: string;
          games: number;
          wins: number;
          avg_kills: number;
          avg_deaths: number;
          avg_assists: number;
          avg_cs: number;
        }>(),
      db
        .prepare(
          `SELECT p.match_id, p.queue_id, COALESCE(m.patch, '') AS patch,
                  p.game_creation, p.game_duration, p.champion_id, p.champion_name,
                  p.role, p.win, p.kills, p.deaths, p.assists, p.cs,
                  p.gold_earned, p.damage_dealt, p.vision_score, p.items_json,
                  p.summoner1_id, p.summoner2_id, p.primary_rune, p.sub_style,
                  p.pings_missing, p.solo_kills, p.penta_kills, p.quadra_kills
           FROM match_participants p
           LEFT JOIN matches m ON m.match_id = p.match_id
           WHERE p.puuid = ?
           ORDER BY p.game_creation DESC
           LIMIT 20`,
        )
        .bind(summoner.puuid)
        .all<{
          match_id: string;
          queue_id: number;
          patch: string;
          game_creation: number;
          game_duration: number;
          champion_id: number;
          champion_name: string;
          role: string;
          win: number;
          kills: number;
          deaths: number;
          assists: number;
          cs: number;
          gold_earned: number;
          damage_dealt: number;
          vision_score: number;
          items_json: string;
          summoner1_id: number;
          summoner2_id: number;
          primary_rune: number;
          sub_style: number;
          pings_missing: number;
          solo_kills: number;
          penta_kills: number;
          quadra_kills: number;
        }>(),
      db
        .prepare(`SELECT COUNT(*) AS cnt FROM match_participants WHERE puuid = ?`)
        .bind(summoner.puuid)
        .first<{ cnt: number }>(),
    ]);

  const ranks: RankEntryView[] = ranksRes.results.map((r) => {
    const total = r.wins + r.losses;
    return {
      queueType: r.queue_type,
      tier: r.tier,
      rank: r.rank,
      lp: r.lp,
      wins: r.wins,
      losses: r.losses,
      winRate: total > 0 ? Math.round((r.wins / total) * 1000) / 10 : 0,
      hotStreak: r.hot_streak === 1,
      recordedAt: r.recorded_at,
    };
  });

  const championStats: ChampionStatView[] = champStatsRes.results.map((c) => ({
    championId: c.champion_id,
    championName: c.champion_name,
    games: c.games,
    wins: c.wins,
    winRate: c.games > 0 ? Math.round((c.wins / c.games) * 1000) / 10 : 0,
    avgKills: Math.round(c.avg_kills * 10) / 10,
    avgDeaths: Math.round(c.avg_deaths * 10) / 10,
    avgAssists: Math.round(c.avg_assists * 10) / 10,
    avgCs: Math.round(c.avg_cs * 10) / 10,
  }));

  const recentMatches: MatchSummaryView[] = recentRes.results.map((m) => {
    let items: number[] = [];
    try {
      const parsed = JSON.parse(m.items_json);
      if (Array.isArray(parsed)) items = parsed.map(Number);
    } catch {
      items = [];
    }
    return {
      matchId: m.match_id,
      queueId: m.queue_id,
      patch: m.patch,
      gameCreation: m.game_creation,
      gameDuration: m.game_duration,
      championId: m.champion_id,
      championName: m.champion_name,
      role: m.role,
      win: m.win === 1,
      kills: m.kills,
      deaths: m.deaths,
      assists: m.assists,
      cs: m.cs,
      goldEarned: m.gold_earned,
      damageDealt: m.damage_dealt,
      visionScore: m.vision_score,
      items,
      summoner1Id: m.summoner1_id,
      summoner2Id: m.summoner2_id,
      primaryRune: m.primary_rune,
      subStyle: m.sub_style,
      pingsMissing: m.pings_missing,
      soloKills: m.solo_kills,
      pentaKills: m.penta_kills,
      quadraKills: m.quadra_kills,
    };
  });

  return {
    summoner: {
      puuid: summoner.puuid,
      region: summoner.region,
      platform: summoner.platform,
      gameName: summoner.game_name,
      tagLine: summoner.tag_line,
      profileIconId: summoner.profile_icon_id,
      summonerLevel: summoner.summoner_level,
      lastRefreshedAt: summoner.last_refreshed_at,
    },
    ranks,
    lpHistory: lpRes.results
      .map((r) => ({
        queueType: r.queue_type,
        tier: r.tier,
        rank: r.rank,
        lp: r.lp,
        recordedAt: r.recorded_at,
      }))
      .reverse(),
    masteries: masteriesRes.results.map((m) => ({
      championId: m.champion_id,
      championLevel: m.champion_level,
      championPoints: m.champion_points,
      lastPlayTime: m.last_play_time,
    })),
    championStats,
    recentMatches,
    totalStoredMatches: countRow?.cnt ?? recentMatches.length,
    cooldownRemainingSec,
  };
}

async function storeRankSnapshotsIfChanged(
  db: D1Database,
  puuid: string,
  regionSlug: string,
  entries: RiotLeagueEntry[],
  nowSec: number,
): Promise<void> {
  if (entries.length === 0) return;

  const latestRows = await db
    .prepare(
      `SELECT r.queue_type, r.tier, r.rank, r.lp, r.wins, r.losses, r.recorded_at
       FROM rank_snapshots r
       INNER JOIN (
         SELECT queue_type, MAX(recorded_at) AS max_ts
         FROM rank_snapshots
         WHERE puuid = ?
         GROUP BY queue_type
       ) l ON r.queue_type = l.queue_type AND r.recorded_at = l.max_ts
       WHERE r.puuid = ?`,
    )
    .bind(puuid, puuid)
    .all<{
      queue_type: string;
      tier: string;
      rank: string;
      lp: number;
      wins: number;
      losses: number;
      recorded_at: number;
    }>();

  const latestByQueue = new Map(latestRows.results.map((r) => [r.queue_type, r]));
  const stmts = [];

  for (const entry of entries) {
    const prev = latestByQueue.get(entry.queueType);
    const changed =
      !prev ||
      prev.tier !== entry.tier ||
      prev.rank !== entry.rank ||
      prev.lp !== entry.leaguePoints ||
      prev.wins !== entry.wins ||
      prev.losses !== entry.losses ||
      nowSec - prev.recorded_at > 21600;

    if (changed) {
      stmts.push(
        db
          .prepare(
            `INSERT INTO rank_snapshots
             (puuid, region, queue_type, tier, rank, lp, wins, losses, hot_streak, recorded_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
          )
          .bind(
            puuid,
            regionSlug,
            entry.queueType,
            entry.tier,
            entry.rank,
            entry.leaguePoints,
            entry.wins,
            entry.losses,
            entry.hotStreak ? 1 : 0,
            nowSec,
          ),
      );
    }
  }

  if (stmts.length > 0) {
    await db.batch(stmts);
  }
}

async function persistMatch(
  db: D1Database,
  storage: R2Bucket | undefined,
  regionSlug: string,
  match: RiotMatchPayload,
  nowSec: number,
): Promise<void> {
  const matchId = match.metadata.matchId;
  const year = new Date(match.info.gameCreation || Date.now()).getUTCFullYear();
  let r2Key: string | null = null;

  if (storage) {
    const key = `matches/${year}/${matchId}.json.gz`;
    const serialized = JSON.stringify(match);
    const { bytes, compressed } = await gzipString(serialized);
    await storage.put(key, bytes, {
      httpMetadata: {
        contentType: "application/json; charset=utf-8",
        contentEncoding: compressed ? "gzip" : undefined,
        cacheControl: "public, max-age=31536000, immutable",
      },
      customMetadata: {
        compressed: compressed ? "1" : "0",
      },
    });
    r2Key = key;
  }

  const patch = extractPatch(match.info.gameVersion);
  const stmts = [
    db
      .prepare(
        `INSERT OR IGNORE INTO matches
         (match_id, region, queue_id, patch, game_creation, game_duration, r2_key, has_timeline, ingested_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, 0, ?)`,
      )
      .bind(
        matchId,
        regionSlug,
        match.info.queueId,
        patch,
        match.info.gameCreation,
        match.info.gameDuration,
        r2Key,
        nowSec,
      ),
  ];

  for (const p of match.info.participants) {
    const primaryStyle = p.perks?.styles?.[0];
    const subStyle = p.perks?.styles?.[1];
    const primaryRune = primaryStyle?.selections?.[0]?.perk ?? 0;
    const subStyleId = subStyle?.style ?? 0;
    const items = [p.item0, p.item1, p.item2, p.item3, p.item4, p.item5, p.item6];
    const role = (p.teamPosition || p.individualPosition || "").toUpperCase();
    const cs = (p.totalMinionsKilled ?? 0) + (p.neutralMinionsKilled ?? 0);

    const wrappedExtras = {
      skillshotsDodged: p.challenges?.skillshotsDodged ?? 0,
      skillshotsHit: p.challenges?.skillshotsHit ?? 0,
      turretPlatesTaken: p.challenges?.turretPlatesTaken ?? 0,
      epicMonsterSteals: p.challenges?.epicMonsterSteals ?? 0,
      saveAllyFromDeath: p.challenges?.saveAllyFromDeath ?? 0,
      stealthWardsPlaced: p.challenges?.stealthWardsPlaced ?? 0,
    };

    stmts.push(
      db
        .prepare(
          `INSERT OR IGNORE INTO match_participants (
             match_id, puuid, riot_id_name, riot_id_tag, team_id,
             champion_id, champion_name, role, win,
             kills, deaths, assists, cs, gold_earned, damage_dealt, damage_taken, vision_score,
             items_json, summoner1_id, summoner2_id, primary_rune, sub_style,
             pings_missing, solo_kills, double_kills, triple_kills, quadra_kills, penta_kills,
             first_blood, surrender, game_creation, game_duration, queue_id, wrapped_extras_json
           ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
        )
        .bind(
          matchId,
          p.puuid,
          p.riotIdGameName || p.summonerName || "",
          p.riotIdTagline || "",
          p.teamId,
          p.championId,
          p.championName || "",
          role,
          p.win ? 1 : 0,
          p.kills,
          p.deaths,
          p.assists,
          cs,
          p.goldEarned,
          p.totalDamageDealtToChampions,
          p.totalDamageTaken,
          p.visionScore,
          JSON.stringify(items),
          p.summoner1Id,
          p.summoner2Id,
          primaryRune,
          subStyleId,
          p.enemyMissingPings ?? 0,
          p.challenges?.soloKills ?? 0,
          p.doubleKills ?? 0,
          p.tripleKills ?? 0,
          p.quadraKills ?? 0,
          p.pentaKills ?? 0,
          p.firstBloodKill ? 1 : 0,
          p.gameEndedInSurrender || p.gameEndedInEarlySurrender ? 1 : 0,
          match.info.gameCreation,
          match.info.gameDuration,
          match.info.queueId,
          JSON.stringify(wrappedExtras),
        ),
    );
  }

  await db.batch(stmts);
}

export async function refreshProfileFromRiot(
  env: ApiEnv,
  region: RegionInfo,
  gameName: string,
  tagLine: string,
): Promise<{
  status: "refreshed" | "cooldown";
  newMatchesFetched: number;
  retryAfterSec: number;
  profile: ProfileView;
}> {
  if (!env.DB) {
    throw new RiotApiError(503, "Database binding DB is not configured");
  }
  const apiKey = env.RIOT_API_KEY?.trim();
  if (!apiKey) {
    throw new RiotApiError(503, "RIOT_API_KEY secret is not configured");
  }

  const db = env.DB;
  const cooldownSec = getCooldownSec(env);
  const maxNewMatches = getMaxNewMatches(env);
  const nowSec = Math.floor(Date.now() / 1000);
  const riotIdLower = `${gameName.toLowerCase()}#${tagLine.toLowerCase()}`;

  const existing = await findSummoner(db, region.slug, riotIdLower);
  if (existing && existing.last_refreshed_at + cooldownSec > nowSec) {
    const profile = await buildProfileView(db, existing, cooldownSec);
    return {
      status: "cooldown",
      newMatchesFetched: 0,
      retryAfterSec: profile.cooldownRemainingSec,
      profile,
    };
  }

  const account = await fetchAccountByRiotId(region, gameName, tagLine, apiKey);
  const [summoner, leagueEntries, masteries, matchIds] = await Promise.all([
    fetchSummonerByPuuid(region, account.puuid, apiKey),
    fetchLeagueEntriesByPuuid(region, account.puuid, apiKey).catch(() => []),
    fetchTopMasteriesByPuuid(region, account.puuid, 8, apiKey).catch(() => []),
    fetchMatchIdsByPuuid(region, account.puuid, 20, apiKey).catch(() => []),
  ]);

  const canonicalLower = `${account.gameName.toLowerCase()}#${account.tagLine.toLowerCase()}`;
  await db
    .prepare(
      `INSERT INTO summoners (
         puuid, region, platform, game_name, tag_line, riot_id_lower,
         profile_icon_id, summoner_level, last_refreshed_at, created_at, updated_at
       ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
       ON CONFLICT(puuid) DO UPDATE SET
         region = excluded.region,
         platform = excluded.platform,
         game_name = excluded.game_name,
         tag_line = excluded.tag_line,
         riot_id_lower = excluded.riot_id_lower,
         profile_icon_id = excluded.profile_icon_id,
         summoner_level = excluded.summoner_level,
         last_refreshed_at = excluded.last_refreshed_at,
         updated_at = excluded.updated_at`,
    )
    .bind(
      account.puuid,
      region.slug,
      region.platform,
      account.gameName,
      account.tagLine,
      canonicalLower,
      summoner.profileIconId,
      summoner.summonerLevel,
      nowSec,
      nowSec,
      nowSec,
    )
    .run();

  await storeRankSnapshotsIfChanged(db, account.puuid, region.slug, leagueEntries, nowSec);

  if (masteries.length > 0) {
    await db.batch(
      masteries.map((m) =>
        db
          .prepare(
            `INSERT INTO champion_masteries
             (puuid, champion_id, champion_level, champion_points, last_play_time, updated_at)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT(puuid, champion_id) DO UPDATE SET
               champion_level = excluded.champion_level,
               champion_points = excluded.champion_points,
               last_play_time = excluded.last_play_time,
               updated_at = excluded.updated_at`,
          )
          .bind(
            account.puuid,
            m.championId,
            m.championLevel,
            m.championPoints,
            m.lastPlayTime,
            nowSec,
          ),
      ),
    );
  }

  // Filter out match IDs already stored in D1 so we never double-fetch from Riot API.
  let missingIds: string[] = [];
  if (matchIds.length > 0) {
    const placeholders = matchIds.map(() => "?").join(",");
    const existingRows = await db
      .prepare(`SELECT match_id FROM matches WHERE match_id IN (${placeholders})`)
      .bind(...matchIds)
      .all<{ match_id: string }>();
    const existingSet = new Set(existingRows.results.map((r) => r.match_id));
    missingIds = matchIds.filter((id) => !existingSet.has(id)).slice(0, maxNewMatches);
  }

  let newMatchesFetched = 0;
  // Fetch in small chunks of 3 to avoid bursting Personal Key rate limits (20 req/s).
  for (let i = 0; i < missingIds.length; i += 3) {
    const chunk = missingIds.slice(i, i + 3);
    const settled = await Promise.allSettled(
      chunk.map((id) => fetchMatchById(region, id, apiKey)),
    );
    let hitRateLimit = false;
    for (const outcome of settled) {
      if (outcome.status === "fulfilled") {
        await persistMatch(db, env.STORAGE, region.slug, outcome.value, nowSec);
        newMatchesFetched += 1;
      } else if (
        outcome.reason instanceof RiotApiError &&
        outcome.reason.status === 429
      ) {
        hitRateLimit = true;
      }
    }
    if (hitRateLimit) break;
  }

  const updatedSummoner: SummonerRow = {
    puuid: account.puuid,
    region: region.slug,
    platform: region.platform,
    game_name: account.gameName,
    tag_line: account.tagLine,
    riot_id_lower: canonicalLower,
    profile_icon_id: summoner.profileIconId,
    summoner_level: summoner.summonerLevel,
    last_refreshed_at: nowSec,
  };

  const profile = await buildProfileView(db, updatedSummoner, cooldownSec);
  return {
    status: "refreshed",
    newMatchesFetched,
    retryAfterSec: cooldownSec,
    profile,
  };
}

export async function getMatchDetail(
  env: ApiEnv,
  matchId: string,
): Promise<unknown | null> {
  if (!env.DB) return null;

  const meta = await env.DB.prepare(
    `SELECT match_id, region, queue_id, patch, game_creation, game_duration, r2_key
     FROM matches WHERE match_id = ? LIMIT 1`,
  )
    .bind(matchId)
    .first<{
      match_id: string;
      region: string;
      queue_id: number;
      patch: string;
      game_creation: number;
      game_duration: number;
      r2_key: string | null;
    }>();

  if (!meta) return null;

  if (meta.r2_key && env.STORAGE) {
    const obj = await env.STORAGE.get(meta.r2_key);
    if (obj) {
      const compressed =
        obj.customMetadata?.compressed === "1" ||
        obj.httpMetadata?.contentEncoding === "gzip";
      const text = await gunzipToString(await obj.arrayBuffer(), compressed);
      return JSON.parse(text);
    }
  }

  // Fallback: reconstruct scoreboard from D1 match_participants if R2 object is absent.
  const participants = await env.DB.prepare(
    `SELECT puuid, riot_id_name, riot_id_tag, team_id, champion_id, champion_name,
            role, win, kills, deaths, assists, cs, gold_earned, damage_dealt,
            damage_taken, vision_score, items_json, summoner1_id, summoner2_id,
            primary_rune, sub_style
     FROM match_participants
     WHERE match_id = ?
     ORDER BY team_id ASC`,
  )
    .bind(matchId)
    .all();

  return {
    source: "d1-fallback",
    metadata: { matchId: meta.match_id },
    info: {
      queueId: meta.queue_id,
      patch: meta.patch,
      gameCreation: meta.game_creation,
      gameDuration: meta.game_duration,
      participants: participants.results,
    },
  };
}

export async function getOrComputeWrapped(
  env: ApiEnv,
  summoner: SummonerRow,
  year: number,
  force = false,
): Promise<WrappedSummary> {
  if (!env.DB) {
    throw new RiotApiError(503, "Database binding DB is not configured");
  }
  const db = env.DB;
  const startMs = Date.UTC(year, 0, 1, 0, 0, 0);
  const endMs = Date.UTC(year + 1, 0, 1, 0, 0, 0);
  const startSec = Math.floor(startMs / 1000);
  const endSec = Math.floor(endMs / 1000);
  const period = String(year);

  const countRow = await db
    .prepare(
      `SELECT COUNT(*) AS cnt FROM match_participants
       WHERE puuid = ? AND game_creation >= ? AND game_creation < ?`,
    )
    .bind(summoner.puuid, startMs, endMs)
    .first<{ cnt: number }>();
  const currentCount = countRow?.cnt ?? 0;

  if (!force && env.STORAGE && currentCount > 0) {
    const cached = await db
      .prepare(
        `SELECT match_count, r2_key FROM wrapped_cache
         WHERE puuid = ? AND period = ? LIMIT 1`,
      )
      .bind(summoner.puuid, period)
      .first<{ match_count: number; r2_key: string }>();

    if (cached && cached.match_count === currentCount) {
      const obj = await env.STORAGE.get(cached.r2_key);
      if (obj) {
        return (await obj.json<WrappedSummary>());
      }
    }
  }

  const [rowsRes, duosRes, rankRes] = await Promise.all([
    db
      .prepare(
        `SELECT match_id, champion_id, champion_name, win, kills, deaths, assists,
                cs, damage_dealt, pings_missing, solo_kills, penta_kills, quadra_kills,
                first_blood, surrender, game_creation, game_duration, wrapped_extras_json
         FROM match_participants
         WHERE puuid = ? AND game_creation >= ? AND game_creation < ?
         ORDER BY game_creation DESC`,
      )
      .bind(summoner.puuid, startMs, endMs)
      .all<{
        match_id: string;
        champion_id: number;
        champion_name: string;
        win: number;
        kills: number;
        deaths: number;
        assists: number;
        cs: number;
        damage_dealt: number;
        pings_missing: number;
        solo_kills: number;
        penta_kills: number;
        quadra_kills: number;
        first_blood: number;
        surrender: number;
        game_creation: number;
        game_duration: number;
        wrapped_extras_json: string;
      }>(),
    db
      .prepare(
        `SELECT mate.riot_id_name AS game_name,
                mate.riot_id_tag AS tag_line,
                COUNT(*) AS games,
                SUM(me.win) AS wins
         FROM match_participants me
         INNER JOIN match_participants mate
           ON me.match_id = mate.match_id
          AND me.team_id = mate.team_id
          AND me.puuid != mate.puuid
         WHERE me.puuid = ?
           AND me.game_creation >= ?
           AND me.game_creation < ?
           AND mate.riot_id_name != ''
         GROUP BY mate.puuid
         HAVING games >= 2
         ORDER BY games DESC, wins DESC
         LIMIT 5`,
      )
      .bind(summoner.puuid, startMs, endMs)
      .all<{
        game_name: string;
        tag_line: string;
        games: number;
        wins: number;
      }>(),
    db
      .prepare(
        `SELECT queue_type, tier, rank, lp
         FROM rank_snapshots
         WHERE puuid = ? AND recorded_at >= ? AND recorded_at < ?`,
      )
      .bind(summoner.puuid, startSec, endSec)
      .all<{
        queue_type: string;
        tier: string;
        rank: string;
        lp: number;
      }>(),
  ]);

  const rows = rowsRes.results;
  let wins = 0;
  let totalSeconds = 0;
  let kills = 0;
  let deaths = 0;
  let assists = 0;
  let soloKills = 0;
  let missingPings = 0;
  let pentas = 0;
  let quadras = 0;
  let firstBloods = 0;
  let surrenders = 0;
  let skillshotsDodged = 0;
  let turretPlatesTaken = 0;
  let epicMonsterSteals = 0;
  let alliesSaved = 0;

  const hourHistogramUtc = new Array<number>(24).fill(0);
  const champMap = new Map<
    number,
    {
      championId: number;
      championName: string;
      games: number;
      wins: number;
      kills: number;
      deaths: number;
      assists: number;
      cs: number;
    }
  >();

  let bestGame: WrappedSummary["bestGame"] = null;
  let bestScore = -1;

  for (const r of rows) {
    if (r.win === 1) wins += 1;
    totalSeconds += r.game_duration;
    kills += r.kills;
    deaths += r.deaths;
    assists += r.assists;
    soloKills += r.solo_kills;
    missingPings += r.pings_missing;
    pentas += r.penta_kills;
    quadras += r.quadra_kills;
    firstBloods += r.first_blood;
    surrenders += r.surrender;

    const hour = new Date(r.game_creation).getUTCHours();
    if (hour >= 0 && hour < 24) hourHistogramUtc[hour] += 1;

    try {
      const extras = JSON.parse(r.wrapped_extras_json) as Record<string, number>;
      skillshotsDodged += Number(extras.skillshotsDodged || 0);
      turretPlatesTaken += Number(extras.turretPlatesTaken || 0);
      epicMonsterSteals += Number(extras.epicMonsterSteals || 0);
      alliesSaved += Number(extras.saveAllyFromDeath || 0);
    } catch {
      // Ignore malformed extras
    }

    const entry = champMap.get(r.champion_id) ?? {
      championId: r.champion_id,
      championName: r.champion_name,
      games: 0,
      wins: 0,
      kills: 0,
      deaths: 0,
      assists: 0,
      cs: 0,
    };
    entry.games += 1;
    entry.wins += r.win;
    entry.kills += r.kills;
    entry.deaths += r.deaths;
    entry.assists += r.assists;
    entry.cs += r.cs;
    champMap.set(r.champion_id, entry);

    const kdaScore = ((r.kills + r.assists * 0.7) / Math.max(1, r.deaths)) + (r.win ? 2 : 0);
    if (kdaScore > bestScore) {
      bestScore = kdaScore;
      bestGame = {
        matchId: r.match_id,
        championName: r.champion_name,
        kills: r.kills,
        deaths: r.deaths,
        assists: r.assists,
        damageDealt: r.damage_dealt,
        gameCreation: r.game_creation,
      };
    }
  }

  const topChampions: ChampionStatView[] = Array.from(champMap.values())
    .sort((a, b) => b.games - a.games || b.wins - a.wins)
    .slice(0, 5)
    .map((c) => ({
      championId: c.championId,
      championName: c.championName,
      games: c.games,
      wins: c.wins,
      winRate: Math.round((c.wins / c.games) * 1000) / 10,
      avgKills: Math.round((c.kills / c.games) * 10) / 10,
      avgDeaths: Math.round((c.deaths / c.games) * 10) / 10,
      avgAssists: Math.round((c.assists / c.games) * 10) / 10,
      avgCs: Math.round((c.cs / c.games) * 10) / 10,
    }));

  let peakRank: WrappedSummary["peakRank"] = null;
  let peakRankVal = -1;
  for (const r of rankRes.results) {
    const score = rankScore(r.tier, r.rank, r.lp);
    if (score > peakRankVal) {
      peakRankVal = score;
      peakRank = {
        queueType: r.queue_type,
        tier: r.tier,
        rank: r.rank,
        lp: r.lp,
      };
    }
  }

  const totalGames = rows.length;
  const summary: WrappedSummary = {
    year,
    generatedAt: Math.floor(Date.now() / 1000),
    summoner: {
      region: summoner.region,
      gameName: summoner.game_name,
      tagLine: summoner.tag_line,
      profileIconId: summoner.profile_icon_id,
    },
    totalGames,
    wins,
    losses: totalGames - wins,
    winRate: totalGames > 0 ? Math.round((wins / totalGames) * 1000) / 10 : 0,
    totalHoursPlayed: Math.round((totalSeconds / 3600) * 10) / 10,
    totals: {
      kills,
      deaths,
      assists,
      avgKda: Math.round(((kills + assists) / Math.max(1, deaths)) * 100) / 100,
      soloKills,
      missingPings,
      pentas,
      quadras,
      firstBloods,
      surrenders,
      skillshotsDodged,
      turretPlatesTaken,
      epicMonsterSteals,
      alliesSaved,
    },
    peakRank,
    topChampions,
    favoriteDuos: duosRes.results.map((d) => ({
      gameName: d.game_name,
      tagLine: d.tag_line,
      games: d.games,
      wins: d.wins,
      winRate: Math.round((d.wins / d.games) * 1000) / 10,
    })),
    bestGame,
    hourHistogramUtc,
  };

  if (env.STORAGE && totalGames > 0) {
    const r2Key = `wrapped/${year}/${summoner.puuid}.json`;
    await env.STORAGE.put(r2Key, JSON.stringify(summary), {
      httpMetadata: {
        contentType: "application/json; charset=utf-8",
        cacheControl: "public, max-age=3600",
      },
    });
    await db
      .prepare(
        `INSERT INTO wrapped_cache (puuid, period, match_count, r2_key, generated_at)
         VALUES (?, ?, ?, ?, ?)
         ON CONFLICT(puuid, period) DO UPDATE SET
           match_count = excluded.match_count,
           r2_key = excluded.r2_key,
           generated_at = excluded.generated_at`,
      )
      .bind(summoner.puuid, period, totalGames, r2Key, summary.generatedAt)
      .run();
  }

  return summary;
}
