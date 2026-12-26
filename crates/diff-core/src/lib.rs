pub mod aram_mayhem;
pub mod augments;
pub mod bus;
pub mod catalog;
pub mod config;
pub mod draft;
pub mod error;
pub mod meta_local;
pub mod meta_remote;
pub mod ports;
pub mod state;

pub use aram_mayhem::{AramHexStore, AramMayhemDataset};
pub use augments::{
    dhash_64, hamming_distance, AugmentDetector, AugmentSynergyEngine, IconHashDetector,
    RgbaImageCrop,
};
pub use bus::EventBus;
pub use catalog::{fallback_augments, fallback_catalog, DDragonAssetStore};
pub use config::{app_data_dir, ConfigStore};
pub use draft::{compute_damage_profile, infer_primary_role, DraftEngine};
pub use error::CoreError;
pub use meta_local::LocalJsonMetaProvider;
pub use meta_remote::RemoteApiProvider;
pub use ports::{LeagueClientPort, MetaDataProvider, StaticAssetStore};
pub use state::AppCore;

#[cfg(test)]
mod tests {
    use super::*;
    use diff_types::{ChampionId, GameMode, RankTier, Role, TierListFilter};

    #[tokio::test]
    async fn local_meta_provider_returns_sorted_tier_list_and_builds() {
        let provider = LocalJsonMetaProvider::new();
        let list = provider
            .get_tier_list(&TierListFilter {
                mode: GameMode::RankedSolo,
                role: Some(Role::Mid),
                rank: RankTier::EmeraldPlus,
                search: None,
            })
            .await
            .expect("tier list");

        assert!(!list.is_empty());
        assert!(list.iter().all(|e| e.role == Some(Role::Mid)));

        let build = provider
            .get_champion_build(ChampionId(103), GameMode::AramMayhem, None, "15.24.1")
            .await
            .expect("ahri build");
        assert_eq!(build.skill_order.len(), 18);
        assert!(!build.augments.is_empty());
    }
}
