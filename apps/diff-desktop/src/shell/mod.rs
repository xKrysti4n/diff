mod actions;
mod input;
mod lifecycle;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use diff_graphics::{
    RuneterraRegion, SceneCache, SharedImageCache, build_region_valley_image,
    current_local_hour_and_next_tick_ms,
};
use diff_types::{
    AppPhase, CacheStatus, ChampionBuild, ChampionId, DraftSessionPhase, DraftState,
    FixtureSummary, GameMode, ItemId, LcuStatus, MockScenario, Role, RuneId, StateSnapshot,
    TierListEntry, UserConfig,
};
use diff_ui::{
    ACCENT_GOLD, FONT_SANS, PATYNA_ACCENT, PATYNA_BASE, PATYNA_TEXT_PRIMARY, SURFACE_0,
    TEXT_PRIMARY, c,
};
use gpui::prelude::*;
use gpui::{
    Context, Entity, FocusHandle, MouseButton, RenderImage, ScrollHandle, ScrollStrategy,
    Subscription, UniformListScrollHandle, Window, div, point, px,
};
use gpui_component::input::{InputEvent, InputState};
use tracing::info;

use crate::data::{
    AppUpdateState, CatalogIndex, ChampionSelectedEvent, DesktopBackend, ServiceConnectionState,
    TierListModel, ViewStyle,
};
use crate::models::{
    ActiveDialog, AppTab, AugmentsModel, ChampionTab, DraftPhaseTab, FeedbackDraft, MatchupSort,
    NavHistory, PaletteItem, PaletteMode, SettingsSection, build_palette_items, create_empty_draft,
};
use crate::tray::TrayHandle;
use crate::views::builds::model::{BuildHistorySnapshot, BuildRankFilter};
use crate::views::tierlist::landscape::{PatynaBackdropView, pinned_motion_secs_from_env};

pub struct DiffDesktopShell {
    pub(crate) backend: Arc<dyn DesktopBackend>,
    pub(crate) rt: tokio::runtime::Handle,
    pub(crate) image_cache: Arc<SharedImageCache>,
    pub(crate) tray: TrayHandle,
    pub(crate) raw_hwnd: isize,
    pub(crate) service_conn_state: ServiceConnectionState,
    pub(crate) catalog: CatalogIndex,
    pub(crate) config: UserConfig,
    pub(crate) cache_status: Option<CacheStatus>,
    pub(crate) lcu_status: Option<LcuStatus>,
    pub(crate) fixtures: Vec<FixtureSummary>,
    pub(crate) snapshot: StateSnapshot,
    pub(crate) update_state: AppUpdateState,
    pub(crate) mock_scenario: MockScenario,
    pub(crate) overlay_running: bool,
    pub(crate) overlay_click_through: bool,

    // Navigation & global chrome
    pub(crate) nav: NavHistory,
    pub(crate) mode: GameMode,
    pub(crate) scene: SceneCache,
    pub(crate) patyna_backdrop: Entity<PatynaBackdropView>,
    pub(crate) last_patyna_tab_active: bool,
    pub(crate) region_valleys: HashMap<RuneterraRegion, (Arc<RenderImage>, Arc<RenderImage>)>,
    pub(crate) region_valley_order: Vec<RuneterraRegion>,
    pub(crate) pending_gpu_drops: Vec<Arc<RenderImage>>,
    pub(crate) last_width: f32,
    pub(crate) last_height: f32,
    pub(crate) root_focus: FocusHandle,
    pub(crate) toast: Option<String>,
    pub(crate) toast_seq: u64,

    // Stage 1: Tier List state
    pub(crate) tl_model: TierListModel,
    pub(crate) tl_search_input: Entity<InputState>,
    pub(crate) tl_table_scroll: UniformListScrollHandle,
    pub(crate) tl_board_scroll: ScrollHandle,
    pub(crate) tl_hovered_role_col: Option<usize>,

    // Stage 2.1: Champion state
    pub(crate) champ_build: Option<ChampionBuild>,
    pub(crate) champ_loading: bool,
    pub(crate) champ_req_seq: u64,
    pub(crate) champ_tab: ChampionTab,
    pub(crate) champ_selected_core_idx: usize,
    pub(crate) champ_custom_perks: Option<Vec<RuneId>>,
    pub(crate) champ_hovered_item: Option<ItemId>,
    pub(crate) champ_matchup_sort: MatchupSort,
    pub(crate) champ_matchup_search: String,
    pub(crate) champ_matchup_input: Entity<InputState>,
    pub(crate) champ_scroll: ScrollHandle,
    pub(crate) champ_importing_runes: bool,
    pub(crate) champ_synced_runes: bool,
    pub(crate) champ_importing_build: bool,
    pub(crate) champ_imported_build: bool,
    pub(crate) champ_importing_spells: bool,
    pub(crate) champ_mode_menu_open: bool,
    pub(crate) champ_min_rank: BuildRankFilter,
    pub(crate) champ_rank_menu_open: bool,
    pub(crate) champ_opponent_menu_open: bool,
    pub(crate) champ_opponent_search: String,
    pub(crate) champ_opponent_input: Entity<InputState>,
    pub(crate) champ_selected_opponent: Option<ChampionId>,
    pub(crate) champ_selected_spell_idx: usize,
    pub(crate) champ_swap_spells_df: bool,
    pub(crate) champ_custom_route: [Option<ItemId>; 6],
    pub(crate) champ_saved_routes: HashMap<(Option<ChampionId>, usize), [Option<ItemId>; 6]>,
    pub(crate) champ_sets_list_open: bool,
    pub(crate) champ_preview_slot: Option<(usize, ItemId)>,
    pub(crate) champ_skill_popup_hovered: bool,
    pub(crate) champ_skill_popup_pinned: bool,
    pub(crate) champ_skill_hovered_level: Option<usize>,
    pub(crate) champ_comparing_original: bool,
    pub(crate) champ_compare_space_held: bool,
    pub(crate) champ_undo_stack: Vec<BuildHistorySnapshot>,
    pub(crate) champ_redo_stack: Vec<BuildHistorySnapshot>,

    // Stage 2.2: Draft state
    pub(crate) draft: DraftState,
    pub(crate) draft_analyzed: Option<DraftState>,
    pub(crate) draft_seeded: bool,
    pub(crate) draft_phase_tab: DraftPhaseTab,
    pub(crate) draft_setup_tab: crate::models::DraftSetupTab,
    pub(crate) draft_sort: crate::models::DraftSort,
    pub(crate) draft_matchup_key: Option<(GameMode, Role, ChampionId)>,
    pub(crate) draft_matchups: Vec<diff_types::MatchupEntry>,
    pub(crate) draft_pool_only: bool,
    pub(crate) draft_local_role: Role,
    pub(crate) draft_active_role: Role,
    pub(crate) draft_selected_champ: Option<ChampionId>,
    pub(crate) draft_ally_selected_champ: Option<ChampionId>,
    pub(crate) draft_selected_ban: Option<ChampionId>,
    pub(crate) draft_tier_entries: Vec<TierListEntry>,
    pub(crate) draft_build: Option<ChampionBuild>,
    pub(crate) draft_build_loading: bool,
    pub(crate) draft_local_build_champ: Option<ChampionId>,
    pub(crate) draft_search: String,
    pub(crate) draft_search_input: Entity<InputState>,
    pub(crate) draft_scroll: ScrollHandle,
    pub(crate) draft_sheet_syncing: bool,
    pub(crate) draft_sheet_synced: bool,
    pub(crate) draft_analyze_seq: u64,
    pub(crate) draft_tier_seq: u64,
    pub(crate) draft_build_seq: u64,
    pub(crate) draft_tier_loaded_key: Option<(GameMode, Option<Role>)>,
    pub(crate) draft_in_game: bool,
    pub(crate) draft_live_session_active: bool,
    pub(crate) draft_last_session_phase: DraftSessionPhase,
    pub(crate) draft_last_local_locked: bool,
    pub(crate) draft_last_live_local_champ: Option<ChampionId>,
    pub(crate) draft_last_analysis_sig: Option<u64>,
    pub(crate) draft_action_pending: bool,
    pub(crate) draft_live_roster_backup: Option<DraftState>,

    // Stage 2.3: Augments state
    pub(crate) augments: AugmentsModel,
    pub(crate) augments_search_input: Entity<InputState>,
    pub(crate) augments_scroll: ScrollHandle,

    // Stage 2.4: Settings state
    pub(crate) settings_section: SettingsSection,
    pub(crate) settings_fixture_input: Entity<InputState>,
    pub(crate) settings_meta_url_input: Entity<InputState>,
    pub(crate) settings_webhook_input: Entity<InputState>,
    pub(crate) settings_scroll: ScrollHandle,
    pub(crate) settings_refreshing: bool,
    pub(crate) settings_recording: bool,

    // Stage 2.5: Global overlays (Command Palette, Dialogs, Feedback)
    pub(crate) palette_mode: Option<PaletteMode>,
    pub(crate) palette_query: String,
    pub(crate) palette_active_idx: usize,
    pub(crate) palette_input: Entity<InputState>,
    pub(crate) active_dialog: Option<ActiveDialog>,
    pub(crate) feedback: FeedbackDraft,
    pub(crate) feedback_author_input: Entity<InputState>,
    pub(crate) feedback_msg_input: Entity<InputState>,

    // Diagnostics & lifecycle
    pub(crate) on_champion_selected: Option<Arc<dyn Fn(ChampionSelectedEvent) + Send + Sync>>,
    pub(crate) started_at: Instant,
    pub(crate) logged_first_ready: bool,
    _subscriptions: Vec<Subscription>,
}

pub struct ShellLaunchOptions {
    pub initial_tab: AppTab,
    pub initial_view: ViewStyle,
    pub initial_champion: Option<ChampionId>,
    pub on_champion_selected: Option<Arc<dyn Fn(ChampionSelectedEvent) + Send + Sync>>,
}

impl DiffDesktopShell {
    pub fn new(
        backend: Arc<dyn DesktopBackend>,
        rt: tokio::runtime::Handle,
        image_cache: Arc<SharedImageCache>,
        launch: ShellLaunchOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::with_startup(backend, rt, image_cache, launch, window, cx, true)
    }

    // The standalone draft preview supplies its own fixtures and never starts a tray or session.
    pub(crate) fn with_startup(
        backend: Arc<dyn DesktopBackend>,
        rt: tokio::runtime::Handle,
        image_cache: Arc<SharedImageCache>,
        launch: ShellLaunchOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
        bootstrap: bool,
    ) -> Self {
        let ShellLaunchOptions {
            initial_tab,
            initial_view,
            initial_champion,
            on_champion_selected,
        } = launch;
        let root_focus = cx.focus_handle();
        let tl_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search champion"));
        let champ_matchup_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filter opponent..."));
        let champ_opponent_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Find opponent"));
        let draft_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filter picks..."));
        let augments_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search augments..."));
        let settings_fixture_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Fixture label..."));
        let settings_meta_url_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("http://127.0.0.1:3080"));
        let settings_webhook_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("https://discord.com/api/webhooks/...")
        });
        let palette_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search champions or pages..."));
        let feedback_author_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("e.g. Janek"));
        let feedback_msg_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("What happened, or what would you like to improve?")
        });

        let tl_model = TierListModel {
            view_style: initial_view,
            ..Default::default()
        };

        let mut nav = NavHistory::default();
        if initial_tab != AppTab::TierList || initial_champion.is_some() {
            nav.navigate(initial_tab, initial_champion, None);
        }

        let initial_w = f32::from(window.viewport_size().width);
        let initial_motion_secs = pinned_motion_secs_from_env().unwrap_or(0.0);
        let (hour, _) = current_local_hour_and_next_tick_ms();
        let scene = SceneCache::new_with_motion(hour, initial_motion_secs, false);

        let mut subscriptions = Vec::new();

        // Tier List search input
        subscriptions.push(cx.subscribe_in(
            &tl_search_input,
            window,
            |this, input, event: &InputEvent, _, cx| match event {
                InputEvent::Change => {
                    let val = input.read(cx).value().to_string();
                    this.tl_model.set_search(val, &this.catalog);
                    this.reset_tl_scroll();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    if let Some(evt) = this.tl_model.select_first_result() {
                        this.open_champion_from_tierlist(evt, cx);
                    }
                }
                InputEvent::Focus => {
                    if this.tl_model.open_menu.is_some() {
                        this.tl_model.open_menu = None;
                        cx.notify();
                    }
                }
                InputEvent::Blur => {}
            },
        ));

        // Champion matchup filter input
        subscriptions.push(cx.subscribe_in(
            &champ_matchup_input,
            window,
            |this, input, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.champ_matchup_search = input.read(cx).value().to_string();
                    cx.notify();
                }
            },
        ));

        // Champion opponent quick-search popover input
        subscriptions.push(cx.subscribe_in(
            &champ_opponent_input,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    this.champ_opponent_search = input.read(cx).value().to_string();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.confirm_first_opponent_match(window, cx);
                }
                _ => {}
            },
        ));

        // Draft search input
        subscriptions.push(cx.subscribe_in(
            &draft_search_input,
            window,
            |this, input, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.draft_search = input.read(cx).value().to_string();
                    cx.notify();
                }
            },
        ));

        // Augments search input
        subscriptions.push(cx.subscribe_in(
            &augments_search_input,
            window,
            |this, input, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.augments.search = input.read(cx).value().to_string();
                    cx.notify();
                }
            },
        ));

        // Command Palette input
        subscriptions.push(cx.subscribe_in(
            &palette_input,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    this.palette_query = input.read(cx).value().to_string();
                    this.palette_active_idx = 0;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.confirm_palette_selection(window, cx);
                }
                _ => {}
            },
        ));

        // Feedback author & message inputs
        subscriptions.push(cx.subscribe_in(
            &feedback_author_input,
            window,
            |this, input, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.feedback.author = input.read(cx).value().to_string();
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &feedback_msg_input,
            window,
            |this, input, event: &InputEvent, _, cx| match event {
                InputEvent::Change => {
                    this.feedback.message = input.read(cx).value().to_string();
                    this.feedback.error = None;
                    cx.notify();
                }
                InputEvent::PressEnter {
                    secondary: true, ..
                } => {
                    this.submit_feedback(cx);
                }
                _ => {}
            },
        ));

        subscriptions.push(cx.subscribe_in(
            &settings_meta_url_input,
            window,
            |this, input, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let raw = input.read(cx).value().trim().to_string();
                    let next_val = if raw.is_empty() { None } else { Some(raw) };
                    if next_val != this.config.meta_server_url {
                        let mut next = this.config.clone();
                        next.meta_server_url = next_val;
                        this.update_user_config(next, cx);
                    }
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &settings_webhook_input,
            window,
            |this, input, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let raw = input.read(cx).value().trim().to_string();
                    let next_val = if raw.is_empty() { None } else { Some(raw) };
                    if next_val != this.config.feedback_webhook_url {
                        let mut next = this.config.clone();
                        next.feedback_webhook_url = next_val;
                        this.update_user_config(next, cx);
                    }
                }
            },
        ));

        // Refresh panorama time and animation activity on window activation (zero idle loop when hidden)
        subscriptions.push(cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.refresh_scene(window, cx);
            }
            this.sync_patyna_motion(window, cx);
        }));

        let raw_hwnd = raw_window_handle::HasWindowHandle::window_handle(window)
            .ok()
            .and_then(|h| match h.as_raw() {
                raw_window_handle::RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
                _ => None,
            })
            .unwrap_or(0);

        let patyna_backdrop =
            cx.new(|_| PatynaBackdropView::new(Arc::clone(&scene.prepared), raw_hwnd, rt.clone()));

        let (tray, tray_rx) = if bootstrap && raw_hwnd != 0 {
            if backend.is_remote_service() {
                // Production topology: diff-service owns the sole system tray icon.
                // Apply our native window icon and let closing the window release GPUI resources.
                crate::tray::apply_window_icon(raw_hwnd);
                (TrayHandle::disabled(), None)
            } else {
                // Explicit diagnostic mode (DIFF_IN_PROCESS=1): keep local tray helper.
                let (handle, rx) = crate::tray::spawn_tray(raw_hwnd, true);
                let tray_for_close = handle.clone();
                window.on_window_should_close(cx, move |_window, _cx| {
                    if tray_for_close.minimize_to_tray_enabled()
                        && !tray_for_close.is_close_allowed()
                    {
                        tray_for_close.hide_window();
                        false
                    } else {
                        tray_for_close.destroy();
                        true
                    }
                });
                (handle, Some(rx))
            }
        } else {
            (TrayHandle::disabled(), None)
        };

        let initial_conn_state = backend.connection_state();
        let conn_state_rx = backend.subscribe_connection_state();
        let initial_overlay_running = backend.is_overlay_running();

        let mut app = Self {
            backend,
            rt,
            image_cache,
            tray,
            raw_hwnd,
            service_conn_state: initial_conn_state,
            catalog: CatalogIndex {
                patch: "â€”".into(),
                ..Default::default()
            },
            config: UserConfig::default(),
            cache_status: None,
            lcu_status: None,
            fixtures: Vec::new(),
            snapshot: StateSnapshot {
                patch: "â€”".into(),
                phase: AppPhase::Disconnected,
                mock_mode: false,
                draft: None,
                live_game: None,
            },
            update_state: AppUpdateState::default(),
            mock_scenario: MockScenario::Disconnected,
            overlay_running: initial_overlay_running,
            overlay_click_through: false,
            nav,
            mode: GameMode::RankedSolo,
            scene,
            patyna_backdrop,
            last_patyna_tab_active: matches!(
                initial_tab,
                AppTab::TierList | AppTab::Champion | AppTab::Draft
            ),
            region_valleys: HashMap::new(),
            region_valley_order: Vec::new(),
            pending_gpu_drops: Vec::new(),
            last_width: initial_w,
            last_height: f32::from(window.viewport_size().height),
            root_focus,
            toast: None,
            toast_seq: 0,
            tl_model,
            tl_search_input,
            tl_table_scroll: UniformListScrollHandle::new(),
            tl_board_scroll: ScrollHandle::new(),
            tl_hovered_role_col: None,
            champ_build: None,
            champ_loading: false,
            champ_req_seq: 0,
            champ_tab: ChampionTab::Overview,
            champ_selected_core_idx: 0,
            champ_custom_perks: None,
            champ_hovered_item: None,
            champ_matchup_sort: MatchupSort::Strong,
            champ_matchup_search: String::new(),
            champ_matchup_input,
            champ_scroll: ScrollHandle::new(),
            champ_importing_runes: false,
            champ_synced_runes: false,
            champ_importing_build: false,
            champ_imported_build: false,
            champ_importing_spells: false,
            champ_mode_menu_open: false,
            champ_min_rank: BuildRankFilter::EmeraldPlus,
            champ_rank_menu_open: false,
            champ_opponent_menu_open: false,
            champ_opponent_search: String::new(),
            champ_opponent_input,
            champ_selected_opponent: None,
            champ_selected_spell_idx: 0,
            champ_swap_spells_df: false,
            champ_custom_route: [None; 6],
            champ_saved_routes: HashMap::new(),
            champ_sets_list_open: false,
            champ_preview_slot: None,
            champ_skill_popup_hovered: false,
            champ_skill_popup_pinned: false,
            champ_skill_hovered_level: None,
            champ_comparing_original: false,
            champ_compare_space_held: false,
            champ_undo_stack: Vec::new(),
            champ_redo_stack: Vec::new(),
            draft: create_empty_draft(GameMode::RankedSolo),
            draft_analyzed: None,
            draft_seeded: false,
            draft_phase_tab: DraftPhaseTab::Pick,
            draft_setup_tab: crate::models::DraftSetupTab::Overview,
            draft_sort: crate::models::DraftSort::Fit,
            draft_matchup_key: None,
            draft_matchups: Vec::new(),
            draft_pool_only: false,
            draft_local_role: Role::Mid,
            draft_active_role: Role::Mid,
            draft_selected_champ: None,
            draft_ally_selected_champ: None,
            draft_selected_ban: None,
            draft_tier_entries: Vec::new(),
            draft_build: None,
            draft_build_loading: false,
            draft_local_build_champ: None,
            draft_search: String::new(),
            draft_search_input,
            draft_scroll: ScrollHandle::new(),
            draft_sheet_syncing: false,
            draft_sheet_synced: false,
            draft_analyze_seq: 0,
            draft_tier_seq: 0,
            draft_build_seq: 0,
            draft_tier_loaded_key: None,
            draft_in_game: false,
            draft_live_session_active: false,
            draft_last_session_phase: DraftSessionPhase::Unknown,
            draft_last_local_locked: false,
            draft_last_live_local_champ: None,
            draft_last_analysis_sig: None,
            draft_action_pending: false,
            draft_live_roster_backup: None,
            augments: AugmentsModel::default(),
            augments_search_input,
            augments_scroll: ScrollHandle::new(),
            settings_section: SettingsSection::General,
            settings_fixture_input,
            settings_meta_url_input,
            settings_webhook_input,
            settings_scroll: ScrollHandle::new(),
            settings_refreshing: false,
            settings_recording: false,
            palette_mode: None,
            palette_query: String::new(),
            palette_active_idx: 0,
            palette_input,
            active_dialog: None,
            feedback: FeedbackDraft::default(),
            feedback_author_input,
            feedback_msg_input,
            on_champion_selected,
            started_at: Instant::now(),
            logged_first_ready: false,
            _subscriptions: subscriptions,
        };

        app.spawn_image_cache_listener(cx);
        if !bootstrap {
            return app;
        }
        if let Some(rx) = tray_rx {
            app.spawn_tray_listener(rx, cx);
        }
        if let Some(conn_rx) = conn_state_rx {
            app.spawn_connection_state_listener(conn_rx, window, cx);
        }
        app.schedule_minute_scene_refresh(window, cx);
        app.sync_patyna_motion(window, cx);
        app.bootstrap_data(window, cx);

        app
    }

    pub fn active_accent_hex(&self) -> u32 {
        let cur = self.nav.current();
        if matches!(cur.tab, AppTab::TierList | AppTab::Champion | AppTab::Draft) {
            return PATYNA_ACCENT;
        }
        ACCENT_GOLD
    }

    pub fn ensure_region_valleys(
        &mut self,
        region: RuneterraRegion,
    ) -> (Arc<RenderImage>, Arc<RenderImage>) {
        const MAX_CACHED_REGIONS: usize = 2;
        if let Some(pair) = self.region_valleys.get(&region) {
            if let Some(pos) = self.region_valley_order.iter().position(|r| *r == region) {
                self.region_valley_order.remove(pos);
            }
            self.region_valley_order.push(region);
            return pair.clone();
        }

        while self.region_valleys.len() >= MAX_CACHED_REGIONS {
            let Some(oldest) = self.region_valley_order.first().copied() else {
                break;
            };
            self.region_valley_order.remove(0);
            if let Some((left, right)) = self.region_valleys.remove(&oldest) {
                self.pending_gpu_drops.push(left);
                self.pending_gpu_drops.push(right);
            }
        }

        let pair = (
            build_region_valley_image(region, false),
            build_region_valley_image(region, true),
        );
        self.region_valleys.insert(region, pair.clone());
        self.region_valley_order.push(region);
        pair
    }

    pub fn show_toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        let msg = msg.into();
        self.toast_seq = self.toast_seq.wrapping_add(1);
        let seq = self.toast_seq;
        self.toast = Some(msg);
        cx.notify();

        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let _ = rt
                .spawn(async { tokio::time::sleep(Duration::from_millis(2600)).await })
                .await;
            let _ = this.update(cx, |view, cx| {
                if view.toast_seq == seq {
                    view.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn reset_tl_scroll(&self) {
        self.tl_table_scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.tl_board_scroll.set_offset(point(px(0.0), px(0.0)));
    }

    pub fn navigate(
        &mut self,
        tab: AppTab,
        champ: Option<ChampionId>,
        role: Option<Option<Role>>,
        cx: &mut Context<Self>,
    ) {
        self.active_dialog = None;
        self.palette_mode = None;
        self.tl_model.open_menu = None;
        self.champ_mode_menu_open = false;
        self.champ_rank_menu_open = false;
        self.champ_opponent_menu_open = false;
        self.champ_skill_popup_pinned = false;
        self.champ_skill_popup_hovered = false;

        let prev = self.nav.current();
        self.nav.navigate(tab, champ, role);
        let cur = self.nav.current();

        // Persist compact navigation state in `diff-service` for post-match/tray restore
        let backend_nav = Arc::clone(&self.backend);
        let nav_payload = diff_ipc::SavedNavState {
            tab: match cur.tab {
                AppTab::TierList => "tierlist",
                AppTab::Champion => "champion",
                AppTab::Draft => "draft",
                AppTab::Augments => "augments",
                AppTab::Settings => "settings",
            }
            .to_string(),
            champion_id: Some(cur.champion_id),
            role: cur.role,
            mode: self.mode,
        };
        self.rt.spawn(async move {
            backend_nav.save_nav_state(nav_payload).await;
        });

        if cur.tab == AppTab::Champion
            && (prev.tab != AppTab::Champion
                || prev.champion_id != cur.champion_id
                || prev.role != cur.role
                || self.champ_build.is_none())
        {
            self.load_champion_build(cur.champion_id, self.mode, cur.role, cx);
        } else if cur.tab == AppTab::Draft {
            self.ensure_draft_ready(cx);
        } else if cur.tab == AppTab::Augments && self.augments.recs.is_empty() {
            self.load_augment_tier_list(self.augments.champion_filter, cx);
        }
        cx.notify();
    }

    pub fn open_champion(
        &mut self,
        champion_id: ChampionId,
        role: Option<Role>,
        target_mode: Option<GameMode>,
        cx: &mut Context<Self>,
    ) {
        if let Some(m) = target_mode {
            self.mode = m;
            if self.tl_model.select_mode(m, &self.catalog) {
                self.fetch_tier_list(cx);
            }
        }
        self.navigate(AppTab::Champion, Some(champion_id), Some(role), cx);
    }

    pub fn open_champion_from_tierlist(
        &mut self,
        evt: ChampionSelectedEvent,
        cx: &mut Context<Self>,
    ) {
        info!(
            champion_id = evt.champion_id.0,
            role = ?evt.role,
            mode = ?evt.mode,
            "Opening Champion view from Tier List"
        );
        if let Some(cb) = &self.on_champion_selected {
            cb(evt);
        }
        self.open_champion(evt.champion_id, evt.role, Some(evt.mode), cx);
    }

    pub fn open_palette(&mut self, mode: PaletteMode, window: &mut Window, cx: &mut Context<Self>) {
        self.active_dialog = None;
        self.tl_model.open_menu = None;
        self.champ_mode_menu_open = false;
        self.champ_rank_menu_open = false;
        self.champ_opponent_menu_open = false;
        self.champ_skill_popup_pinned = false;
        self.champ_skill_popup_hovered = false;
        self.palette_mode = Some(mode);
        self.palette_query.clear();
        self.palette_active_idx = 0;
        self.palette_input.update(cx, |state, cx| {
            state.set_value("", window, cx);
            state.focus(window, cx);
        });
        cx.notify();
    }

    pub fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_mode = None;
        window.focus(&self.root_focus, cx);
        cx.notify();
    }

    pub fn confirm_palette_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mode) = self.palette_mode else {
            return;
        };
        let items = build_palette_items(
            &self.catalog,
            mode,
            &self.config.favorite_champions,
            &self.palette_query,
        );
        let Some(chosen) = items.get(self.palette_active_idx).cloned() else {
            self.close_palette(window, cx);
            return;
        };
        self.apply_palette_item(mode, chosen, window, cx);
    }

    pub fn apply_palette_item(
        &mut self,
        mode: PaletteMode,
        item: PaletteItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.palette_mode = None;
        window.focus(&self.root_focus, cx);
        match item {
            PaletteItem::Page(tab, _) => {
                self.navigate(tab, None, None, cx);
            }
            PaletteItem::Champion(cid) => match mode {
                PaletteMode::Find => self.open_champion(cid, None, None, cx),
                PaletteMode::Pin => self.toggle_pin_champion(cid, cx),
                PaletteMode::DraftPick(target) => self.assign_draft_target(target, Some(cid), cx),
                PaletteMode::AugmentChampionFilter => {
                    self.augments.champion_filter = Some(cid);
                    self.load_augment_tier_list(Some(cid), cx);
                }
            },
        }
        cx.notify();
    }
}

impl Render for DiffDesktopShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for evicted in self.image_cache.take_evicted_gpu_images() {
            let _ = window.drop_image(evicted);
        }
        for evicted in self.pending_gpu_drops.drain(..) {
            let _ = window.drop_image(evicted);
        }

        let vp_w = f32::from(window.viewport_size().width);
        let vp_h = f32::from(window.viewport_size().height);
        self.last_height = vp_h;
        self.last_width = vp_w;

        let cur = self.nav.current();
        let on_patyna = matches!(cur.tab, AppTab::TierList | AppTab::Champion | AppTab::Draft);
        if on_patyna != self.last_patyna_tab_active {
            self.last_patyna_tab_active = on_patyna;
            if on_patyna {
                self.refresh_scene(window, cx);
            }
            self.sync_patyna_motion(window, cx);
        }
        let show_draft_banner = !(cur.tab == AppTab::Draft && self.snapshot.draft.is_some());

        div()
            .id("diff-desktop-root")
            .track_focus(&self.root_focus)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(if on_patyna {
                c(PATYNA_BASE)
            } else {
                c(SURFACE_0)
            })
            .text_color(if on_patyna {
                c(PATYNA_TEXT_PRIMARY)
            } else {
                c(TEXT_PRIMARY)
            })
            .font_family(FONT_SANS)
            .on_key_down(cx.listener(Self::handle_key_down))
            .on_key_up(cx.listener(Self::handle_key_up))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    let mut changed = false;
                    if this.tl_model.open_menu.is_some() {
                        this.tl_model.open_menu = None;
                        changed = true;
                    }
                    if this.champ_mode_menu_open {
                        this.champ_mode_menu_open = false;
                        changed = true;
                    }
                    if this.champ_rank_menu_open {
                        this.champ_rank_menu_open = false;
                        changed = true;
                    }
                    if this.champ_opponent_menu_open {
                        this.champ_opponent_menu_open = false;
                        changed = true;
                    }
                    if this.champ_skill_popup_pinned {
                        this.champ_skill_popup_pinned = false;
                        this.champ_skill_popup_hovered = false;
                        changed = true;
                    }
                    if changed {
                        cx.notify();
                    }
                }),
            )
            // Persistent Top Bar Chrome
            .child(self.render_top_chrome(window, cx))
            // Recoverable diff-service connection error / reconnect strip
            .when(!self.service_conn_state.is_connected(), |el| {
                el.child(self.render_service_status_banner(cx))
            })
            // Live Match Context Strip (`DraftBanner`)
            .when(show_draft_banner, |el| {
                el.child(self.render_draft_banner(cx))
            })
            // Active Workspace View
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(match cur.tab {
                        AppTab::TierList => self.render_tierlist_screen(vp_w, window, cx),
                        AppTab::Champion => self.render_champion_screen(vp_w, cx),
                        AppTab::Draft => self.render_draft_screen(cx),
                        AppTab::Augments => self.render_augments_screen(vp_w, cx),
                        AppTab::Settings => self.render_settings_screen(vp_w, cx),
                    }),
            )
            // Persistent Bottom Utility Bar (Client status, Pinned favorites, Shortcuts, Feedback, Settings)
            .child(self.render_bottom_bar(cx))
            // Modal Dialogs (HUD / League Client / Shortcuts / Feedback)
            .when_some(self.active_dialog, |el, dlg| {
                el.child(self.render_active_dialog(dlg, cx))
            })
            // Command Palette (`Ctrl+K`, Pin manager, Draft picker, Augment champion filter)
            .when_some(self.palette_mode, |el, pmode| {
                el.child(self.render_command_palette(pmode, cx))
            })
            // Toast notification
            .when_some(self.toast.clone(), |el, msg| {
                el.child(self.render_toast(&msg))
            })
    }
}
