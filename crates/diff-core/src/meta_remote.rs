use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use diff_types::{
    AugmentRecommendation, ChampionBuild, ChampionId, GameMode, Role, TierListEntry, TierListFilter,
};
use tracing::warn;

use crate::{CoreError, MetaDataProvider};

/// Remote HTTP `MetaDataProvider` talking to `diff-server` (axum + SQLite + Riot API),
/// with automatic transparent fallback to `LocalJsonMetaProvider` when the server is offline.
pub struct RemoteApiProvider {
    base_url: String,
    http: reqwest::Client,
    fallback: Arc<dyn MetaDataProvider>,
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
}

#[async_trait]
impl MetaDataProvider for RemoteApiProvider {
    async fn get_tier_list(
        &self,
        filter: &TierListFilter,
    ) -> Result<Vec<TierListEntry>, CoreError> {
        let url = format!("{}/v1/tierlist", self.base_url);
        match self.http.post(&url).json(filter).send().await {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(list) = resp.json::<Vec<TierListEntry>>().await {
                    return Ok(list);
                }
            }
            Err(err) => {
                warn!(error = %err, "diff-server unreachable, using local MetaDataProvider");
            }
            _ => {}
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
        let url = format!("{}/v1/champions/{}/build", self.base_url, champion_id.0);
        let mut req = self.http.get(&url).query(&[("mode", format!("{mode:?}"))]);
        if let Some(r) = role {
            req = req.query(&[("role", format!("{r:?}"))]);
        }
        if let Ok(resp) = req.send().await {
            if resp.status().is_success() {
                if let Ok(build) = resp.json::<ChampionBuild>().await {
                    return Ok(build);
                }
            }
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
        if let Ok(resp) = req.send().await {
            if resp.status().is_success() {
                if let Ok(list) = resp.json::<Vec<AugmentRecommendation>>().await {
                    return Ok(list);
                }
            }
        }
        self.fallback.get_augment_tier_list(champion_id).await
    }
}
