use async_trait::async_trait;
use diff_types::{
    AugmentRecommendation, CacheStatus, ChampionBuild, ChampionId, GameMode, ItemSetSetup, Role,
    RunePageSetup, StaticCatalog, SummonerSpellId, TierListEntry, TierListFilter,
};

use crate::CoreError;

#[async_trait]
pub trait MetaDataProvider: Send + Sync {
    async fn get_tier_list(&self, filter: &TierListFilter)
    -> Result<Vec<TierListEntry>, CoreError>;

    async fn get_champion_build(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
        patch: &str,
    ) -> Result<ChampionBuild, CoreError>;

    async fn get_augment_tier_list(
        &self,
        champion_id: Option<ChampionId>,
    ) -> Result<Vec<AugmentRecommendation>, CoreError>;
}

#[async_trait]
pub trait StaticAssetStore: Send + Sync {
    async fn load_catalog(
        &self,
        force_refresh: bool,
    ) -> Result<(StaticCatalog, CacheStatus), CoreError>;
}

#[async_trait]
pub trait LeagueClientPort: Send + Sync {
    async fn import_runes(
        &self,
        champion_id: ChampionId,
        runes: &RunePageSetup,
    ) -> Result<String, CoreError>;

    async fn import_summoner_spells(
        &self,
        champion_id: ChampionId,
        spells: [SummonerSpellId; 2],
    ) -> Result<String, CoreError>;

    async fn import_item_set(
        &self,
        champion_id: ChampionId,
        setup: &ItemSetSetup,
    ) -> Result<String, CoreError>;

    async fn champ_select_action(
        &self,
        _action_id: i64,
        _champion_id: ChampionId,
        _complete: bool,
    ) -> Result<String, CoreError> {
        Err(CoreError::Provider(
            "Champ Select actions are not supported by this League client adapter".into(),
        ))
    }

    async fn bench_swap(&self, _champion_id: ChampionId) -> Result<String, CoreError> {
        Err(CoreError::Provider(
            "Bench swap is not supported by this League client adapter".into(),
        ))
    }
}
