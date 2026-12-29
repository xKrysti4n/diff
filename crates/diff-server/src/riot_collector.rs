use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Result, anyhow};
use reqwest::StatusCode;
use reqwest::header::{HeaderMap, HeaderValue};
use rusqlite::{Connection, params};
use serde::Serialize;
use tracing::{info, warn};

use crate::riot_models::{
    LeagueEntryDto, LeagueListDto, MatchDto, MatchTimelineDto, SeedBracket, platform_to_regional,
    short_patch,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SeedEndpoint {
    Apex {
        label: &'static str,
        url: String,
    },
    Division {
        tier: &'static str,
        division: &'static str,
        url: String,
    },
}

pub(crate) fn build_seed_endpoints(platform: &str, bracket: SeedBracket) -> Vec<SeedEndpoint> {
    let plat_lower = platform.to_ascii_lowercase();
    let mut endpoints = Vec::new();

    // Regular division tiers first so LIFO queue pops a balanced mix of Emerald/Diamond/Master+.
    let division_tiers: &[&'static str] = match bracket {
        SeedBracket::PlatinumPlus => &["PLATINUM", "EMERALD", "DIAMOND"],
        SeedBracket::EmeraldPlus => &["EMERALD", "DIAMOND"],
        SeedBracket::DiamondPlus => &["DIAMOND"],
        SeedBracket::MasterPlus | SeedBracket::HighElo => &[],
    };

    for &tier in division_tiers {
        for division in ["IV", "III", "II", "I"] {
            endpoints.push(SeedEndpoint::Division {
                tier,
                division,
                url: format!(
                    "https://{plat_lower}.api.riotgames.com/lol/league/v4/entries/RANKED_SOLO_5x5/{tier}/{division}?page=1"
                ),
            });
        }
    }

    let apex_tiers: &[&'static str] = match bracket {
        SeedBracket::HighElo => &["grandmasterleagues", "challengerleagues"],
        _ => &["masterleagues", "grandmasterleagues", "challengerleagues"],
    };

    for &apex in apex_tiers {
        endpoints.push(SeedEndpoint::Apex {
            label: apex,
            url: format!(
                "https://{plat_lower}.api.riotgames.com/lol/league/v4/{apex}/by-queue/RANKED_SOLO_5x5"
            ),
        });
    }

    endpoints
}

#[derive(Debug, Clone)]
pub struct SyncOptions {
    pub platform: String,
    pub queue_id: u32,
    pub max_matches: u32,
    pub bracket: SeedBracket,
    pub force_reseed: bool,
    pub fetch_timelines: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub platform: String,
    pub fetched_matches: u32,
    pub skipped_existing: u32,
    pub dropped_remakes: u32,
    pub queued_puuids: i64,
    pub total_in_db: i64,
}

pub struct RiotCollector {
    http: reqwest::Client,
    rate_delay: Duration,
}

impl RiotCollector {
    pub fn new(api_key: &str, rate_delay_ms: u64) -> Result<Self> {
        let mut headers = HeaderMap::new();
        headers.insert(
            "X-Riot-Token",
            HeaderValue::from_str(api_key.trim())
                .map_err(|e| anyhow!("invalid RIOT_API_KEY header: {e}"))?,
        );

        let http = reqwest::Client::builder()
            .default_headers(headers)
            .timeout(Duration::from_secs(12))
            .user_agent("diff-server/0.1")
            .build()?;

        Ok(Self {
            http,
            rate_delay: Duration::from_millis(rate_delay_ms.max(50)),
        })
    }

    async fn get_json<T: serde::de::DeserializeOwned>(&self, url: &str) -> Result<T> {
        for attempt in 0..4 {
            tokio::time::sleep(self.rate_delay).await;
            let resp = self.http.get(url).send().await?;
            if resp.status() == StatusCode::TOO_MANY_REQUESTS {
                let wait_secs = resp
                    .headers()
                    .get("Retry-After")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(5);
                warn!(wait_secs, attempt, "Riot API 429 rate limit — backing off");
                tokio::time::sleep(Duration::from_secs(wait_secs + 1)).await;
                continue;
            }
            if !resp.status().is_success() {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                return Err(anyhow!("Riot API error {status}: {body}"));
            }
            return Ok(resp.json::<T>().await?);
        }
        Err(anyhow!("Riot API failed after retries for {url}"))
    }

    pub async fn seed_by_riot_id(
        &self,
        db: &Mutex<Connection>,
        platform: &str,
        riot_id: &str,
    ) -> Result<String> {
        let Some((game_name, tag_line)) = riot_id.split_once('#') else {
            return Err(anyhow!(
                "RIOT_SEED_RIOT_ID must be formatted as GameName#TagLine"
            ));
        };
        let regional = platform_to_regional(platform);
        let url = format!(
            "https://{regional}.api.riotgames.com/riot/account/v1/accounts/by-riot-id/{}/{}",
            game_name.trim(),
            tag_line.trim()
        );
        let val: serde_json::Value = self.get_json(&url).await?;
        let puuid = val
            .get("puuid")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Account-V1 response missing puuid"))?
            .to_string();

        if let Ok(conn) = db.lock() {
            // Reset crawled=0 and use rowid priority by deleting and re-inserting at the front or updating
            let _ = conn.execute("DELETE FROM puuid_queue WHERE puuid = ?1", params![puuid]);
            let _ = conn.execute(
                "INSERT INTO puuid_queue (puuid, platform, crawled) VALUES (?1, ?2, 0)",
                params![puuid, platform.to_uppercase()],
            );
        }
        info!(riot_id, "Seeded custom Riot ID PUUID into puuid_queue");
        Ok(puuid)
    }

    /// Seed `puuid_queue` from League-V4 according to `bracket` (default: Emerald+).
    pub async fn seed_by_bracket(
        &self,
        db: &Mutex<Connection>,
        platform: &str,
        bracket: SeedBracket,
        per_endpoint_limit: usize,
    ) -> Result<u32> {
        let endpoints = build_seed_endpoints(platform, bracket);
        let plat_upper = platform.to_uppercase();
        let mut seeded = 0u32;

        for endpoint in endpoints {
            match endpoint {
                SeedEndpoint::Apex { label, url } => {
                    match self.get_json::<LeagueListDto>(&url).await {
                        Ok(mut list) => {
                            list.entries
                                .sort_by_key(|e| std::cmp::Reverse(e.league_points));
                            if let Ok(conn) = db.lock() {
                                for entry in list.entries.into_iter().take(per_endpoint_limit) {
                                    if !entry.puuid.is_empty() {
                                        let _ = conn.execute(
                                            "INSERT OR IGNORE INTO puuid_queue (puuid, platform, crawled) VALUES (?1, ?2, 0)",
                                            params![entry.puuid, &plat_upper],
                                        );
                                        seeded += 1;
                                    }
                                }
                            }
                        }
                        Err(err) => {
                            warn!(error = %err, tier = label, "Failed to fetch apex seed league")
                        }
                    }
                }
                SeedEndpoint::Division {
                    tier,
                    division,
                    url,
                } => match self.get_json::<Vec<LeagueEntryDto>>(&url).await {
                    Ok(mut entries) => {
                        entries.sort_by_key(|e| std::cmp::Reverse(e.league_points));
                        if let Ok(conn) = db.lock() {
                            for entry in entries.into_iter().take(per_endpoint_limit) {
                                if !entry.puuid.is_empty() {
                                    let _ = conn.execute(
                                        "INSERT OR IGNORE INTO puuid_queue (puuid, platform, crawled) VALUES (?1, ?2, 0)",
                                        params![entry.puuid, &plat_upper],
                                    );
                                    seeded += 1;
                                }
                            }
                        }
                    }
                    Err(err) => {
                        warn!(error = %err, tier, division, "Failed to fetch division seed entries")
                    }
                },
            }
        }

        if seeded == 0 {
            return Err(anyhow!(
                "No seed PUUIDs retrieved from League-V4 (check RIOT_API_KEY and platform={platform})"
            ));
        }

        info!(
            seeded,
            platform = %plat_upper,
            bracket = bracket.label(),
            "Seeded puuid_queue from League-V4"
        );
        Ok(seeded)
    }

    /// Snowball BFS crawler backed by SQLite `puuid_queue`.
    /// 1. Seeds `puuid_queue` from League-V4 (`opts.bracket`, default Emerald+) if empty or `opts.force_reseed`.
    /// 2. Pops unvisited PUUIDs, fetches match IDs for `opts.queue_id`.
    /// 3. Stores each new non-remake match in `match_samples` and enqueues all 10 participant PUUIDs.
    pub async fn sync_matches(
        &self,
        db: &Mutex<Connection>,
        opts: &SyncOptions,
    ) -> Result<SyncReport> {
        let platform = opts.platform.as_str();
        let queue_id = opts.queue_id;
        let max_matches = opts.max_matches;
        let bracket = opts.bracket;
        let force_reseed = opts.force_reseed;
        let fetch_timelines = opts.fetch_timelines;
        let regional = platform_to_regional(platform);

        let pending_puuids: i64 = db
            .lock()
            .ok()
            .and_then(|conn| {
                conn.query_row(
                    "SELECT COUNT(*) FROM puuid_queue WHERE crawled = 0 AND platform = ?1",
                    params![platform.to_uppercase()],
                    |r| r.get(0),
                )
                .ok()
            })
            .unwrap_or(0);

        if pending_puuids == 0 || force_reseed {
            self.seed_by_bracket(db, platform, bracket, 25).await?;
        }

        let mut fetched_matches = 0u32;
        let mut skipped_existing = 0u32;
        let mut dropped_remakes = 0u32;
        let mut checked_puuids = 0u32;
        let mut seen_this_run = HashSet::new();

        while fetched_matches < max_matches {
            let next_puuid: Option<String> = db.lock().ok().and_then(|conn| {
                conn.query_row(
                    "SELECT puuid FROM puuid_queue WHERE crawled = 0 AND platform = ?1 ORDER BY rowid DESC LIMIT 1",
                    params![platform.to_uppercase()],
                    |r| r.get(0),
                )
                .ok()
            });

            let Some(puuid) = next_puuid else {
                break;
            };

            checked_puuids += 1;
            let ids_url = if queue_id > 0 {
                format!(
                    "https://{regional}.api.riotgames.com/lol/match/v5/matches/by-puuid/{puuid}/ids?queue={queue_id}&start=0&count=20"
                )
            } else {
                format!(
                    "https://{regional}.api.riotgames.com/lol/match/v5/matches/by-puuid/{puuid}/ids?start=0&count=20"
                )
            };
            let match_ids = match self.get_json::<Vec<String>>(&ids_url).await {
                Ok(ids) => ids,
                Err(err) => {
                    warn!(error = %err, "Failed to fetch match IDs for PUUID");
                    Vec::new()
                }
            };

            if checked_puuids % 5 == 0 || !match_ids.is_empty() {
                info!(
                    checked_puuids,
                    found_ids = match_ids.len(),
                    fetched_matches,
                    queue_id,
                    "Scanned player match history"
                );
            }

            if let Ok(conn) = db.lock() {
                let _ = conn.execute(
                    "UPDATE puuid_queue SET crawled = 1 WHERE puuid = ?1",
                    params![puuid],
                );
            }

            for match_id in match_ids {
                if fetched_matches >= max_matches {
                    break;
                }
                if !seen_this_run.insert(match_id.clone()) {
                    continue;
                }

                let exists: bool = db
                    .lock()
                    .ok()
                    .and_then(|conn| {
                        conn.query_row(
                            "SELECT 1 FROM match_samples WHERE match_id = ?1",
                            params![match_id],
                            |_| Ok(true),
                        )
                        .ok()
                    })
                    .unwrap_or(false);

                if exists {
                    skipped_existing += 1;
                    continue;
                }

                let url =
                    format!("https://{regional}.api.riotgames.com/lol/match/v5/matches/{match_id}");
                let m: MatchDto = match self.get_json(&url).await {
                    Ok(m) => m,
                    Err(err) => {
                        warn!(error = %err, %match_id, "Skipping match due to fetch error");
                        continue;
                    }
                };

                if m.info.game_duration < 300 {
                    dropped_remakes += 1;
                    continue;
                }

                let patch = short_patch(&m.info.game_version);
                let payload_json = serde_json::to_string(&m)?;
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);

                if let Ok(conn) = db.lock() {
                    let _ = conn.execute(
                        "INSERT OR IGNORE INTO match_samples (match_id, patch, queue_id, payload_json, ingested_at)
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![m.metadata.match_id, patch, m.info.queue_id, payload_json, now],
                    );
                    // Snowball: enqueue all 10 participants from this match!
                    for participant_puuid in &m.metadata.participants {
                        if !participant_puuid.is_empty() {
                            let _ = conn.execute(
                                "INSERT OR IGNORE INTO puuid_queue (puuid, platform, crawled) VALUES (?1, ?2, 0)",
                                params![participant_puuid, platform.to_uppercase()],
                            );
                        }
                    }
                }

                if fetch_timelines {
                    // Best-effort: fetch Match-V5 Timeline for real starting items, early 10m items & exact buy order/times
                    let tl_url = format!(
                        "https://{regional}.api.riotgames.com/lol/match/v5/matches/{}/timeline",
                        m.metadata.match_id
                    );
                    match self.get_json::<MatchTimelineDto>(&tl_url).await {
                        Ok(tl) => {
                            if let Ok(tl_json) = serde_json::to_string(&tl)
                                && let Ok(conn) = db.lock()
                            {
                                let _ = conn.execute(
                                    "INSERT OR IGNORE INTO match_timelines (match_id, payload_json, ingested_at)
                                     VALUES (?1, ?2, ?3)",
                                    params![m.metadata.match_id, tl_json, now],
                                );
                            }
                        }
                        Err(err) => {
                            warn!(error = %err, match_id = %m.metadata.match_id, "Skipping timeline fetch error");
                        }
                    }
                }

                fetched_matches += 1;
                if fetched_matches == 1
                    || fetched_matches % 5 == 0
                    || fetched_matches == max_matches
                {
                    info!(
                        fetched_matches,
                        max_matches,
                        match_id = %m.metadata.match_id,
                        "Snowball crawler progress"
                    );
                }
            }
        }

        let (total_in_db, queued_puuids) = db
            .lock()
            .ok()
            .map(|conn| {
                let total: i64 = conn
                    .query_row("SELECT COUNT(*) FROM match_samples", [], |r| r.get(0))
                    .unwrap_or(0);
                let queued: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM puuid_queue WHERE crawled = 0",
                        [],
                        |r| r.get(0),
                    )
                    .unwrap_or(0);
                (total, queued)
            })
            .unwrap_or((0, 0));

        Ok(SyncReport {
            platform: platform.to_uppercase(),
            fetched_matches,
            skipped_existing,
            dropped_remakes,
            queued_puuids,
            total_in_db,
        })
    }

    /// Backfill Match-V5 Timelines for matches already stored in `match_samples`
    /// that do not yet have a corresponding row in `match_timelines`.
    pub async fn sync_missing_timelines(
        &self,
        db: &Mutex<Connection>,
        platform: &str,
        max_timelines: u32,
    ) -> Result<u32> {
        let missing_ids: Vec<String> = db
            .lock()
            .ok()
            .and_then(|conn| {
                let mut stmt = conn
                    .prepare(
                        "SELECT m.match_id FROM match_samples m
                         LEFT JOIN match_timelines t ON m.match_id = t.match_id
                         WHERE t.match_id IS NULL
                         LIMIT ?1",
                    )
                    .ok()?;
                let rows = stmt
                    .query_map(params![max_timelines], |r| r.get::<_, String>(0))
                    .ok()?;
                Some(rows.flatten().collect())
            })
            .unwrap_or_default();

        if missing_ids.is_empty() {
            info!("All stored matches already have timelines");
            return Ok(0);
        }

        let mut fetched = 0u32;
        for match_id in missing_ids {
            let regional = match match_id.split('_').next().unwrap_or(platform) {
                p if !p.is_empty() => platform_to_regional(p),
                _ => platform_to_regional(platform),
            };
            let url = format!(
                "https://{regional}.api.riotgames.com/lol/match/v5/matches/{match_id}/timeline"
            );
            match self.get_json::<MatchTimelineDto>(&url).await {
                Ok(tl) => {
                    let payload_json = serde_json::to_string(&tl)?;
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    if let Ok(conn) = db.lock() {
                        let _ = conn.execute(
                            "INSERT OR IGNORE INTO match_timelines (match_id, payload_json, ingested_at)
                             VALUES (?1, ?2, ?3)",
                            params![match_id, payload_json, now],
                        );
                    }
                    fetched += 1;
                    if fetched == 1 || fetched % 10 == 0 {
                        info!(fetched, %match_id, "Timeline backfill progress");
                    }
                }
                Err(err) => {
                    warn!(error = %err, %match_id, "Failed to fetch match timeline");
                }
            }
        }
        Ok(fetched)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emerald_plus_seed_endpoints_cover_emerald_diamond_and_apex() {
        let eps = build_seed_endpoints("EUW1", SeedBracket::EmeraldPlus);
        // 4 Emerald + 4 Diamond + Master + Grandmaster + Challenger = 11 endpoints
        assert_eq!(eps.len(), 11);
        assert!(eps.iter().any(|e| matches!(
            e,
            SeedEndpoint::Division { tier: "EMERALD", division: "I", url }
            if url == "https://euw1.api.riotgames.com/lol/league/v4/entries/RANKED_SOLO_5x5/EMERALD/I?page=1"
        )));
        assert!(eps.iter().any(|e| matches!(
            e,
            SeedEndpoint::Division {
                tier: "DIAMOND",
                division: "IV",
                ..
            }
        )));
        assert!(eps.iter().any(|e| matches!(
            e,
            SeedEndpoint::Apex {
                label: "masterleagues",
                ..
            }
        )));
        assert!(eps.iter().any(|e| matches!(
            e,
            SeedEndpoint::Apex {
                label: "challengerleagues",
                ..
            }
        )));
    }

    #[test]
    fn high_elo_seed_endpoints_remain_apex_only() {
        let eps = build_seed_endpoints("EUN1", SeedBracket::HighElo);
        assert_eq!(eps.len(), 2);
        assert!(eps.iter().all(|e| matches!(e, SeedEndpoint::Apex { .. })));
    }
}
