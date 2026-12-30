//! League of Legends adapters:
//! - `lcu`: lockfile discovery, loopback HTTPS client, WAMP WebSocket watcher, rune & spell importer
//! - `replay`: LCU JSON fixture recorder & replayer for offline testing
//! - `live_client`: Live Client Data API polling (Stage 3)
//! - `MockLeagueAdapter` & `HybridLeagueClient`

pub mod error;
pub mod lcu;
pub mod live_client;
pub mod replay;

pub use error::LeagueError;
pub use lcu::{LcuClient, LcuHandle, LockfileInfo, resync_lcu_state, run_lcu_watcher};
pub use live_client::run_live_client_poller;
pub use replay::{FixtureStore, RecordedLcuFixture};

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use diff_core::{CoreError, EventBus, LeagueClientPort};
use diff_types::{
    AppEvent, AppPhase, AugmentId, ChampionId, DamageProfile, DraftRecommendation,
    DraftSessionPhase, DraftSlot, DraftState, GameMode, ItemId, ItemSetSetup, LiveGamePlayer,
    LiveGameState, MockScenario, Role, RunePageSetup, StateSnapshot, SummonerSpellId,
};
use tracing::info;

#[derive(Debug, Default)]
pub struct MockLeagueAdapter;

impl MockLeagueAdapter {
    pub fn new() -> Self {
        Self
    }

    pub fn apply_scenario(&self, scenario: MockScenario, bus: &EventBus) -> StateSnapshot {
        match scenario {
            MockScenario::Disconnected => {
                let snap = bus.update_state(|s| {
                    s.phase = AppPhase::Disconnected;
                    s.draft = None;
                    s.live_game = None;
                });
                bus.publish(AppEvent::ClientConnectionChanged { connected: false });
                bus.publish(AppEvent::PhaseChanged {
                    phase: AppPhase::Disconnected,
                });
                snap
            }
            MockScenario::RankedChampSelect => {
                let draft = DraftState {
                    mode: GameMode::RankedSolo,
                    allies: vec![
                        slot(0, Some(266), Some(Role::Top), false, true),
                        slot(1, Some(234), Some(Role::Jungle), false, true),
                        slot(2, Some(103), Some(Role::Mid), true, true),
                        slot(3, Some(222), Some(Role::Adc), false, false),
                        slot(4, Some(412), Some(Role::Support), false, false),
                    ],
                    enemies: vec![
                        slot(5, Some(122), Some(Role::Top), false, true),
                        slot(6, Some(64), Some(Role::Jungle), false, true),
                        slot(7, Some(517), Some(Role::Mid), false, true),
                        slot(8, Some(145), Some(Role::Adc), false, false),
                        slot(9, Some(111), Some(Role::Support), false, false),
                    ],
                    ally_bans: vec![ChampionId(238), ChampionId(51)],
                    enemy_bans: vec![ChampionId(61), ChampionId(157)],
                    bench_champions: vec![],
                    local_champion: Some(ChampionId(103)),
                    win_probability: Some(53.4),
                    ally_damage: Some(DamageProfile {
                        physical_pct: 58.0,
                        magic_pct: 36.0,
                        true_pct: 6.0,
                    }),
                    recommendations: vec![
                        DraftRecommendation {
                            champion_id: ChampionId(103),
                            score: 94.2,
                            predicted_win_rate: 54.2,
                            in_champion_pool: true,
                            reasons: vec![
                                "Strong lane counter into Sylas (+2.1% delta)".into(),
                                "Balances AD-heavy topside (Aatrox + Viego)".into(),
                            ],
                        },
                        DraftRecommendation {
                            champion_id: ChampionId(61),
                            score: 89.6,
                            predicted_win_rate: 52.8,
                            in_champion_pool: false,
                            reasons: vec!["High teamfight synergy with Viego & Thresh".into()],
                        },
                    ],
                    session_phase: DraftSessionPhase::Finalization,
                    local_action_id: None,
                    local_action_type: None,
                    local_action_in_progress: false,
                    phase_time_left_ms: Some(32_000),
                };
                let snap = bus.update_state(|s| {
                    s.phase = AppPhase::ChampSelect;
                    s.draft = Some(draft.clone());
                    s.live_game = None;
                });
                bus.publish(AppEvent::ClientConnectionChanged { connected: true });
                bus.publish(AppEvent::PhaseChanged {
                    phase: AppPhase::ChampSelect,
                });
                bus.publish(AppEvent::DraftUpdated(draft));
                snap
            }
            MockScenario::AramMayhemChampSelect => {
                let draft = DraftState {
                    mode: GameMode::AramMayhem,
                    allies: vec![
                        slot(0, Some(222), None, true, true),
                        slot(1, Some(103), None, false, true),
                        slot(2, Some(111), None, false, true),
                        slot(3, Some(266), None, false, true),
                        slot(4, Some(99), None, false, true),
                    ],
                    enemies: vec![],
                    ally_bans: vec![],
                    enemy_bans: vec![],
                    bench_champions: vec![
                        ChampionId(10),
                        ChampionId(51),
                        ChampionId(61),
                        ChampionId(122),
                        ChampionId(412),
                    ],
                    local_champion: Some(ChampionId(222)),
                    win_probability: Some(56.1),
                    ally_damage: Some(DamageProfile {
                        physical_pct: 48.0,
                        magic_pct: 47.0,
                        true_pct: 5.0,
                    }),
                    recommendations: vec![],
                    session_phase: DraftSessionPhase::Finalization,
                    local_action_id: None,
                    local_action_type: None,
                    local_action_in_progress: false,
                    phase_time_left_ms: Some(45_000),
                };
                let snap = bus.update_state(|s| {
                    s.phase = AppPhase::ChampSelect;
                    s.draft = Some(draft.clone());
                    s.live_game = None;
                });
                bus.publish(AppEvent::ClientConnectionChanged { connected: true });
                bus.publish(AppEvent::PhaseChanged {
                    phase: AppPhase::ChampSelect,
                });
                bus.publish(AppEvent::DraftUpdated(draft));
                snap
            }
            MockScenario::AramMayhemInGame => {
                let live = LiveGameState {
                    champion_id: ChampionId(222),
                    mode: GameMode::AramMayhem,
                    game_time_secs: 425.0,
                    level: 11,
                    current_items: vec![ItemId(6672), ItemId(3006)],
                    local_role: None,
                    players: vec![
                        LiveGamePlayer {
                            champion_id: ChampionId(222),
                            champion_name: "Jinx".into(),
                            is_ally: true,
                            is_local_player: true,
                            assigned_role: None,
                            level: 11,
                            items: vec![ItemId(6672), ItemId(3006)],
                            kills: 6,
                            deaths: 2,
                            assists: 9,
                            creep_score: 48,
                        },
                        LiveGamePlayer {
                            champion_id: ChampionId(103),
                            champion_name: "Ahri".into(),
                            is_ally: true,
                            is_local_player: false,
                            assigned_role: None,
                            level: 11,
                            items: vec![],
                            kills: 4,
                            deaths: 3,
                            assists: 8,
                            creep_score: 36,
                        },
                        LiveGamePlayer {
                            champion_id: ChampionId(517),
                            champion_name: "Sylas".into(),
                            is_ally: false,
                            is_local_player: false,
                            assigned_role: None,
                            level: 11,
                            items: vec![],
                            kills: 5,
                            deaths: 4,
                            assists: 5,
                            creep_score: 41,
                        },
                    ],
                };
                let snap = bus.update_state(|s| {
                    s.phase = AppPhase::InGame;
                    s.draft = None;
                    s.live_game = Some(live.clone());
                });
                bus.publish(AppEvent::ClientConnectionChanged { connected: true });
                bus.publish(AppEvent::PhaseChanged {
                    phase: AppPhase::InGame,
                });
                bus.publish(AppEvent::LiveGameTick(live));
                bus.publish(AppEvent::AugmentOptionsDetected {
                    options: vec![AugmentId(9003), AugmentId(9001), AugmentId(9004)],
                });
                snap
            }
        }
    }
}

fn slot(
    cell_id: u32,
    champion_id: Option<u32>,
    assigned_role: Option<Role>,
    is_local_player: bool,
    completed: bool,
) -> DraftSlot {
    DraftSlot {
        cell_id,
        champion_id: champion_id.map(ChampionId),
        assigned_role,
        is_local_player,
        completed,
        is_acting: false,
        is_hovering: champion_id.is_some() && !completed,
    }
}

#[async_trait]
impl LeagueClientPort for MockLeagueAdapter {
    async fn import_runes(
        &self,
        champion_id: ChampionId,
        runes: &RunePageSetup,
    ) -> Result<String, CoreError> {
        info!(
            champion_id = champion_id.0,
            page = %runes.name,
            "Mock LCU: imported rune page"
        );
        Ok(format!(
            "Imported \"{}\" into League Client (Mock Mode)",
            runes.name
        ))
    }

    async fn import_summoner_spells(
        &self,
        champion_id: ChampionId,
        spells: [SummonerSpellId; 2],
    ) -> Result<String, CoreError> {
        info!(
            champion_id = champion_id.0,
            spell1 = spells[0].0,
            spell2 = spells[1].0,
            "Mock LCU: imported summoner spells"
        );
        Ok("Updated Summoner Spells (Mock Mode)".into())
    }

    async fn import_item_set(
        &self,
        champion_id: ChampionId,
        setup: &ItemSetSetup,
    ) -> Result<String, CoreError> {
        info!(
            champion_id = champion_id.0,
            title = %setup.title,
            blocks = setup.blocks.len(),
            "Mock LCU: imported item set"
        );
        Ok(format!("Imported \"{}\" item set (Mock Mode)", setup.title))
    }

    async fn champ_select_action(
        &self,
        action_id: i64,
        champion_id: ChampionId,
        complete: bool,
    ) -> Result<String, CoreError> {
        info!(
            action_id,
            champion_id = champion_id.0,
            complete,
            "Mock LCU: champ select action"
        );
        Ok(if complete {
            "Confirmed selection in Champ Select (Mock Mode)".into()
        } else {
            "Hovered selection in Champ Select (Mock Mode)".into()
        })
    }

    async fn bench_swap(&self, champion_id: ChampionId) -> Result<String, CoreError> {
        info!(champion_id = champion_id.0, "Mock LCU: bench swap");
        Ok("Swapped with bench champion (Mock Mode)".into())
    }
}

/// Routes LCU actions to the real League Client when connected, or to MockLeagueAdapter when Mock Mode is active.
pub struct HybridLeagueClient {
    lcu: LcuHandle,
    mock: Arc<MockLeagueAdapter>,
    mock_mode: AtomicBool,
}

impl HybridLeagueClient {
    pub fn new(lcu: LcuHandle, mock: Arc<MockLeagueAdapter>, initial_mock_mode: bool) -> Self {
        Self {
            lcu,
            mock,
            mock_mode: AtomicBool::new(initial_mock_mode),
        }
    }

    pub fn set_mock_mode(&self, enabled: bool) {
        self.mock_mode.store(enabled, Ordering::Relaxed);
    }
}

#[async_trait]
impl LeagueClientPort for HybridLeagueClient {
    async fn import_runes(
        &self,
        champion_id: ChampionId,
        runes: &RunePageSetup,
    ) -> Result<String, CoreError> {
        if !self.mock_mode.load(Ordering::Relaxed) {
            if let Some(client) = self.lcu.client().await {
                return client
                    .import_rune_page(runes)
                    .await
                    .map_err(|e| CoreError::Provider(e.to_string()));
            }
            return Err(CoreError::Provider(
                "League Client is not running (lockfile not found). Enable Mock Mode or start LoL."
                    .into(),
            ));
        }

        // Even in mock mode, if a real client is running, prefer mock response for safety
        self.mock.import_runes(champion_id, runes).await
    }

    async fn import_summoner_spells(
        &self,
        champion_id: ChampionId,
        spells: [SummonerSpellId; 2],
    ) -> Result<String, CoreError> {
        if !self.mock_mode.load(Ordering::Relaxed) {
            if let Some(client) = self.lcu.client().await {
                return client
                    .import_summoner_spells(spells)
                    .await
                    .map_err(|e| CoreError::Provider(e.to_string()));
            }
            return Err(CoreError::Provider(
                "League Client is not running (lockfile not found). Enable Mock Mode or start LoL."
                    .into(),
            ));
        }

        self.mock.import_summoner_spells(champion_id, spells).await
    }

    async fn import_item_set(
        &self,
        champion_id: ChampionId,
        setup: &ItemSetSetup,
    ) -> Result<String, CoreError> {
        if !self.mock_mode.load(Ordering::Relaxed) {
            if let Some(client) = self.lcu.client().await {
                return client
                    .import_item_set(setup)
                    .await
                    .map_err(|e| CoreError::Provider(e.to_string()));
            }
            return Err(CoreError::Provider(
                "League Client is not running (lockfile not found). Enable Mock Mode or start LoL."
                    .into(),
            ));
        }

        self.mock.import_item_set(champion_id, setup).await
    }

    async fn champ_select_action(
        &self,
        action_id: i64,
        champion_id: ChampionId,
        complete: bool,
    ) -> Result<String, CoreError> {
        if !self.mock_mode.load(Ordering::Relaxed) {
            if let Some(client) = self.lcu.client().await {
                return client
                    .champ_select_action(action_id, champion_id, complete)
                    .await
                    .map_err(|e| CoreError::Provider(e.to_string()));
            }
            return Err(CoreError::Provider(
                "League Client is not running (lockfile not found). Enable Mock Mode or start LoL."
                    .into(),
            ));
        }

        self.mock
            .champ_select_action(action_id, champion_id, complete)
            .await
    }

    async fn bench_swap(&self, champion_id: ChampionId) -> Result<String, CoreError> {
        if !self.mock_mode.load(Ordering::Relaxed) {
            if let Some(client) = self.lcu.client().await {
                return client
                    .bench_swap(champion_id)
                    .await
                    .map_err(|e| CoreError::Provider(e.to_string()));
            }
            return Err(CoreError::Provider(
                "League Client is not running (lockfile not found). Enable Mock Mode or start LoL."
                    .into(),
            ));
        }

        self.mock.bench_swap(champion_id).await
    }
}
