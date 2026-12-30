pub mod aram_mayhem;
pub mod augments;
pub mod bus;
pub mod catalog;
pub mod config;
pub mod draft;
pub mod error;
pub mod feedback;
pub mod mayhem_official;
pub mod meta_local;
pub mod meta_remote;
pub mod ports;
pub mod state;

pub use aram_mayhem::{AramHexBundle, AramHexStore, AramMayhemBuilds, AramMayhemDataset};
pub use augments::{
    AugmentDetector, AugmentSynergyEngine, IconHashDetector, RgbaImageCrop, dhash_64,
    hamming_distance,
};
pub use bus::EventBus;
pub use catalog::{DDragonAssetStore, fallback_augments, fallback_catalog};
pub use config::{ConfigStore, app_data_dir};
pub use draft::{DraftEngine, compute_damage_profile, damage_for_champions, infer_primary_role};
pub use error::CoreError;
pub use mayhem_official::{MayhemOfficialBuild, MayhemOfficialStore};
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
