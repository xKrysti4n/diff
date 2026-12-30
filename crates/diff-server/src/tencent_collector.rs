//! One-shot Tencent 101 Summoner's Rift collector backed by SQLite.
//!
//! Fetches the public champion rankings (all role rows from `lane=ALL`) and
//! per champion-role build/rune/spell/skill/matchup payloads, stores the raw
//! payloads in `tencent_rankings` and `tencent_champion_payloads`, and records
//! the active patch/tier in `tencent_meta`.

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Result, anyhow, bail};
use diff_types::Role;
use reqwest::StatusCode;
use reqwest::header::{HeaderMap, HeaderValue};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Map, Value};
use tracing::{info, warn};

use crate::tencent_models::{
    RANKING_LANE_ALL, RANKING_TIERS, TencentRankingRow, extract_payload, is_patch_name, lane_code,
    parse_rankings, parse_version_list, stat_date_from_payload,
};

const TENCENT_BASE_URL: &str = "https://mlol.qt.qq.com";
const TENCENT_VERSION_LIST_URL: &str =
    "https://mlol.qt.qq.com/go/database/versionlist?zone=lol&from=h5";

#[derive(Debug, Clone)]
pub struct TencentSyncOptions {
    pub patch: Option<String>,
    pub rank_tier: u32,
    pub build_tier: u32,
}

impl Default for TencentSyncOptions {
    fn default() -> Self {
        Self {
            patch: None,
            rank_tier: 26,
            build_tier: 255,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TencentSyncReport {
    pub patch: String,
    pub rank_tier: u32,
    pub build_tier: u32,
    pub stat_date: String,
    pub ranking_rows: usize,
    pub fetched_champions: u32,
    pub skipped_existing: u32,
    pub failed_champions: u32,
    pub request_errors: u32,
    pub stored_champions: i64,
}

pub struct TencentCollector {
    http: reqwest::Client,
    rate_delay: Duration,
}

impl TencentCollector {
    pub fn new(rate_delay_ms: u64) -> Result<Self> {
        let mut headers = HeaderMap::new();
        headers.insert("Referer", HeaderValue::from_static("https://101.qq.com/"));
        headers.insert("Accept", HeaderValue::from_static("application/json"));

        let http = reqwest::Client::builder()
            .default_headers(headers)
            .timeout(Duration::from_secs(20))
            .user_agent("diff-server/0.1")
            .build()?;

        Ok(Self {
            http,
            rate_delay: Duration::from_millis(rate_delay_ms.max(25)),
        })
    }

    async fn get_json(&self, url: &str) -> Result<Value> {
        for attempt in 0..4 {
            tokio::time::sleep(self.rate_delay).await;
            match self.http.get(url).send().await {
                Ok(resp) => {
                    if resp.status() == StatusCode::TOO_MANY_REQUESTS {
                        let wait_secs = resp
                            .headers()
                            .get("Retry-After")
                            .and_then(|value| value.to_str().ok())
                            .and_then(|value| value.parse::<u64>().ok())
                            .unwrap_or(5);
                        warn!(wait_secs, attempt, "Tencent 101 rate limit — backing off");
                        tokio::time::sleep(Duration::from_secs(wait_secs + 1)).await;
                        continue;
                    }
                    if resp.status().is_server_error() {
                        let status = resp.status();
                        if status == StatusCode::NOT_IMPLEMENTED {
                            return Err(anyhow!(
                                "Tencent 101 WAF blocked request (HTTP 501); wait before retrying"
                            ));
                        }
                        warn!(%status, attempt, "Tencent 101 server error — retrying");
                        tokio::time::sleep(Duration::from_millis(500 * (attempt as u64 + 1))).await;
                        continue;
                    }
                    if !resp.status().is_success() {
                        let status = resp.status();
                        let body = resp.text().await.unwrap_or_default();
                        if body.contains("waf.tencent.com") {
                            return Err(anyhow!(
                                "Tencent 101 WAF blocked request (HTTP {status}); wait before retrying"
                            ));
                        }
                        return Err(anyhow!("Tencent 101 API error {status}: {body}"));
                    }
                    match resp.json::<Value>().await {
                        Ok(value) => return Ok(value),
                        Err(err) if attempt < 3 => {
                            warn!(error = %err, attempt, "Tencent 101 invalid JSON — retrying");
                            continue;
                        }
                        Err(err) => return Err(err.into()),
                    }
                }
                Err(err) if attempt < 3 => {
                    warn!(error = %err, attempt, "Tencent 101 request error — retrying");
                    tokio::time::sleep(Duration::from_millis(500 * (attempt as u64 + 1))).await;
                }
                Err(err) => return Err(err.into()),
            }
        }
        Err(anyhow!(
            "Tencent 101 request failed after retries for {url}"
        ))
    }

    pub async fn latest_patch(&self) -> Result<String> {
        let payload = self.get_json(TENCENT_VERSION_LIST_URL).await?;
        let versions = parse_version_list(&payload);
        let version = versions
            .first()
            .ok_or_else(|| anyhow!("Tencent 101 version list did not contain a patch"))?;
        info!(
            patch = %version.name,
            public_date = %version.public_date,
            "Resolved latest Tencent 101 patch"
        );
        Ok(version.name.clone())
    }

    async fn fetch_ranking(&self, patch: &str, tier: u32) -> Result<Option<Value>> {
        let url = format!(
            "{TENCENT_BASE_URL}/go/battle_info/odp_proxy/lol_101strategy?itier={tier}&version_id={patch}&lane={RANKING_LANE_ALL}&sort_metric=1&sort_order=2"
        );
        let envelope = self.get_json(&url).await?;
        Ok(extract_payload(&envelope))
    }

    async fn fetch_champion_kind(
        &self,
        patch: &str,
        kind: &str,
        lane: &str,
        champion_id: u32,
        tier: u32,
    ) -> Result<Option<Value>> {
        let url = format!(
            "{TENCENT_BASE_URL}/go/battle_info/odp_proxy/lol_101strategy_{kind}?itier={tier}&version_id={patch}&lane={lane}&championid={champion_id}"
        );
        let envelope = self.get_json(&url).await?;
        Ok(extract_payload(&envelope))
    }

    fn existing_champion(
        db: &Mutex<Connection>,
        patch: &str,
        build_tier: u32,
        lane: &str,
        champion_id: u32,
    ) -> Result<bool> {
        let conn = db
            .lock()
            .map_err(|_| anyhow!("database lock poisoned while checking Tencent cache"))?;
        let payload: Option<String> = conn
            .query_row(
                "SELECT payload_json FROM tencent_champion_payloads
                 WHERE patch = ?1 AND tier = ?2 AND lane = ?3 AND champion_id = ?4",
                params![patch, build_tier, lane, champion_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(payload
            .and_then(|json| serde_json::from_str::<Value>(&json).ok())
            .and_then(|value| value.as_object().cloned())
            .is_some_and(|payloads| {
                ["build", "runeinfo", "skill", "skill_point", "confront"]
                    .iter()
                    .all(|kind| payloads.contains_key(*kind))
            }))
    }

    /// Fetch the latest (or requested) patch and persist rankings and champion
    /// payloads in SQLite, updating `tencent_meta` to point at the new snapshot.
    pub async fn sync(
        &self,
        db: &Mutex<Connection>,
        opts: &TencentSyncOptions,
    ) -> Result<TencentSyncReport> {
        let patch = match opts.patch.as_deref() {
            Some(value) if !value.trim().is_empty() => {
                let value = value.trim();
                if !is_patch_name(value) {
                    bail!("TENCENT_PATCH must look like '16.24', got '{value}'");
                }
                value.to_string()
            }
            _ => self.latest_patch().await?,
        };

        let mut tiers = RANKING_TIERS.to_vec();
        if !tiers.contains(&opts.rank_tier) {
            tiers.push(opts.rank_tier);
        }

        let mut selected_rows: Vec<TencentRankingRow> = Vec::new();
        let mut selected_stat_date = String::new();
        let mut selected_found = false;

        for tier in tiers {
            match self.fetch_ranking(&patch, tier).await {
                Ok(Some(inner)) => {
                    let parsed = parse_rankings(&inner);
                    let stat_date = parsed.stat_date.clone();
                    let payload_json = serde_json::to_string(&inner)?;
                    let now = unix_now();
                    {
                        let conn = db.lock().map_err(|_| {
                            anyhow!("database lock poisoned while storing rankings")
                        })?;
                        conn.execute(
                            "INSERT OR REPLACE INTO tencent_rankings
                             (patch, tier, lane, stat_date, payload_json, fetched_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                            params![patch, tier, RANKING_LANE_ALL, stat_date, payload_json, now],
                        )?;
                    }
                    info!(
                        patch = %patch,
                        tier,
                        stat_date = %stat_date,
                        rows = parsed.rows.len(),
                        "Stored Tencent 101 ranking"
                    );
                    if tier == opts.rank_tier {
                        selected_found = true;
                        selected_stat_date = stat_date;
                        selected_rows = parsed.rows;
                    }
                }
                Ok(None) => {
                    warn!(patch = %patch, tier, "Tencent 101 ranking payload is empty");
                }
                Err(err) => {
                    warn!(error = %err, patch = %patch, tier, "Failed to fetch Tencent 101 ranking");
                }
            }
        }

        if !selected_found || selected_rows.is_empty() {
            bail!(
                "Tencent 101 rankings unavailable for patch {patch} tier {}",
                opts.rank_tier
            );
        }

        let mut combos: Vec<(u32, Role)> = Vec::new();
        let mut seen: HashSet<(u32, Role)> = HashSet::new();
        for row in &selected_rows {
            if seen.insert((row.champion_id, row.role)) {
                combos.push((row.champion_id, row.role));
            }
        }

        let mut fetched_champions = 0u32;
        let mut skipped_existing = 0u32;
        let mut failed_champions = 0u32;
        let mut request_errors = 0u32;

        for (index, (champion_id, role)) in combos.iter().enumerate() {
            let lane = lane_code(*role);
            if Self::existing_champion(db, &patch, opts.build_tier, lane, *champion_id)? {
                skipped_existing += 1;
                continue;
            }

            let mut payloads = Map::new();
            let mut waf_blocked = false;
            for kind in ["build", "runeinfo", "skill", "skill_point", "confront"] {
                match self
                    .fetch_champion_kind(&patch, kind, lane, *champion_id, opts.build_tier)
                    .await
                {
                    Ok(Some(value)) => {
                        payloads.insert(kind.to_string(), value);
                    }
                    Ok(None) => {
                        payloads.insert(kind.to_string(), Value::Null);
                    }
                    Err(err) => {
                        request_errors += 1;
                        if err.to_string().contains("WAF blocked") {
                            warn!(
                                error = %err,
                                patch = %patch,
                                lane,
                                champion_id,
                                kind,
                                "Tencent 101 WAF blocked further requests — stopping this run"
                            );
                            waf_blocked = true;
                            break;
                        }
                        warn!(
                            error = %err,
                            patch = %patch,
                            lane,
                            champion_id,
                            kind,
                            "Failed to fetch Tencent 101 champion payload"
                        );
                    }
                }
            }
            if waf_blocked {
                failed_champions += 1;
                break;
            }

            let has_core = ["build", "runeinfo"]
                .iter()
                .any(|kind| payloads.get(*kind).is_some_and(|value| !value.is_null()));
            if !has_core {
                failed_champions += 1;
                continue;
            }

            let stat_date = ["build", "runeinfo", "skill", "skill_point", "confront"]
                .iter()
                .find_map(|kind| payloads.get(*kind).map(stat_date_from_payload))
                .filter(|value| !value.is_empty())
                .unwrap_or_default();
            let payload_json = serde_json::to_string(&Value::Object(payloads))?;
            let now = unix_now();
            {
                let conn = db.lock().map_err(|_| {
                    anyhow!("database lock poisoned while storing champion payloads")
                })?;
                conn.execute(
                    "INSERT OR REPLACE INTO tencent_champion_payloads
                     (patch, tier, lane, champion_id, stat_date, payload_json, fetched_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        patch,
                        opts.build_tier,
                        lane,
                        *champion_id,
                        stat_date,
                        payload_json,
                        now
                    ],
                )?;
            }
            fetched_champions += 1;
            if fetched_champions == 1 || fetched_champions % 20 == 0 {
                info!(
                    fetched_champions,
                    total = combos.len(),
                    champion_id,
                    lane,
                    progress = format!("{}/{}", index + 1, combos.len()),
                    "Tencent 101 champion sync progress"
                );
            }
        }

        let now = unix_now();
        let stored_champions: i64 = {
            let conn = db
                .lock()
                .map_err(|_| anyhow!("database lock poisoned while updating Tencent meta"))?;
            conn.execute(
                "INSERT INTO tencent_meta (id, patch, tier, build_tier, updated_at)
                 VALUES (1, ?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET
                   patch = excluded.patch,
                   tier = excluded.tier,
                   build_tier = excluded.build_tier,
                   updated_at = excluded.updated_at",
                params![patch, opts.rank_tier, opts.build_tier, now],
            )?;
            conn.query_row(
                "SELECT COUNT(*) FROM tencent_champion_payloads WHERE patch = ?1 AND tier = ?2",
                params![patch, opts.build_tier],
                |row| row.get(0),
            )?
        };

        Ok(TencentSyncReport {
            patch,
            rank_tier: opts.rank_tier,
            build_tier: opts.build_tier,
            stat_date: selected_stat_date,
            ranking_rows: selected_rows.len(),
            fetched_champions,
            skipped_existing,
            failed_champions,
            request_errors,
            stored_champions,
        })
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::tencent_models::init_schema;

    #[test]
    fn sync_options_default_to_emerald_plus_rankings_and_all_tier_builds() {
        let options = TencentSyncOptions::default();
        assert_eq!(options.patch, None);
        assert_eq!(options.rank_tier, 26);
        assert_eq!(options.build_tier, 255);
    }

    #[test]
    fn skips_only_complete_existing_champion_payloads_in_cache() {
        let conn = Connection::open_in_memory().expect("memory db");
        init_schema(&conn).expect("schema");
        conn.execute(
            "INSERT INTO tencent_champion_payloads
             (patch, tier, lane, champion_id, stat_date, payload_json, fetched_at)
             VALUES ('16.24', 255, 'MIDDLE', 103, '20261229', '{}', 1)",
            [],
        )
        .expect("insert partial payload");
        conn.execute(
            "INSERT INTO tencent_champion_payloads
             (patch, tier, lane, champion_id, stat_date, payload_json, fetched_at)
             VALUES ('16.24', 255, 'TOP', 103, '20261229', ?1, 1)",
            params![
                serde_json::json!({
                    "build": {},
                    "runeinfo": {},
                    "skill": {},
                    "skill_point": {},
                    "confront": {}
                })
                .to_string()
            ],
        )
        .expect("insert complete payload");
        let db = Mutex::new(conn);
        assert!(
            !TencentCollector::existing_champion(&db, "16.24", 255, "MIDDLE", 103)
                .expect("partial lookup")
        );
        assert!(
            TencentCollector::existing_champion(&db, "16.24", 255, "TOP", 103)
                .expect("complete lookup")
        );
        assert!(
            !TencentCollector::existing_champion(&db, "16.24", 255, "JUNGLE", 103)
                .expect("missing lookup")
        );
    }

    #[test]
    fn latest_patch_parses_newest_version_from_list() {
        let payload = json!({
            "code": 0,
            "data": [
                {"id": "233", "name": "16.24", "public_date": "2026-12-10"},
                {"id": "232", "name": "16.23", "public_date": "2026-11-19"}
            ]
        });
        let versions = parse_version_list(&payload);
        assert_eq!(versions[0].name, "16.24");
    }
}
