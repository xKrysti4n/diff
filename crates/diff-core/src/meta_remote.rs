use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use diff_types::{
    AugmentRecommendation, ChampionBuild, ChampionId, GameMode, Role, TierListEntry, TierListFilter,
};
use serde::Deserialize;
use tracing::warn;

use crate::{CoreError, MetaDataProvider};

/// Remote HTTP `MetaDataProvider` backed by either:
/// - the Cloudflare Pages meta API (`/v1/meta/tierlist`, `/v1/meta/champions/:id`), or
/// - a self-hosted `diff-server` (`/v1/tierlist`, `/v1/champions/:id/build`, `/v1/augments`),
///
/// with automatic transparent fallback to `LocalJsonMetaProvider` when the server is
/// offline or has no data for the requested mode/champion.
pub struct RemoteApiProvider {
    base_url: String,
    http: reqwest::Client,
    fallback: Arc<dyn MetaDataProvider>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MetaTierListResponse {
    #[serde(default)]
    tier_lists: HashMap<GameMode, Vec<TierListEntry>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MetaChampionShard {
    #[serde(default)]
    builds: Vec<ChampionBuild>,
}

impl RemoteApiProvider {
    pub fn new(base_url: impl Into<String>, fallback: Arc<dyn MetaDataProvider>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(4))
            .user_agent("diff-client/0.1")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            http,
            fallback,
        }
    }

    async fn cloudflare_tier_list(&self, filter: &TierListFilter) -> Option<Vec<TierListEntry>> {
        let url = format!("{}/v1/meta/tierlist", self.base_url);
        let resp = self.http.get(&url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let payload = resp.json::<MetaTierListResponse>().await.ok()?;
        let entries = payload.tier_lists.get(&filter.mode)?;
        if entries.is_empty() {
            return None;
        }
        Some(filter_tier_entries(entries, filter))
    }

    async fn cloudflare_champion_build(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    ) -> Option<ChampionBuild> {
        let url = format!("{}/v1/meta/champions/{}", self.base_url, champion_id.0);
        let resp = self.http.get(&url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let shard = resp.json::<MetaChampionShard>().await.ok()?;
        select_build(shard.builds, champion_id, mode, role)
    }

    async fn diff_server_tier_list(&self, filter: &TierListFilter) -> Option<Vec<TierListEntry>> {
        let url = format!("{}/v1/tierlist", self.base_url);
        match self.http.post(&url).json(filter).send().await {
            Ok(resp) if resp.status().is_success() => resp.json::<Vec<TierListEntry>>().await.ok(),
            Err(err) => {
                warn!(error = %err, "diff-server unreachable, using local MetaDataProvider");
                None
            }
            _ => None,
        }
    }

    async fn diff_server_champion_build(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    ) -> Option<ChampionBuild> {
        let url = format!("{}/v1/champions/{}/build", self.base_url, champion_id.0);
        let mut req = self.http.get(&url).query(&[("mode", format!("{mode:?}"))]);
        if let Some(r) = role {
            req = req.query(&[("role", format!("{r:?}"))]);
        }
        let resp = req.send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        resp.json::<ChampionBuild>().await.ok()
    }
}

fn filter_tier_entries(entries: &[TierListEntry], filter: &TierListFilter) -> Vec<TierListEntry> {
    entries
        .iter()
        .filter(|e| match filter.role {
            Some(role) if matches!(filter.mode, GameMode::RankedSolo | GameMode::Normal) => {
                e.role == Some(role)
            }
            _ => true,
        })
        .cloned()
        .collect()
}

fn select_build(
    builds: Vec<ChampionBuild>,
    champion_id: ChampionId,
    mode: GameMode,
    role: Option<Role>,
) -> Option<ChampionBuild> {
    let mut matching: Vec<ChampionBuild> = builds
        .into_iter()
        .filter(|b| b.champion_id == champion_id && b.mode == mode)
        .collect();
    if let Some(role) = role
        && let Some(pos) = matching.iter().position(|b| b.role == Some(role))
    {
        return Some(matching.swap_remove(pos));
    }
    matching.into_iter().max_by_key(|b| b.analytics.total_games)
}

#[async_trait]
impl MetaDataProvider for RemoteApiProvider {
    async fn get_tier_list(
        &self,
        filter: &TierListFilter,
    ) -> Result<Vec<TierListEntry>, CoreError> {
        if let Some(list) = self.cloudflare_tier_list(filter).await {
            return Ok(list);
        }
        if let Some(list) = self.diff_server_tier_list(filter).await {
            return Ok(list);
        }
        self.fallback.get_tier_list(filter).await
    }

    async fn get_champion_build(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
        patch: &str,
    ) -> Result<ChampionBuild, CoreError> {
        if let Some(build) = self
            .cloudflare_champion_build(champion_id, mode, role)
            .await
        {
            return Ok(build);
        }
        if let Some(build) = self
            .diff_server_champion_build(champion_id, mode, role)
            .await
        {
            return Ok(build);
        }
        self.fallback
            .get_champion_build(champion_id, mode, role, patch)
            .await
    }

    async fn get_augment_tier_list(
        &self,
        champion_id: Option<ChampionId>,
    ) -> Result<Vec<AugmentRecommendation>, CoreError> {
        let url = format!("{}/v1/augments", self.base_url);
        let mut req = self.http.get(&url);
        if let Some(id) = champion_id {
            req = req.query(&[("champion_id", id.0)]);
        }
        if let Ok(resp) = req.send().await
            && resp.status().is_success()
            && let Ok(list) = resp.json::<Vec<AugmentRecommendation>>().await
        {
            return Ok(list);
        }
        self.fallback.get_augment_tier_list(champion_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use diff_types::{BuildAnalytics, ChampionId, GameMode, Role, Tier};

    fn sample_tier_entries() -> Vec<TierListEntry> {
        vec![
            TierListEntry {
                champion_id: ChampionId(103),
                role: Some(Role::Mid),
                tier: Tier::S,
                win_rate: 51.4,
                pick_rate: 8.0,
                ban_rate: 1.0,
                matches: 10_000,
                counters: vec![],
                trend: 0,
            },
            TierListEntry {
                champion_id: ChampionId(266),
                role: Some(Role::Top),
                tier: Tier::A,
                win_rate: 50.2,
                pick_rate: 5.0,
                ban_rate: 2.0,
                matches: 8_000,
                counters: vec![],
                trend: 0,
            },
        ]
    }

    fn sample_build(champion_id: u32, role: Option<Role>, total_games: u32) -> ChampionBuild {
        ChampionBuild {
            champion_id: ChampionId(champion_id),
            mode: GameMode::RankedSolo,
            role,
            patch: "16.24.1".into(),
            win_rate: 51.0,
            pick_rate: 4.0,
            runes: diff_types::RunePageSetup {
                name: "test".into(),
                primary_style_id: 8100,
                sub_style_id: 8200,
                selected_perk_ids: vec![],
            },
            summoner_spells: [
                diff_types::SummonerSpellId(4),
                diff_types::SummonerSpellId(14),
            ],
            skill_order: vec![],
            items: diff_types::ItemBuildPath {
                starter: vec![],
                boots: vec![],
                core: vec![],
                situational: vec![],
            },
            matchups: vec![],
            augments: vec![],
            analytics: BuildAnalytics {
                total_games,
                ..Default::default()
            },
        }
    }

    #[test]
    fn parses_cloudflare_tierlist_and_filters_role() {
        let payload = serde_json::json!({
            "patch": "16.24.1",
            "totalMatches": 1000,
            "tierLists": { "rankedSolo": sample_tier_entries() }
        });
        let parsed: MetaTierListResponse = serde_json::from_value(payload).expect("tier list");
        let entries = parsed
            .tier_lists
            .get(&GameMode::RankedSolo)
            .expect("ranked");
        let filtered = filter_tier_entries(
            entries,
            &TierListFilter {
                mode: GameMode::RankedSolo,
                role: Some(Role::Mid),
                rank: diff_types::RankTier::EmeraldPlus,
                search: None,
            },
        );
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].champion_id, ChampionId(103));
        assert_eq!(filtered[0].pick_rate, 8.0);
    }

    #[test]
    fn selects_exact_role_build_from_cloudflare_shard_then_highest_sample() {
        let shard = serde_json::json!({
            "championId": 103,
            "patch": "16.24.1",
            "builds": [
                sample_build(103, Some(Role::Support), 500),
                sample_build(103, Some(Role::Mid), 9_000),
                sample_build(103, None, 50_000),
                sample_build(266, Some(Role::Mid), 70_000)
            ]
        });
        let parsed: MetaChampionShard = serde_json::from_value(shard).expect("shard");

        let mid = select_build(
            parsed.builds.clone(),
            ChampionId(103),
            GameMode::RankedSolo,
            Some(Role::Mid),
        )
        .expect("mid build");
        assert_eq!(mid.role, Some(Role::Mid));
        assert_eq!(mid.analytics.total_games, 9_000);

        let fallback = select_build(
            parsed.builds,
            ChampionId(103),
            GameMode::RankedSolo,
            Some(Role::Jungle),
        )
        .expect("fallback build");
        assert_eq!(fallback.analytics.total_games, 50_000);
    }
}
