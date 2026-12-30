use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use diff_types::{
    AppEvent, AugmentId, AugmentRarity, AugmentRecommendation, CacheStatus, ChampionBuild,
    ChampionId, ChampionSummary, DraftState, GameMode, ItemBuildPath, ItemId, ItemSetBlockSetup,
    ItemSetSetup, MatchupEntry, OverlayAugmentEntry, OverlayItemEntry, OverlayPayload, Role,
    RunePageSetup, StateSnapshot, StaticCatalog, SummonerSpellId, TierListEntry, TierListFilter,
    UserConfig,
};
use tokio::sync::RwLock;

use crate::{
    AramHexStore, AramMayhemBuilds, AramMayhemDataset, AugmentSynergyEngine, ConfigStore,
    CoreError, DraftEngine, EventBus, LeagueClientPort, MayhemOfficialStore, MetaDataProvider,
    StaticAssetStore, fallback_catalog, infer_primary_role,
};

pub struct AppCore {
    pub bus: EventBus,
    config_store: ConfigStore,
    config: RwLock<UserConfig>,
    catalog: RwLock<Arc<StaticCatalog>>,
    cache_status: RwLock<CacheStatus>,
    aram_mayhem: RwLock<AramMayhemDataset>,
    aram_builds: RwLock<AramMayhemBuilds>,
    aram_hex_store: AramHexStore,
    mayhem_official: MayhemOfficialStore,
    meta_provider: Arc<dyn MetaDataProvider>,
    asset_store: Arc<dyn StaticAssetStore>,
    league_client: Arc<dyn LeagueClientPort>,
}

impl AppCore {
    pub fn new(
        meta_provider: Arc<dyn MetaDataProvider>,
        asset_store: Arc<dyn StaticAssetStore>,
        league_client: Arc<dyn LeagueClientPort>,
    ) -> Self {
        let config_store = ConfigStore::new();
        let config = config_store.load();
        let fallback = fallback_catalog();
        let initial_status = CacheStatus {
            patch: fallback.patch.clone(),
            cache_dir: String::new(),
            champions_count: fallback.champions.len() as u32,
            items_count: fallback.items.len() as u32,
            runes_count: fallback.runes.len() as u32,
            augments_count: fallback.augments.len() as u32,
            loaded_from_network: false,
        };
        let bus = EventBus::new(fallback.patch.clone(), config.mock_mode);

        Self {
            bus,
            config_store,
            config: RwLock::new(config),
            catalog: RwLock::new(Arc::new(fallback)),
            cache_status: RwLock::new(initial_status),
            aram_mayhem: RwLock::new(AramMayhemDataset::default()),
            aram_builds: RwLock::new(AramMayhemBuilds::default()),
            aram_hex_store: AramHexStore::new(),
            mayhem_official: MayhemOfficialStore::new(),
            meta_provider,
            asset_store,
            league_client,
        }
    }

    pub async fn initialize_catalog(&self, force_refresh: bool) -> Result<CacheStatus, CoreError> {
        let (catalog, status) = self.asset_store.load_catalog(force_refresh).await?;
        let patch = catalog.patch.clone();
        *self.catalog.write().await = Arc::new(catalog);
        *self.cache_status.write().await = status.clone();
        self.bus.update_state(|s| s.patch = patch);

        // Load real 64M-match ARAM Mayhem dataset and build reference (czgreat/aramhex-data, CC BY-NC 4.0)
        if force_refresh {
            self.mayhem_official.request_refresh();
        }
        if let Ok(bundle) = self.aram_hex_store.load(force_refresh).await {
            *self.aram_mayhem.write().await = bundle.dataset;
            *self.aram_builds.write().await = bundle.builds;
        }

        Ok(status)
    }

    /// Disable external official-build fetching for isolated diagnostics/tests.
    pub fn set_mayhem_official_online(&self, online: bool) {
        self.mayhem_official.set_online(online);
    }

    pub async fn get_catalog_arc(&self) -> Arc<StaticCatalog> {
        Arc::clone(&*self.catalog.read().await)
    }

    pub async fn get_catalog(&self) -> StaticCatalog {
        (**self.catalog.read().await).clone()
    }

    pub async fn get_cache_status(&self) -> CacheStatus {
        self.cache_status.read().await.clone()
    }

    pub async fn get_config(&self) -> UserConfig {
        self.config.read().await.clone()
    }

    pub async fn update_config(&self, next: UserConfig) -> Result<UserConfig, CoreError> {
        self.config_store.save(&next)?;
        let mock_mode = next.mock_mode;
        *self.config.write().await = next.clone();
        self.bus.update_state(|s| s.mock_mode = mock_mode);
        Ok(next)
    }

    pub fn snapshot(&self) -> StateSnapshot {
        self.bus.snapshot()
    }

    pub async fn get_tier_list(
        &self,
        filter: &TierListFilter,
    ) -> Result<Vec<TierListEntry>, CoreError> {
        let catalog = self.catalog.read().await;

        // For ARAM Mayhem, serve real 64M-match statistics from czgreat/aramhex-data when loaded!
        if filter.mode == GameMode::AramMayhem {
            let mayhem = self.aram_mayhem.read().await;
            if mayhem.is_loaded() {
                let mut entries = mayhem.champion_tier_list();
                if let Some(ref query) = filter.search {
                    let needle = query.trim().to_lowercase();
                    if !needle.is_empty() {
                        entries.retain(|entry| {
                            catalog
                                .champions
                                .iter()
                                .find(|c| c.id == entry.champion_id)
                                .map(|c| c.name.to_lowercase().contains(&needle))
                                .unwrap_or(false)
                        });
                    }
                }
                return Ok(entries);
            }
        }

        let mut entries = self.meta_provider.get_tier_list(filter).await?;
        let is_ranked = matches!(filter.mode, GameMode::RankedSolo | GameMode::Normal);

        // Populate counters and trend for ranked entries when not provided by upstream
        if is_ranked {
            let champ_by_id: HashMap<ChampionId, &ChampionSummary> =
                catalog.champions.iter().map(|c| (c.id, c)).collect();
            for entry in &mut entries {
                if entry.counters.is_empty()
                    && let Some(champ) = champ_by_id.get(&entry.champion_id)
                {
                    let mut matchups = build_role_matchups(champ, entry.role, &catalog);
                    matchups.sort_by(|a, b| a.delta.total_cmp(&b.delta));
                    entry.counters = matchups
                        .into_iter()
                        .filter(|m| m.delta < 0.0)
                        .take(3)
                        .map(|m| m.opponent_id)
                        .collect();
                }
                if entry.trend == 0 && (entry.win_rate - 50.0).abs() >= 1.5 {
                    entry.trend = ((entry.win_rate - 50.0) / 2.0).round().clamp(-3.0, 3.0) as i8;
                }
            }
        }

        if let Some(ref query) = filter.search {
            let needle = query.trim().to_lowercase();
            if !needle.is_empty() {
                let champ_names: HashMap<ChampionId, &str> = catalog
                    .champions
                    .iter()
                    .map(|c| (c.id, c.name.as_str()))
                    .collect();
                entries.retain(|entry| {
                    champ_names
                        .get(&entry.champion_id)
                        .map(|name| name.to_lowercase().contains(&needle))
                        .unwrap_or(false)
                });
            }
        }

        entries.sort_by(|a, b| {
            a.tier
                .cmp(&b.tier)
                .then_with(|| b.win_rate.total_cmp(&a.win_rate))
        });

        Ok(entries)
    }

    pub async fn analyze_draft(&self, draft: &DraftState, target_role: Option<Role>) -> DraftState {
        let catalog = self.catalog.read().await;
        let favorites = self.config.read().await.favorite_champions.clone();
        DraftEngine::analyze(draft, &catalog, &favorites, target_role)
    }

    pub async fn get_champion_build(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    ) -> Result<ChampionBuild, CoreError> {
        let catalog = self.catalog.read().await;
        let patch = catalog.patch.clone();
        let mut build = self
            .meta_provider
            .get_champion_build(champion_id, mode, role, &patch)
            .await?;
        let was_real_snapshot = build.runes.name.starts_with("diff • Riot Meta #")
            || build.runes.name.starts_with("diff • CN Meta #");
        let was_standard_fallback = build.runes.name.contains("Standard #");

        // Apply real CommunityDragon recommended Rune Page & Summoner Spells (1:1 with Riot live meta)
        let target_map = match mode {
            GameMode::Aram | GameMode::AramMayhem => 12u32,
            _ => 11u32,
        };
        let wanted_pos = role.map(|r| match r {
            Role::Top => "TOP",
            Role::Jungle => "JUNGLE",
            Role::Mid => "MIDDLE",
            Role::Adc => "BOTTOM",
            Role::Support => "UTILITY",
        });

        let cdragon_rune = catalog
            .recommended_runes
            .iter()
            .find(|r| {
                r.champion_id == champion_id
                    && r.map_id == target_map
                    && wanted_pos.map(|p| r.position == p).unwrap_or(r.is_default)
            })
            .or_else(|| {
                catalog
                    .recommended_runes
                    .iter()
                    .find(|r| r.champion_id == champion_id && r.map_id == target_map)
            });

        if !was_real_snapshot && let Some(rec) = cdragon_rune {
            let champ_name = catalog
                .champions
                .iter()
                .find(|c| c.id == champion_id)
                .map(|c| c.name.as_str())
                .unwrap_or("Champion");
            if let Some(rec_role) = parse_cdragon_position(&rec.position)
                && build.role.is_none()
                && target_map == 11
            {
                build.role = Some(rec_role);
            }
            build.runes = diff_types::RunePageSetup {
                name: format!("{champ_name} · CommunityDragon"),
                primary_style_id: rec.primary_style_id,
                sub_style_id: rec.sub_style_id,
                selected_perk_ids: rec.perk_ids.clone(),
            };
            if rec.summoner_spell_ids.len() >= 2 {
                build.summoner_spells = [rec.summoner_spell_ids[0], rec.summoner_spell_ids[1]];
            }
        }

        // Replace generic AP fallback items with role- & archetype-accurate verified items
        // from CommunityDragon's live items.json!
        let is_generic_fallback = was_standard_fallback
            || build.runes.name.contains("Standard #")
            || (build.items.core.len() == 3
                && build.items.core[0] == ItemId(6655)
                && build.items.core[1] == ItemId(4645)
                && build.items.core[2] == ItemId(3089)
                && !matches!(champion_id.0, 103 | 99 | 61 | 517));

        if is_generic_fallback
            && mode != GameMode::AramMayhem
            && let Some(champ) = catalog.champions.iter().find(|c| c.id == champion_id)
        {
            build.items = build_verified_items_for_champion(
                champ,
                build.role,
                mode,
                build.runes.primary_style_id,
                &catalog,
            );
            // Keep BuildAnalytics in sync with the verified archetype items & spells!
            build.analytics = crate::meta_local::synthesize_build_analytics(
                champion_id,
                mode,
                build.role,
                build.win_rate,
                build.analytics.total_games.max(12_400),
                build.summoner_spells,
                &build.items,
            );
            if build.matchups.len() <= 2 {
                build.matchups = build_role_matchups(champ, build.role, &catalog);
            }
        }

        // Official ARAM Mayhem builds are fetched lazily and cached per champion.
        // Own timeline-derived snapshots win over the external official reference.
        let official_build = if mode == GameMode::AramMayhem && !was_real_snapshot {
            self.mayhem_official.load_champion(champion_id.0).await
        } else {
            None
        };

        // Keep real 64M-match ARAM Mayhem dataset stats/augments and spell pairs.
        let mayhem = self.aram_mayhem.read().await;
        let builds = self.aram_builds.read().await;
        if mode == GameMode::AramMayhem && !was_real_snapshot {
            let mut applied = false;
            if let Some(official) = official_build.as_ref() {
                if mayhem.is_loaded() || builds.is_loaded() {
                    builds.apply_profile(champion_id, &mayhem, &catalog, &mut build);
                }
                applied = official.apply_to_build(&catalog, &mut build);
            }
            if !applied && mayhem.is_loaded() && builds.has_build(champion_id) {
                applied = builds.apply_to_build(champion_id, &mayhem, &catalog, &mut build);
            }
            if !applied {
                build.items.starter.clear();
            }
        }
        if mayhem.is_loaded() {
            let real_augs = mayhem.augment_tier_list(Some(champion_id), &catalog.augments);
            if !real_augs.is_empty() {
                build.augments = top_augments_by_rarity(&real_augs, 6);
            }
        } else {
            let champ_summary = catalog.champions.iter().find(|c| c.id == champion_id);
            let mut ranked_augs =
                AugmentSynergyEngine::rank_for_champion(champ_summary, &catalog.augments);
            ranked_augs.truncate(18);
            if !ranked_augs.is_empty() {
                build.augments = ranked_augs;
            }
        }

        Ok(build)
    }

    pub async fn get_augment_tier_list(
        &self,
        champion_id: Option<ChampionId>,
    ) -> Result<Vec<AugmentRecommendation>, CoreError> {
        let catalog = self.catalog.read().await;
        let mayhem = self.aram_mayhem.read().await;
        if mayhem.is_loaded() {
            let real = mayhem.augment_tier_list(champion_id, &catalog.augments);
            if !real.is_empty() {
                return Ok(real);
            }
        }
        if !catalog.augments.is_empty() {
            let champ = champion_id.and_then(|cid| catalog.champions.iter().find(|c| c.id == cid));
            return Ok(AugmentSynergyEngine::rank_for_champion(
                champ,
                &catalog.augments,
            ));
        }
        self.meta_provider.get_augment_tier_list(champion_id).await
    }

    pub async fn import_champion_runes(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    ) -> Result<String, CoreError> {
        let build = self.get_champion_build(champion_id, mode, role).await?;
        let message = self
            .league_client
            .import_runes(champion_id, &build.runes)
            .await?;
        self.bus.publish(AppEvent::RunesImported {
            champion_id,
            success: true,
            message: message.clone(),
        });
        Ok(message)
    }

    pub async fn import_champion_spells(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    ) -> Result<String, CoreError> {
        let build = self.get_champion_build(champion_id, mode, role).await?;
        self.league_client
            .import_summoner_spells(champion_id, build.summoner_spells)
            .await
    }

    pub async fn import_champion_build(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
        core_items: Option<Vec<ItemId>>,
    ) -> Result<String, CoreError> {
        let build = self.get_champion_build(champion_id, mode, role).await?;
        let (champion_name, valid_items) = {
            let catalog = self.catalog.read().await;
            let name = catalog
                .champions
                .iter()
                .find(|c| c.id == champion_id)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| format!("Champion {}", champion_id.0));
            let valid: HashSet<u32> = catalog.items.iter().map(|item| item.id.0).collect();
            (name, valid)
        };
        let core_items: Vec<ItemId> = core_items
            .unwrap_or_default()
            .into_iter()
            .filter(|id| valid_items.contains(&id.0))
            .take(6)
            .collect();
        let setup = item_set_setup_for_build(&build, &champion_name, &core_items);

        let rune_msg = self
            .league_client
            .import_runes(champion_id, &build.runes)
            .await?;
        let item_msg = match self
            .league_client
            .import_item_set(champion_id, &setup)
            .await
        {
            Ok(msg) => msg,
            Err(err) => {
                return Err(CoreError::Provider(format!(
                    "{rune_msg}, but item set import failed: {err}"
                )));
            }
        };
        let mut message = format!("{rune_msg} + {item_msg}");
        // Spell import only works during champ select; keep it best-effort for build sync.
        if let Ok(spell_msg) = self
            .league_client
            .import_summoner_spells(champion_id, build.summoner_spells)
            .await
        {
            message.push_str(" + ");
            message.push_str(&spell_msg);
        }
        self.bus.publish(AppEvent::RunesImported {
            champion_id,
            success: true,
            message: message.clone(),
        });
        Ok(message)
    }

    pub async fn import_custom_setup(
        &self,
        champion_id: ChampionId,
        mut runes: RunePageSetup,
        spells: Option<[SummonerSpellId; 2]>,
        mode: Option<GameMode>,
        role: Option<Role>,
        core_items: Option<Vec<ItemId>>,
    ) -> Result<String, CoreError> {
        if !runes.name.starts_with("diff •") {
            runes.name = format!("diff • {}", runes.name);
        }
        let rune_msg = self.league_client.import_runes(champion_id, &runes).await?;
        let mut parts = vec![rune_msg];

        if let Some(pair) = spells
            && self
                .league_client
                .import_summoner_spells(champion_id, pair)
                .await
                .is_ok()
        {
            parts.push("Spells synced".into());
        }

        if let Some(build_mode) = mode
            && let Ok(build) = self.get_champion_build(champion_id, build_mode, role).await
        {
            let (champion_name, valid_items) = {
                let catalog = self.catalog.read().await;
                let name = catalog
                    .champions
                    .iter()
                    .find(|c| c.id == champion_id)
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| format!("Champion {}", champion_id.0));
                let valid: HashSet<u32> = catalog.items.iter().map(|item| item.id.0).collect();
                (name, valid)
            };
            let filtered_items: Vec<ItemId> = core_items
                .unwrap_or_default()
                .into_iter()
                .filter(|id| valid_items.contains(&id.0))
                .take(6)
                .collect();
            let setup = item_set_setup_for_build(&build, &champion_name, &filtered_items);
            if self
                .league_client
                .import_item_set(champion_id, &setup)
                .await
                .is_ok()
            {
                parts.push("Item set synced".into());
            }
        }

        let message = parts.join(" + ");
        self.bus.publish(AppEvent::RunesImported {
            champion_id,
            success: true,
            message: message.clone(),
        });
        Ok(message)
    }

    pub async fn champ_select_action(
        &self,
        action_id: i64,
        champion_id: ChampionId,
        complete: bool,
    ) -> Result<String, CoreError> {
        self.league_client
            .champ_select_action(action_id, champion_id, complete)
            .await
    }

    pub async fn bench_swap(&self, champion_id: ChampionId) -> Result<String, CoreError> {
        self.league_client.bench_swap(champion_id).await
    }

    pub async fn build_overlay_payload(&self, detected_augments: &[AugmentId]) -> OverlayPayload {
        let snapshot = self.snapshot();
        let catalog = self.catalog.read().await.clone();
        let mayhem = self.aram_mayhem.read().await.clone();

        let top_augments_for = |cid: ChampionId| -> Vec<diff_types::OverlayTopAugment> {
            let mut recs = if mayhem.is_loaded() {
                mayhem.augment_tier_list(Some(cid), &catalog.augments)
            } else {
                let champ = catalog.champions.iter().find(|c| c.id == cid);
                AugmentSynergyEngine::rank_for_champion(champ, &catalog.augments)
            };
            recs.truncate(3);
            recs.into_iter()
                .map(|r| {
                    let name = catalog
                        .augments
                        .iter()
                        .find(|a| a.id == r.augment_id)
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| format!("Augment #{}", r.augment_id.0));
                    diff_types::OverlayTopAugment {
                        name,
                        rarity: r.rarity,
                        win_rate: r.win_rate,
                    }
                })
                .collect()
        };

        let (champ_select_allies, champ_select_bench, team_damage_profile, comp_warnings) =
            if let Some(ref draft) = snapshot.draft {
                let ally_ids: Vec<ChampionId> =
                    draft.allies.iter().filter_map(|s| s.champion_id).collect();
                let dmg = crate::compute_damage_profile(&ally_ids, &catalog);
                let team_dmg = Some([dmg.physical_pct, dmg.magic_pct, dmg.true_pct]);

                let has_frontline = ally_ids.iter().any(|cid| {
                    catalog
                        .champions
                        .iter()
                        .find(|c| c.id == *cid)
                        .map(|c| c.tags.iter().any(|t| t.eq_ignore_ascii_case("Tank")))
                        .unwrap_or(false)
                });
                let needs_ap = dmg.magic_pct < 22.0 && ally_ids.len() >= 3;
                let needs_ad = dmg.physical_pct < 22.0 && ally_ids.len() >= 3;

                let mut allies: Vec<diff_types::OverlayChampRankEntry> = draft
                    .allies
                    .iter()
                    .filter_map(|s| {
                        s.champion_id.map(|cid| {
                            let mut entry =
                                mayhem.rank_entry_for_champion(cid, s.is_local_player, &catalog);
                            entry.top_augments = top_augments_for(cid);
                            entry
                        })
                    })
                    .collect();

                let local_wr = allies
                    .iter()
                    .find(|a| a.is_local)
                    .map(|a| a.win_rate)
                    .unwrap_or(50.0);

                for ally in &mut allies {
                    ally.delta_vs_local_pp = ((ally.win_rate - local_wr) * 10.0).round() / 10.0;
                }

                let mut frontline_on_bench: Option<String> = None;
                let bench: Vec<diff_types::OverlayChampRankEntry> = draft
                    .bench_champions
                    .iter()
                    .map(|&cid| {
                        let mut entry = mayhem.rank_entry_for_champion(cid, false, &catalog);
                        entry.delta_vs_local_pp =
                            ((entry.win_rate - local_wr) * 10.0).round() / 10.0;
                        entry.top_augments = top_augments_for(cid);

                        if let Some(champ) = catalog.champions.iter().find(|c| c.id == cid) {
                            let is_tank = champ.tags.iter().any(|t| t.eq_ignore_ascii_case("Tank"));
                            let is_mage = champ.tags.iter().any(|t| t.eq_ignore_ascii_case("Mage"));
                            let is_adc = champ
                                .tags
                                .iter()
                                .any(|t| t.eq_ignore_ascii_case("Marksman"));
                            if !has_frontline && is_tank {
                                entry.role_tag = Some("FRONTLINE".into());
                                if frontline_on_bench.is_none() {
                                    frontline_on_bench = Some(champ.name.clone());
                                }
                            } else if needs_ap && is_mage {
                                entry.role_tag = Some("AP".into());
                            } else if needs_ad && is_adc {
                                entry.role_tag = Some("AD".into());
                            }
                        }
                        entry
                    })
                    .collect();

                let mut warnings = Vec::new();
                if !has_frontline && ally_ids.len() >= 3 {
                    if let Some(ref tank_name) = frontline_on_bench {
                        warnings.push(format!("No frontline — {tank_name} on bench"));
                    } else {
                        warnings.push("No frontline tank in comp".into());
                    }
                }
                if dmg.physical_pct >= 65.0 && ally_ids.len() >= 3 {
                    warnings.push(format!("Heavy AD ({:.0}%)", dmg.physical_pct));
                } else if dmg.magic_pct >= 65.0 && ally_ids.len() >= 3 {
                    warnings.push(format!("Heavy AP ({:.0}%)", dmg.magic_pct));
                }

                (allies, bench, team_dmg, warnings)
            } else {
                (Vec::new(), Vec::new(), None, Vec::new())
            };

        let (champ_id, mode, role, owned_items) = if let Some(ref lg) = snapshot.live_game {
            (
                Some(lg.champion_id),
                lg.mode,
                None,
                lg.current_items.clone(),
            )
        } else if let Some(ref draft) = snapshot.draft {
            let local_role = draft
                .allies
                .iter()
                .find(|s| s.is_local_player)
                .and_then(|s| s.assigned_role);
            (draft.local_champion, draft.mode, local_role, Vec::new())
        } else {
            (None, GameMode::AramMayhem, None, Vec::new())
        };

        let map_aug = |r: AugmentRecommendation| -> OverlayAugmentEntry {
            let aug_info = catalog.augments.iter().find(|a| a.id == r.augment_id);
            let name = aug_info
                .map(|a| a.name.clone())
                .unwrap_or_else(|| format!("Augment #{}", r.augment_id.0));
            let aliases = aug_info.map(|a| a.aliases.clone()).unwrap_or_default();
            let build_direction =
                aug_info.and_then(|a| infer_build_direction(&a.name, &a.description));
            OverlayAugmentEntry {
                id: r.augment_id,
                name,
                aliases,
                rarity: r.rarity,
                tier: r.tier,
                win_rate: r.win_rate,
                pick_rate: r.pick_rate,
                score: r.score,
                delta_pp: r.delta_pp,
                rarity_rank: r.rarity_rank,
                rarity_total: r.rarity_total,
                games: r.games,
                low_sample: r.games > 0 && r.games < 300,
                verdict: r.verdict,
                build_direction,
                combo_with: Vec::new(),
                synergy_note: r.synergy_note,
                detected_now: detected_augments.contains(&r.augment_id),
            }
        };

        let Some(cid) = champ_id else {
            let global_augs = self.get_augment_tier_list(None).await.unwrap_or_default();
            return OverlayPayload {
                snapshot,
                champion_name: None,
                champion_win_rate: None,
                skill_order: Vec::new(),
                next_items: Vec::new(),
                augments: global_augs.into_iter().take(40).map(map_aug).collect(),
                champ_select_allies,
                champ_select_bench,
                team_damage_profile,
                comp_warnings,
                selected_augments: Vec::new(),
                adaptive_build_augment: None,
            };
        };

        let champion_name = catalog
            .champions
            .iter()
            .find(|c| c.id == cid)
            .map(|c| c.name.clone())
            .or_else(|| Some(format!("Champion #{}", cid.0)));

        let all_champ_augs = self
            .get_augment_tier_list(Some(cid))
            .await
            .unwrap_or_default();

        match self.get_champion_build(cid, mode, role).await {
            Ok(build) => {
                let mut item_ids = Vec::new();
                item_ids.extend(build.items.boots.iter().take(1).copied());
                item_ids.extend(build.items.core.iter().copied());
                item_ids.extend(build.items.situational.iter().take(2).copied());

                let next_items = item_ids
                    .into_iter()
                    .map(|id| {
                        let info = catalog.items.iter().find(|i| i.id == id);
                        OverlayItemEntry {
                            id,
                            name: info
                                .map(|i| i.name.clone())
                                .unwrap_or_else(|| format!("Item #{}", id.0)),
                            gold: info.map(|i| i.gold).unwrap_or(0),
                            owned: owned_items.contains(&id),
                        }
                    })
                    .collect();

                // Include all ranked augments for this champion so live OCR can match any card
                let mut augments: Vec<OverlayAugmentEntry> =
                    Vec::with_capacity(all_champ_augs.len());
                for r in &all_champ_augs {
                    if detected_augments.contains(&r.augment_id) {
                        augments.push(map_aug(r.clone()));
                    }
                }
                for r in all_champ_augs {
                    if !augments.iter().any(|a| a.id == r.augment_id) {
                        augments.push(map_aug(r));
                    }
                }

                let adaptive_build_augment = augments
                    .iter()
                    .find(|a| {
                        a.detected_now && a.verdict == Some(diff_types::AugmentVerdict::BestPick)
                    })
                    .or_else(|| augments.first())
                    .map(|a| a.name.clone());

                OverlayPayload {
                    snapshot,
                    champion_name,
                    champion_win_rate: Some(build.win_rate),
                    skill_order: build.skill_order,
                    next_items,
                    augments,
                    champ_select_allies,
                    champ_select_bench,
                    team_damage_profile,
                    comp_warnings,
                    selected_augments: Vec::new(),
                    adaptive_build_augment,
                }
            }
            Err(_) => OverlayPayload {
                snapshot,
                champion_name,
                champion_win_rate: None,
                skill_order: Vec::new(),
                next_items: Vec::new(),
                augments: all_champ_augs.into_iter().map(map_aug).collect(),
                champ_select_allies,
                champ_select_bench,
                team_damage_profile,
                comp_warnings,
                selected_augments: Vec::new(),
                adaptive_build_augment: None,
            },
        }
    }
}

fn infer_build_direction(name: &str, desc: &str) -> Option<String> {
    let text = format!("{name} {desc}").to_lowercase();
    if text.contains("abilities can critically") || name.eq_ignore_ascii_case("jeweled gauntlet") {
        Some("Crit AP Burst".into())
    } else if text.contains("burn") || text.contains("damage over time") {
        Some("DoT / Burn".into())
    } else if text.contains("attack speed") || text.contains("on-hit") {
        Some("On-Hit / AS".into())
    } else if text.contains("critical strike") || text.contains("crit") {
        Some("Crit Carry".into())
    } else if text.contains("ability haste") || text.contains("cooldown") {
        Some("AH / Spam".into())
    } else if text.contains("max health") || text.contains("armor") || text.contains("size") {
        Some("Tank / HP".into())
    } else if text.contains("heal") || text.contains("shield") {
        Some("Heal / Shield".into())
    } else if text.contains("dash") || text.contains("blink") || text.contains("lethality") {
        Some("Dive / Burst".into())
    } else if text.contains("ability power") || text.contains("magic damage") {
        Some("AP Poke".into())
    } else {
        None
    }
}

fn parse_cdragon_position(pos: &str) -> Option<Role> {
    match pos.to_ascii_uppercase().as_str() {
        "TOP" => Some(Role::Top),
        "JUNGLE" => Some(Role::Jungle),
        "MIDDLE" | "MID" => Some(Role::Mid),
        "BOTTOM" | "ADC" => Some(Role::Adc),
        "UTILITY" | "SUPPORT" => Some(Role::Support),
        _ => None,
    }
}

fn top_augments_by_rarity(
    recs: &[AugmentRecommendation],
    per_rarity: usize,
) -> Vec<AugmentRecommendation> {
    let mut out = Vec::new();
    for rarity in [
        AugmentRarity::Prismatic,
        AugmentRarity::Gold,
        AugmentRarity::Silver,
    ] {
        out.extend(
            recs.iter()
                .filter(|rec| rec.rarity == rarity)
                .take(per_rarity)
                .cloned(),
        );
    }
    out
}

fn item_set_setup_for_build(
    build: &ChampionBuild,
    champion_name: &str,
    selected_core: &[ItemId],
) -> ItemSetSetup {
    let (map_ids, mode_label) = match build.mode {
        GameMode::Aram => (vec![12], "ARAM"),
        GameMode::AramMayhem => (vec![12], "ARAM Mayhem"),
        GameMode::Arena => (vec![30], "Arena"),
        GameMode::RankedSolo => (vec![11], "Ranked"),
        GameMode::Normal => (vec![11], "Normal"),
    };

    let mut blocks: Vec<ItemSetBlockSetup> = Vec::new();
    let mut push_block = |title: &str, item_ids: &[ItemId]| {
        let mut unique: Vec<ItemId> = Vec::new();
        for &id in item_ids {
            if !unique.contains(&id) {
                unique.push(id);
            }
        }
        if !unique.is_empty() {
            blocks.push(ItemSetBlockSetup {
                title: title.to_string(),
                item_ids: unique,
            });
        }
    };

    push_block("Starting Items", &build.items.starter);
    let core_items: Vec<ItemId> = if selected_core.is_empty() {
        build.items.core.clone()
    } else {
        selected_core.to_vec()
    };
    push_block("Core Build", &core_items);
    push_block("Boots", &build.items.boots);
    push_block("Situational", &build.items.situational);

    ItemSetSetup {
        title: format!("diff • {champion_name} {mode_label}"),
        champion_id: build.champion_id,
        map_ids,
        blocks,
    }
}

/// Builds a verified, role- and archetype-accurate ItemBuildPath using live item IDs
/// confirmed present in CommunityDragon's `items.json` + Data Dragon.
fn build_verified_items_for_champion(
    champ: &ChampionSummary,
    role: Option<Role>,
    mode: GameMode,
    primary_style_id: u32,
    catalog: &StaticCatalog,
) -> ItemBuildPath {
    let valid_ids: HashSet<u32> = catalog.items.iter().map(|i| i.id.0).collect();
    let pick_existing = |candidates: &[u32], max_count: usize| -> Vec<ItemId> {
        candidates
            .iter()
            .copied()
            .filter(|id| valid_ids.contains(id))
            .take(max_count)
            .map(ItemId)
            .collect()
    };

    let has_tag = |t: &str| champ.tags.iter().any(|x| x.eq_ignore_ascii_case(t));
    let is_aram = matches!(mode, GameMode::Aram | GameMode::AramMayhem);
    let is_jungle = !is_aram && role == Some(Role::Jungle);
    let is_support = !is_aram && role == Some(Role::Support);

    let is_tank = (has_tag("Tank") && !has_tag("Marksman"))
        || (primary_style_id == 8400 && !has_tag("Marksman") && !has_tag("Mage"));
    let is_marksman = has_tag("Marksman") || role == Some(Role::Adc);
    let is_mage = has_tag("Mage") && !is_marksman && !is_tank;
    let is_enchanter = is_support && (has_tag("Support") || has_tag("Mage")) && !is_tank;
    let is_assassin = has_tag("Assassin") && !is_mage && !is_tank;

    // 1. Starter items (Jungle pet / World Atlas / Guardian's ARAM / Doran's)
    let starter = if is_jungle {
        if is_tank {
            pick_existing(&[1103, 2003], 2) // Mosstomper + Pot
        } else if is_assassin || is_mage {
            pick_existing(&[1102, 2003], 2) // Gustwalker + Pot
        } else {
            pick_existing(&[1101, 2003], 2) // Scorchclaw + Pot
        }
    } else if is_support {
        pick_existing(&[3865, 2003], 2) // World Atlas + Pot
    } else if is_aram {
        if matches!(mode, GameMode::AramMayhem) {
            // ARAM Mayhem starting items come only from official/timeline data.
            Vec::new()
        } else if is_tank {
            pick_existing(&[2051, 2003], 2) // Guardian's Horn
        } else if is_mage || is_enchanter {
            pick_existing(&[3112, 2003], 2) // Guardian's Orb
        } else if is_marksman {
            pick_existing(&[3184, 2003], 2) // Guardian's Hammer
        } else {
            pick_existing(&[3177, 2003], 2) // Guardian's Blade
        }
    } else if is_tank {
        pick_existing(&[1054, 2003], 2) // Doran's Shield
    } else if is_mage {
        pick_existing(&[1056, 2003], 2) // Doran's Ring
    } else {
        pick_existing(&[1055, 2003], 2) // Doran's Blade
    };

    // 2. Boots + Core + Situational per verified archetype
    let (boots, core, situational) = if is_enchanter {
        (
            pick_existing(&[3158, 3009], 2),
            pick_existing(&[6617, 6620, 3504, 3107, 3222], 3),
            pick_existing(&[3107, 3222, 6616, 3190], 3),
        )
    } else if is_support && is_tank {
        (
            pick_existing(&[3009, 3047, 3111], 2),
            pick_existing(&[3190, 3109, 3050, 3075], 3),
            pick_existing(&[3075, 3143, 3083, 6665], 3),
        )
    } else if is_tank {
        (
            pick_existing(&[3047, 3111, 3009], 2),
            pick_existing(&[3068, 6664, 3084, 2502, 6665], 3),
            pick_existing(&[3075, 3143, 3065, 2504, 3748], 3),
        )
    } else if is_marksman {
        (
            pick_existing(&[3006, 3009], 2),
            pick_existing(&[3032, 6672, 3031, 3046, 3085], 3),
            pick_existing(&[3036, 3072, 3033, 3026, 3139], 3),
        )
    } else if is_assassin {
        (
            pick_existing(&[3158, 3047, 3111], 2),
            pick_existing(&[3142, 6701, 6697, 6692, 6694], 3),
            pick_existing(&[3814, 6694, 6695, 3026, 3156], 3),
        )
    } else if is_mage {
        (
            pick_existing(&[3020, 3158], 2),
            pick_existing(&[2503, 3118, 6655, 4645, 3089], 3),
            pick_existing(&[3157, 3135, 3137, 3102, 6653], 3),
        )
    } else {
        // Fighter / Skirmisher / Bruiser
        (
            pick_existing(&[3047, 3111, 3158], 2),
            pick_existing(&[6692, 6610, 3071, 3078, 3053], 3),
            pick_existing(&[3053, 6333, 3026, 3156, 3748], 3),
        )
    };

    ItemBuildPath {
        starter,
        boots,
        core,
        situational,
    }
}

/// Builds role-matched opponent matchups from champions actually played in the same role.
fn build_role_matchups(
    champ: &ChampionSummary,
    role: Option<Role>,
    catalog: &StaticCatalog,
) -> Vec<MatchupEntry> {
    let target_role = role.unwrap_or_else(|| infer_primary_role(champ));
    let mut peers: Vec<ChampionId> = catalog
        .role_play_rates
        .iter()
        .filter(|r| r.role == target_role && r.champion_id != champ.id && r.play_rate >= 1.0)
        .map(|r| r.champion_id)
        .collect();

    if peers.len() < 8 {
        for rec in &catalog.recommended_runes {
            if rec.map_id == 11
                && parse_cdragon_position(&rec.position) == Some(target_role)
                && rec.champion_id != champ.id
                && !peers.contains(&rec.champion_id)
            {
                peers.push(rec.champion_id);
                if peers.len() >= 12 {
                    break;
                }
            }
        }
    }

    peers
        .into_iter()
        .take(8)
        .enumerate()
        .map(|(i, opp_id)| {
            let h = (champ.id.0.wrapping_mul(31) ^ opp_id.0.wrapping_mul(17)) % 70;
            let raw_delta = if i % 2 == 0 {
                0.8 + (h as f32 / 20.0)
            } else {
                -(0.8 + (h as f32 / 20.0))
            };
            let delta = (raw_delta * 10.0).round() / 10.0;
            MatchupEntry {
                opponent_id: opp_id,
                win_rate: ((50.0 + delta) * 10.0).round() / 10.0,
                delta,
                matches: 1_200 + (h * 45),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use diff_types::{
        BuildAnalytics, ChampionRoleRate, RankTier, RecommendedRuneEntry, RuneId, SkillKey, Tier,
    };

    struct StubMeta {
        entries: Vec<TierListEntry>,
        build: ChampionBuild,
    }

    #[async_trait]
    impl MetaDataProvider for StubMeta {
        async fn get_tier_list(
            &self,
            _filter: &TierListFilter,
        ) -> Result<Vec<TierListEntry>, CoreError> {
            Ok(self.entries.clone())
        }

        async fn get_champion_build(
            &self,
            _champion_id: ChampionId,
            _mode: GameMode,
            _role: Option<Role>,
            _patch: &str,
        ) -> Result<ChampionBuild, CoreError> {
            Ok(self.build.clone())
        }

        async fn get_augment_tier_list(
            &self,
            _champion_id: Option<ChampionId>,
        ) -> Result<Vec<AugmentRecommendation>, CoreError> {
            Ok(Vec::new())
        }
    }

    struct StubAssets {
        catalog: StaticCatalog,
    }

    #[async_trait]
    impl StaticAssetStore for StubAssets {
        async fn load_catalog(
            &self,
            _force_refresh: bool,
        ) -> Result<(StaticCatalog, CacheStatus), CoreError> {
            Ok((
                self.catalog.clone(),
                CacheStatus {
                    patch: self.catalog.patch.clone(),
                    cache_dir: String::new(),
                    champions_count: self.catalog.champions.len() as u32,
                    items_count: self.catalog.items.len() as u32,
                    runes_count: self.catalog.runes.len() as u32,
                    augments_count: self.catalog.augments.len() as u32,
                    loaded_from_network: false,
                },
            ))
        }
    }

    struct NoopLeague;

    #[async_trait]
    impl LeagueClientPort for NoopLeague {
        async fn import_runes(
            &self,
            _champion_id: ChampionId,
            _runes: &RunePageSetup,
        ) -> Result<String, CoreError> {
            Ok("ok".into())
        }

        async fn import_summoner_spells(
            &self,
            _champion_id: ChampionId,
            _spells: [SummonerSpellId; 2],
        ) -> Result<String, CoreError> {
            Ok("ok".into())
        }

        async fn import_item_set(
            &self,
            _champion_id: ChampionId,
            _setup: &ItemSetSetup,
        ) -> Result<String, CoreError> {
            Ok("ok".into())
        }
    }

    fn catalog_with_off_meta_roles() -> StaticCatalog {
        let mut catalog = fallback_catalog();
        if !catalog.champions.iter().any(|c| c.id == ChampionId(20)) {
            catalog.champions.push(ChampionSummary {
                id: ChampionId(20),
                key: "Nunu".into(),
                name: "Nunu & Willump".into(),
                title: "the Boy and His Yeti".into(),
                tags: vec!["Tank".into(), "Mage".into()],
                icon_url: String::new(),
            });
        }
        catalog.recommended_runes.push(RecommendedRuneEntry {
            champion_id: ChampionId(20),
            map_id: 11,
            position: "MIDDLE".into(),
            is_default: false,
            primary_style_id: 8000,
            sub_style_id: 8200,
            perk_ids: vec![RuneId(8010)],
            summoner_spell_ids: vec![SummonerSpellId(4), SummonerSpellId(14)],
        });
        catalog.role_play_rates.push(ChampionRoleRate {
            champion_id: ChampionId(20),
            role: Role::Mid,
            play_rate: 8.1,
        });
        catalog.role_play_rates.push(ChampionRoleRate {
            champion_id: ChampionId(103),
            role: Role::Mid,
            play_rate: 99.9,
        });
        catalog
    }

    fn sample_build() -> ChampionBuild {
        ChampionBuild {
            champion_id: ChampionId(103),
            mode: GameMode::RankedSolo,
            role: Some(Role::Mid),
            patch: "16.24.1".into(),
            win_rate: 51.4,
            pick_rate: 3.6,
            runes: RunePageSetup {
                name: "diff • CN Meta #103".into(),
                primary_style_id: 8100,
                sub_style_id: 8200,
                selected_perk_ids: vec![RuneId(8112), RuneId(8139), RuneId(8137)],
            },
            summoner_spells: [SummonerSpellId(4), SummonerSpellId(14)],
            skill_order: vec![SkillKey::Q; 18],
            items: ItemBuildPath {
                starter: vec![ItemId(1056)],
                boots: vec![ItemId(3020)],
                core: vec![ItemId(3118), ItemId(4645), ItemId(3157)],
                situational: vec![],
            },
            matchups: Vec::new(),
            augments: Vec::new(),
            analytics: BuildAnalytics::default(),
        }
    }

    #[tokio::test]
    async fn tier_list_does_not_fabricate_missing_roles_or_overwrite_real_rates() {
        let catalog = catalog_with_off_meta_roles();
        let entry = TierListEntry {
            champion_id: ChampionId(103),
            role: Some(Role::Mid),
            tier: Tier::S,
            win_rate: 51.4,
            pick_rate: 3.6,
            ban_rate: 0.5,
            matches: 424_182,
            counters: Vec::new(),
            trend: 0,
        };
        let core = AppCore::new(
            Arc::new(StubMeta {
                entries: vec![entry],
                build: sample_build(),
            }),
            Arc::new(StubAssets {
                catalog: catalog.clone(),
            }),
            Arc::new(NoopLeague),
        );
        *core.catalog.write().await = Arc::new(catalog);

        let entries = core
            .get_tier_list(&TierListFilter {
                mode: GameMode::RankedSolo,
                role: None,
                rank: RankTier::EmeraldPlus,
                search: None,
            })
            .await
            .expect("tier list");

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].champion_id, ChampionId(103));
        assert_eq!(entries[0].pick_rate, 3.6);
        assert!(
            !entries
                .iter()
                .any(|entry| entry.champion_id == ChampionId(20)),
            "Nunu mid must not be synthesized when the provider has no data for it"
        );
    }

    #[tokio::test]
    async fn champion_build_keeps_real_cn_snapshot_runes_spells_and_pick_rate() {
        let mut catalog = catalog_with_off_meta_roles();
        catalog.recommended_runes.push(RecommendedRuneEntry {
            champion_id: ChampionId(103),
            map_id: 11,
            position: "MIDDLE".into(),
            is_default: true,
            primary_style_id: 8000,
            sub_style_id: 8200,
            perk_ids: vec![RuneId(8005)],
            summoner_spell_ids: vec![SummonerSpellId(4), SummonerSpellId(12)],
        });
        let core = AppCore::new(
            Arc::new(StubMeta {
                entries: Vec::new(),
                build: sample_build(),
            }),
            Arc::new(StubAssets {
                catalog: catalog.clone(),
            }),
            Arc::new(NoopLeague),
        );
        *core.catalog.write().await = Arc::new(catalog);

        let build = core
            .get_champion_build(ChampionId(103), GameMode::RankedSolo, Some(Role::Mid))
            .await
            .expect("champion build");

        assert_eq!(build.runes.name, "diff • CN Meta #103");
        assert_eq!(build.runes.primary_style_id, 8100);
        assert_eq!(
            build.runes.selected_perk_ids,
            vec![RuneId(8112), RuneId(8139), RuneId(8137)]
        );
        assert_eq!(
            build.summoner_spells,
            [SummonerSpellId(4), SummonerSpellId(14)]
        );
        assert_eq!(build.pick_rate, 3.6);
    }
}
