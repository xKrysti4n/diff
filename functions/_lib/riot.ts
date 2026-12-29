import type { RegionInfo } from "./regions";

export class RiotApiError extends Error {
  readonly status: number;
  readonly retryAfter?: number;

  constructor(status: number, message: string, retryAfter?: number) {
    super(message);
    this.status = status;
    this.retryAfter = retryAfter;
  }
}

export interface RiotAccount {
  puuid: string;
  gameName: string;
  tagLine: string;
}

export interface RiotSummoner {
  puuid: string;
  profileIconId: number;
  revisionDate: number;
  summonerLevel: number;
}

export interface RiotLeagueEntry {
  queueType: string;
  tier: string;
  rank: string;
  leaguePoints: number;
  wins: number;
  losses: number;
  hotStreak?: boolean;
}

export interface RiotChampionMastery {
  championId: number;
  championLevel: number;
  championPoints: number;
  lastPlayTime: number;
}

export interface RiotMatchParticipant {
  puuid: string;
  riotIdGameName?: string;
  riotIdTagline?: string;
  summonerName?: string;
  teamId: number;
  championId: number;
  championName: string;
  teamPosition?: string;
  individualPosition?: string;
  win: boolean;
  kills: number;
  deaths: number;
  assists: number;
  totalMinionsKilled: number;
  neutralMinionsKilled: number;
  goldEarned: number;
  totalDamageDealtToChampions: number;
  totalDamageTaken: number;
  visionScore: number;
  item0: number;
  item1: number;
  item2: number;
  item3: number;
  item4: number;
  item5: number;
  item6: number;
  summoner1Id: number;
  summoner2Id: number;
  perks?: {
    styles?: Array<{
      description?: string;
      style?: number;
      selections?: Array<{ perk?: number }>;
    }>;
  };
  enemyMissingPings?: number;
  doubleKills?: number;
  tripleKills?: number;
  quadraKills?: number;
  pentaKills?: number;
  firstBloodKill?: boolean;
  gameEndedInSurrender?: boolean;
  gameEndedInEarlySurrender?: boolean;
  challenges?: {
    soloKills?: number;
    skillshotsDodged?: number;
    skillshotsHit?: number;
    turretPlatesTaken?: number;
    stealthWardsPlaced?: number;
    epicMonsterSteals?: number;
    saveAllyFromDeath?: number;
    kda?: number;
    damagePerMinute?: number;
    goldPerMinute?: number;
    visionScorePerMinute?: number;
    killParticipation?: number;
  };
}

export interface RiotMatchPayload {
  metadata: {
    matchId: string;
    participants: string[];
  };
  info: {
    gameCreation: number;
    gameDuration: number;
    gameVersion: string;
    queueId: number;
    participants: RiotMatchParticipant[];
  };
}

async function riotFetch<T>(url: string, apiKey: string): Promise<T> {
  const response = await fetch(url, {
    headers: {
      "X-Riot-Token": apiKey,
      Accept: "application/json",
    },
  });

  if (!response.ok) {
    const retryHeader = response.headers.get("Retry-After");
    const retryAfter = retryHeader ? Number.parseInt(retryHeader, 10) : undefined;
    if (response.status === 404) {
      throw new RiotApiError(404, "Riot resource not found");
    }
    if (response.status === 429) {
      throw new RiotApiError(
        429,
        "Riot API rate limit reached, please retry shortly",
        Number.isFinite(retryAfter) ? retryAfter : 5,
      );
    }
    if (response.status === 401 || response.status === 403) {
      throw new RiotApiError(503, "Riot API key is missing, expired, or unauthorized");
    }
    throw new RiotApiError(response.status, `Riot API returned HTTP ${response.status}`);
  }

  return (await response.json()) as T;
}

export async function fetchAccountByRiotId(
  region: RegionInfo,
  gameName: string,
  tagLine: string,
  apiKey: string,
): Promise<RiotAccount> {
  const url = `https://${region.accountRegional}.api.riotgames.com/riot/account/v1/accounts/by-riot-id/${encodeURIComponent(gameName)}/${encodeURIComponent(tagLine)}`;
  return riotFetch<RiotAccount>(url, apiKey);
}

export async function fetchSummonerByPuuid(
  region: RegionInfo,
  puuid: string,
  apiKey: string,
): Promise<RiotSummoner> {
  const url = `https://${region.platform}.api.riotgames.com/lol/summoner/v4/summoners/by-puuid/${encodeURIComponent(puuid)}`;
  return riotFetch<RiotSummoner>(url, apiKey);
}

export async function fetchLeagueEntriesByPuuid(
  region: RegionInfo,
  puuid: string,
  apiKey: string,
): Promise<RiotLeagueEntry[]> {
  const url = `https://${region.platform}.api.riotgames.com/lol/league/v4/entries/by-puuid/${encodeURIComponent(puuid)}`;
  return riotFetch<RiotLeagueEntry[]>(url, apiKey);
}

export async function fetchTopMasteriesByPuuid(
  region: RegionInfo,
  puuid: string,
  count: number,
  apiKey: string,
): Promise<RiotChampionMastery[]> {
  const url = `https://${region.platform}.api.riotgames.com/lol/champion-mastery/v4/champion-masteries/by-puuid/${encodeURIComponent(puuid)}/top?count=${count}`;
  return riotFetch<RiotChampionMastery[]>(url, apiKey);
}

export async function fetchMatchIdsByPuuid(
  region: RegionInfo,
  puuid: string,
  count: number,
  apiKey: string,
): Promise<string[]> {
  const url = `https://${region.matchRegional}.api.riotgames.com/lol/match/v5/matches/by-puuid/${encodeURIComponent(puuid)}/ids?start=0&count=${count}`;
  return riotFetch<string[]>(url, apiKey);
}

export async function fetchMatchById(
  region: RegionInfo,
  matchId: string,
  apiKey: string,
): Promise<RiotMatchPayload> {
  const url = `https://${region.matchRegional}.api.riotgames.com/lol/match/v5/matches/${encodeURIComponent(matchId)}`;
  return riotFetch<RiotMatchPayload>(url, apiKey);
}

export function extractPatch(gameVersion: string): string {
  const parts = gameVersion.split(".");
  if (parts.length >= 2) return `${parts[0]}.${parts[1]}`;
  return gameVersion || "unknown";
}
