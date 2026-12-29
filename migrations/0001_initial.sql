-- Cloudflare D1 initial schema for diff (Profile, Match History, Rank Snapshots, Wrapped, Meta index)
-- Apply locally:  npx wrangler d1 migrations apply diff-db --local
-- Apply remotely: npx wrangler d1 migrations apply diff-db --remote

PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS summoners (
  puuid TEXT PRIMARY KEY,
  region TEXT NOT NULL,            -- URL slug, e.g. 'eune', 'euw', 'na', 'kr'
  platform TEXT NOT NULL,          -- Riot platform, e.g. 'eun1', 'euw1', 'na1', 'kr'
  game_name TEXT NOT NULL,
  tag_line TEXT NOT NULL,
  riot_id_lower TEXT NOT NULL,     -- lowercase 'gamename#tagline' for fast lookups
  profile_icon_id INTEGER NOT NULL DEFAULT 0,
  summoner_level INTEGER NOT NULL DEFAULT 0,
  last_refreshed_at INTEGER NOT NULL DEFAULT 0,
  backfill_oldest_ts INTEGER,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_summoners_lookup
  ON summoners (region, riot_id_lower);

CREATE TABLE IF NOT EXISTS rank_snapshots (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  puuid TEXT NOT NULL,
  region TEXT NOT NULL,
  queue_type TEXT NOT NULL,        -- 'RANKED_SOLO_5x5', 'RANKED_FLEX_SR', etc.
  tier TEXT NOT NULL,
  rank TEXT NOT NULL,
  lp INTEGER NOT NULL,
  wins INTEGER NOT NULL,
  losses INTEGER NOT NULL,
  hot_streak INTEGER NOT NULL DEFAULT 0,
  recorded_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_rank_snapshots_puuid
  ON rank_snapshots (puuid, queue_type, recorded_at DESC);

CREATE TABLE IF NOT EXISTS champion_masteries (
  puuid TEXT NOT NULL,
  champion_id INTEGER NOT NULL,
  champion_level INTEGER NOT NULL,
  champion_points INTEGER NOT NULL,
  last_play_time INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (puuid, champion_id)
);

CREATE INDEX IF NOT EXISTS idx_masteries_points
  ON champion_masteries (puuid, champion_points DESC);

CREATE TABLE IF NOT EXISTS matches (
  match_id TEXT PRIMARY KEY,       -- e.g. 'EUN1_3712345678'
  region TEXT NOT NULL,
  queue_id INTEGER NOT NULL,
  patch TEXT NOT NULL,             -- e.g. '15.24'
  game_creation INTEGER NOT NULL,  -- unix ms from Riot Match-V5
  game_duration INTEGER NOT NULL,  -- seconds
  r2_key TEXT,                     -- e.g. 'matches/2026/EUN1_3712345678.json.gz'
  has_timeline INTEGER NOT NULL DEFAULT 0,
  ingested_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_matches_queue_patch
  ON matches (queue_id, patch, game_creation DESC);

CREATE TABLE IF NOT EXISTS match_participants (
  match_id TEXT NOT NULL,
  puuid TEXT NOT NULL,
  riot_id_name TEXT NOT NULL DEFAULT '',
  riot_id_tag TEXT NOT NULL DEFAULT '',
  team_id INTEGER NOT NULL DEFAULT 100,
  champion_id INTEGER NOT NULL,
  champion_name TEXT NOT NULL DEFAULT '',
  role TEXT NOT NULL DEFAULT '',
  win INTEGER NOT NULL DEFAULT 0,
  kills INTEGER NOT NULL DEFAULT 0,
  deaths INTEGER NOT NULL DEFAULT 0,
  assists INTEGER NOT NULL DEFAULT 0,
  cs INTEGER NOT NULL DEFAULT 0,
  gold_earned INTEGER NOT NULL DEFAULT 0,
  damage_dealt INTEGER NOT NULL DEFAULT 0,
  damage_taken INTEGER NOT NULL DEFAULT 0,
  vision_score INTEGER NOT NULL DEFAULT 0,
  items_json TEXT NOT NULL DEFAULT '[]',
  summoner1_id INTEGER NOT NULL DEFAULT 0,
  summoner2_id INTEGER NOT NULL DEFAULT 0,
  primary_rune INTEGER NOT NULL DEFAULT 0,
  sub_style INTEGER NOT NULL DEFAULT 0,
  pings_missing INTEGER NOT NULL DEFAULT 0,
  solo_kills INTEGER NOT NULL DEFAULT 0,
  double_kills INTEGER NOT NULL DEFAULT 0,
  triple_kills INTEGER NOT NULL DEFAULT 0,
  quadra_kills INTEGER NOT NULL DEFAULT 0,
  penta_kills INTEGER NOT NULL DEFAULT 0,
  first_blood INTEGER NOT NULL DEFAULT 0,
  surrender INTEGER NOT NULL DEFAULT 0,
  game_creation INTEGER NOT NULL,  -- denormalized for fast profile & Wrapped queries
  game_duration INTEGER NOT NULL DEFAULT 0,
  queue_id INTEGER NOT NULL,       -- denormalized for queue filtering
  wrapped_extras_json TEXT NOT NULL DEFAULT '{}',
  PRIMARY KEY (match_id, puuid)
);

CREATE INDEX IF NOT EXISTS idx_participants_puuid_recent
  ON match_participants (puuid, game_creation DESC);

CREATE INDEX IF NOT EXISTS idx_participants_puuid_champ
  ON match_participants (puuid, queue_id, champion_id);

CREATE TABLE IF NOT EXISTS wrapped_cache (
  puuid TEXT NOT NULL,
  period TEXT NOT NULL,            -- e.g. '2026'
  match_count INTEGER NOT NULL,
  r2_key TEXT NOT NULL,
  generated_at INTEGER NOT NULL,
  PRIMARY KEY (puuid, period)
);

CREATE TABLE IF NOT EXISTS meta_index (
  key TEXT PRIMARY KEY,            -- 'latest'
  patch TEXT NOT NULL,
  r2_key TEXT NOT NULL,
  sha256 TEXT NOT NULL,
  total_matches INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL
);
