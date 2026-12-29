use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use diff_graphics::{
    RuneterraRegion, SceneCache, SharedImageCache, build_region_valley_image,
    champion_region_profile, current_local_hour_and_next_tick_ms,
};
use diff_types::{
    AppEvent, AppPhase, CacheStatus, ChampionBuild, ChampionId, DraftState, FeedbackSubmission,
    FixtureSummary, GameMode, ItemId, LcuStatus, MockScenario, RankTier, Role, RuneId,
    RunePageSetup, StateSnapshot, TierListEntry, TierListFilter, UserConfig,
};
use diff_ui::{
    ACCENT_GOLD, ACCENT_RED, FONT_MONO, FONT_SANS, SURFACE_0, SURFACE_1, SURFACE_2, SURFACE_3,
    TEXT_PRIMARY, TEXT_SECONDARY, border_high, c, c_alpha,
};
use gpui::prelude::*;
use gpui::{
    Context, Entity, FocusHandle, Focusable, KeyDownEvent, MouseButton, RenderImage, ScrollHandle,
    ScrollStrategy, Subscription, UniformListScrollHandle, Window, div, point, px,
};
use gpui_component::input::{InputEvent, InputState};
use tracing::info;

use crate::data::{
    AppUpdateState, CatalogIndex, ChampionSelectedEvent, DesktopBackend, EscapeAction,
    ServiceConnectionState, TierListModel, UpdateStatus, ViewStyle,
};
use crate::models::{
    ActiveDialog, AppTab, AugmentsModel, ChampionTab, DraftPhaseTab, DraftPickerTarget,
    FeedbackDraft, MatchupSort, NavHistory, PaletteItem, PaletteMode, SettingsSection,
    build_palette_items, create_empty_draft, create_sample_draft,
};
use crate::tray::{TrayCommand, TrayHandle};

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
    pub(crate) draft_hero_rift: Option<Arc<RenderImage>>,
    pub(crate) region_valleys: HashMap<RuneterraRegion, (Arc<RenderImage>, Arc<RenderImage>)>,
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
    pub(crate) champ_set_size: usize,
    pub(crate) champ_hovered_item: Option<ItemId>,
    pub(crate) champ_locked_item: Option<ItemId>,
    pub(crate) champ_matchup_sort: MatchupSort,
    pub(crate) champ_matchup_search: String,
    pub(crate) champ_matchup_input: Entity<InputState>,
    pub(crate) champ_scroll: ScrollHandle,
    pub(crate) champ_importing_runes: bool,
    pub(crate) champ_synced_runes: bool,
    pub(crate) champ_importing_spells: bool,
    pub(crate) champ_mode_menu_open: bool,
    pub(crate) champ_duel_matchup: Option<diff_types::MatchupEntry>,

    // Stage 2.2: Draft state
    pub(crate) draft: DraftState,
    pub(crate) draft_analyzed: Option<DraftState>,
    pub(crate) draft_seeded: bool,
    pub(crate) draft_phase_tab: DraftPhaseTab,
    pub(crate) draft_local_role: Role,
    pub(crate) draft_active_role: Role,
    pub(crate) draft_selected_champ: Option<ChampionId>,
    pub(crate) draft_tier_entries: Vec<TierListEntry>,
    pub(crate) draft_build: Option<ChampionBuild>,
    pub(crate) draft_build_loading: bool,
    pub(crate) draft_search: String,
    pub(crate) draft_search_input: Entity<InputState>,
    pub(crate) draft_scroll: ScrollHandle,
    pub(crate) draft_suggested_ally_role: Option<Role>,
    pub(crate) draft_ally_damage_preview: Option<(f32, f32, f32)>,
    pub(crate) draft_dock_section: crate::models::DraftDockSection,
    pub(crate) draft_sheet_sort: crate::models::DraftSheetSort,
    pub(crate) draft_sheet_explorer: crate::models::DraftExplorerMode,
    pub(crate) draft_sheet_set_size: usize,
    pub(crate) draft_sheet_selected_set: usize,
    /// `None` = untouched slot, `Some(None)` = cleared, `Some(Some(id))` = overridden.
    pub(crate) draft_sheet_custom_slots: [Option<Option<ItemId>>; 6],
    pub(crate) draft_sheet_contains: Option<ItemId>,
    pub(crate) draft_sheet_spell_idx: usize,
    pub(crate) draft_sheet_rune_idx: usize,
    pub(crate) draft_sheet_rune_tab: crate::models::DraftRuneTab,
    pub(crate) draft_sheet_custom_perks: Option<Vec<RuneId>>,
    pub(crate) draft_sheet_start_idx: usize,
    pub(crate) draft_sheet_focused_early: Option<ItemId>,
    pub(crate) draft_sheet_syncing: bool,
    pub(crate) draft_sheet_synced: bool,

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

impl DiffDesktopShell {
    pub fn new(
        backend: Arc<dyn DesktopBackend>,
        rt: tokio::runtime::Handle,
        image_cache: Arc<SharedImageCache>,
        initial_tab: AppTab,
        initial_view: ViewStyle,
        initial_champion: Option<ChampionId>,
        on_champion_selected: Option<Arc<dyn Fn(ChampionSelectedEvent) + Send + Sync>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let root_focus = cx.focus_handle();
        let tl_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search champion"));
        let champ_matchup_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filter opponent..."));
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

        let mut tl_model = TierListModel::default();
        tl_model.view_style = initial_view;

        let mut nav = NavHistory::default();
        if initial_tab != AppTab::TierList || initial_champion.is_some() {
            nav.navigate(initial_tab, initial_champion, None);
        }

        let initial_w = f32::from(window.viewport_size().width);
        let (hour, _) = current_local_hour_and_next_tick_ms();
        let scene = SceneCache::new(hour, initial_w >= 1400.0);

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

        // Refresh panorama time on window activation (zero continuous render loop)
        subscriptions.push(cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.refresh_scene(window, cx);
            }
        }));

        let raw_hwnd = raw_window_handle::HasWindowHandle::window_handle(window)
            .ok()
            .and_then(|h| match h.as_raw() {
                raw_window_handle::RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
                _ => None,
            })
            .unwrap_or(0);

        let (tray, tray_rx) = if raw_hwnd != 0 {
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
                patch: "—".into(),
                ..Default::default()
            },
            config: UserConfig::default(),
            cache_status: None,
            lcu_status: None,
            fixtures: Vec::new(),
            snapshot: StateSnapshot {
                patch: "—".into(),
                phase: AppPhase::Disconnected,
                mock_mode: true,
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
            draft_hero_rift: None,
            region_valleys: HashMap::new(),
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
            champ_set_size: 3,
            champ_hovered_item: None,
            champ_locked_item: None,
            champ_matchup_sort: MatchupSort::Strong,
            champ_matchup_search: String::new(),
            champ_matchup_input,
            champ_scroll: ScrollHandle::new(),
            champ_importing_runes: false,
            champ_synced_runes: false,
            champ_importing_spells: false,
            champ_mode_menu_open: false,
            champ_duel_matchup: None,
            draft: create_empty_draft(GameMode::RankedSolo),
            draft_analyzed: None,
            draft_seeded: false,
            draft_phase_tab: DraftPhaseTab::Pick,
            draft_local_role: Role::Mid,
            draft_active_role: Role::Mid,
            draft_selected_champ: None,
            draft_tier_entries: Vec::new(),
            draft_build: None,
            draft_build_loading: false,
            draft_search: String::new(),
            draft_search_input,
            draft_scroll: ScrollHandle::new(),
            draft_suggested_ally_role: None,
            draft_ally_damage_preview: None,
            draft_dock_section: crate::models::DraftDockSection::Top,
            draft_sheet_sort: crate::models::DraftSheetSort::Pick,
            draft_sheet_explorer: crate::models::DraftExplorerMode::Slots,
            draft_sheet_set_size: 3,
            draft_sheet_selected_set: 0,
            draft_sheet_custom_slots: [None; 6],
            draft_sheet_contains: None,
            draft_sheet_spell_idx: 0,
            draft_sheet_rune_idx: 0,
            draft_sheet_rune_tab: crate::models::DraftRuneTab::Recommended,
            draft_sheet_custom_perks: None,
            draft_sheet_start_idx: 0,
            draft_sheet_focused_early: None,
            draft_sheet_syncing: false,
            draft_sheet_synced: false,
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
        if let Some(rx) = tray_rx {
            app.spawn_tray_listener(rx, cx);
        }
        if let Some(conn_rx) = conn_state_rx {
            app.spawn_connection_state_listener(conn_rx, window, cx);
        }
        app.schedule_minute_scene_refresh(window, cx);
        app.bootstrap_data(window, cx);

        app
    }

    pub fn active_accent_hex(&self) -> u32 {
        let cur = self.nav.current();
        if cur.tab == AppTab::Champion {
            if let Some(ch) = self.catalog.champions.get(&cur.champion_id) {
                return champion_region_profile(Some(&ch.key), &ch.tags).accent_hex;
            }
        }
        ACCENT_GOLD
    }

    pub fn ensure_region_valleys(
        &mut self,
        region: RuneterraRegion,
    ) -> (Arc<RenderImage>, Arc<RenderImage>) {
        self.region_valleys
            .entry(region)
            .or_insert_with(|| {
                (
                    build_region_valley_image(region, false),
                    build_region_valley_image(region, true),
                )
            })
            .clone()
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

    fn spawn_image_cache_listener(&self, cx: &mut Context<Self>) {
        let notify = self.image_cache.notify();
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            loop {
                let wait_notify = notify.clone();
                if rt
                    .spawn(async move {
                        wait_notify.notified().await;
                        tokio::time::sleep(Duration::from_millis(16)).await;
                    })
                    .await
                    .is_err()
                {
                    break;
                }
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn schedule_minute_scene_refresh(&self, window: &Window, cx: &mut Context<Self>) {
        let rt = self.rt.clone();
        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            loop {
                let (_, delay_ms) = current_local_hour_and_next_tick_ms();
                if rt
                    .spawn(async move {
                        tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                    })
                    .await
                    .is_err()
                {
                    break;
                }
                let updated = cx.update_window(window_handle, |_, window, cx| {
                    let _ = this.update(cx, |view, cx| view.refresh_scene(window, cx));
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn refresh_scene(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let w = f32::from(window.viewport_size().width);
        let (hour, _) = current_local_hour_and_next_tick_ms();
        let (changed, stale) = self.scene.sync(hour, w >= 1400.0);
        for old in stale {
            let _ = window.drop_image(old);
        }
        if changed {
            cx.notify();
        }
    }

    fn bootstrap_data(&mut self, window: &Window, cx: &mut Context<Self>) {
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        let (seq, filter) = self.tl_model.begin_request();
        let window_handle = window.window_handle();

        cx.spawn(async move |this, cx| {
            let init_bundle = rt
                .spawn({
                    let backend = Arc::clone(&backend);
                    let filter = filter.clone();
                    async move {
                        let _ = backend.initialize_catalog(false).await;
                        let catalog = backend.get_catalog().await;
                        let cache = backend.get_cache_status().await.ok();
                        let cfg = backend.get_user_config().await.ok();
                        let snap = backend.get_state_snapshot().await.ok();
                        let lcu = backend.get_lcu_status().await.ok();
                        let fixtures = backend.list_fixtures().await.unwrap_or_default();
                        let entries = backend.get_tier_list(filter).await;
                        let events_rx = backend.subscribe_events().await.ok();
                        let ui_events_rx = backend.subscribe_ui_events().await;
                        let saved_nav = backend.get_saved_nav_state().await;
                        (
                            catalog,
                            cache,
                            cfg,
                            snap,
                            lcu,
                            fixtures,
                            entries,
                            events_rx,
                            ui_events_rx,
                            saved_nav,
                        )
                    }
                })
                .await;

            match init_bundle {
                Ok((
                    cat_res,
                    cache,
                    cfg,
                    snap,
                    lcu,
                    fixtures,
                    entries,
                    events_rx,
                    ui_events_rx,
                    saved_nav,
                )) => {
                    let _ = cx.update_window(window_handle, |_, window, cx| {
                        let _ = this.update(cx, |view, cx| {
                            if let Ok(cat) = cat_res {
                                view.catalog = CatalogIndex::from_static(&cat);
                            }
                            view.cache_status = cache;
                            if let Some(c) = cfg {
                                let meta_val = c.meta_server_url.clone().unwrap_or_default();
                                let hook_val = c.feedback_webhook_url.clone().unwrap_or_default();
                                view.settings_meta_url_input.update(cx, |st, cx| {
                                    st.set_value(meta_val, window, cx);
                                });
                                view.settings_webhook_input.update(cx, |st, cx| {
                                    st.set_value(hook_val, window, cx);
                                });
                                view.tray.set_minimize_to_tray(c.minimize_to_tray);
                                view.config = c;
                            }
                            if let Some(s) = snap {
                                view.snapshot = s;
                            }
                            view.overlay_running = view.backend.is_overlay_running();
                            view.lcu_status = lcu;
                            view.fixtures = fixtures;

                            if view.tl_model.apply_response(seq, entries, &view.catalog) {
                                if !view.logged_first_ready {
                                    view.logged_first_ready = true;
                                    info!(
                                        elapsed_ms = view.started_at.elapsed().as_millis(),
                                        rows = view.tl_model.rows.len(),
                                        patch = %view.catalog.patch,
                                        "Tier List interactive"
                                    );
                                }
                            }

                            if let Some(rx) = events_rx {
                                view.spawn_event_listener(rx, cx);
                            }
                            if let Some(ui_rx) = ui_events_rx {
                                view.spawn_ui_event_listener(ui_rx, cx);
                            }

                            // Restore saved navigation state from `diff-service` when no explicit
                            // launch override was supplied via environment variables.
                            let explicit_tab = std::env::var("DIFF_INITIAL_TAB").is_ok()
                                || std::env::var("DIFF_INITIAL_CHAMPION").is_ok();
                            if !explicit_tab {
                                if let Some(saved) = saved_nav {
                                    let tab = match saved.tab.as_str() {
                                        "champion" | "builds" => AppTab::Champion,
                                        "draft" => AppTab::Draft,
                                        "augments" => AppTab::Augments,
                                        "settings" => AppTab::Settings,
                                        _ => AppTab::TierList,
                                    };
                                    view.mode = saved.mode;
                                    if view.tl_model.select_mode(saved.mode, &view.catalog) {
                                        view.fetch_tier_list(cx);
                                    }
                                    view.nav.navigate(tab, saved.champion_id, Some(saved.role));
                                }
                            }

                            view.check_for_updates_on_startup(cx);

                            // Optional env-driven mock scenario (used for deterministic verification)
                            if let Ok(sc_raw) = std::env::var("DIFF_MOCK_SCENARIO") {
                                let sc = match sc_raw.trim().to_ascii_lowercase().as_str() {
                                    "ranked" | "ranked_draft" => {
                                        Some(MockScenario::RankedChampSelect)
                                    }
                                    "aram_draft" | "aram_mayhem_draft" => {
                                        Some(MockScenario::AramMayhemChampSelect)
                                    }
                                    "aram_ingame" | "aram_mayhem_ingame" => {
                                        Some(MockScenario::AramMayhemInGame)
                                    }
                                    _ => None,
                                };
                                if let Some(scenario) = sc {
                                    view.apply_mock_scenario(scenario, cx);
                                }
                            }

                            // Hydrate current non-tierlist tab if launched directly into it
                            let cur = view.nav.current();
                            match cur.tab {
                                AppTab::Champion => {
                                    view.load_champion_build(
                                        cur.champion_id,
                                        view.mode,
                                        cur.role,
                                        cx,
                                    );
                                }
                                AppTab::Draft => view.ensure_draft_ready(cx),
                                AppTab::Augments => {
                                    view.load_augment_tier_list(view.augments.champion_filter, cx);
                                }
                                _ => {}
                            }
                            cx.notify();
                        });
                    });
                }
                Err(err) => {
                    let _ = this.update(cx, |view, cx| {
                        view.tl_model.apply_response(
                            seq,
                            Err(format!("Worker error: {err}")),
                            &view.catalog,
                        );
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn spawn_ui_event_listener(
        &self,
        mut rx: tokio::sync::broadcast::Receiver<diff_ipc::UiEvent>,
        cx: &mut Context<Self>,
    ) {
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            loop {
                let next_evt = rt
                    .spawn(async move {
                        let evt = rx.recv().await;
                        (evt, rx)
                    })
                    .await;
                let Ok((evt_res, next_rx)) = next_evt else {
                    break;
                };
                rx = next_rx;
                match evt_res {
                    Ok(ev) => {
                        let alive = this.update(cx, |view, cx| match ev {
                            diff_ipc::UiEvent::CloseUiForGame => {
                                info!("diff-service requested UI close for InGame mode");
                                view.tray.set_allow_close(true);
                                view.tray.destroy();
                                cx.quit();
                            }
                            diff_ipc::UiEvent::FocusWindow => {
                                info!("diff-service requested focusing existing desktop window");
                                crate::tray::restore_and_focus_window(view.raw_hwnd);
                                cx.activate(true);
                                cx.notify();
                            }
                            diff_ipc::UiEvent::ServiceShuttingDown => {
                                info!("diff-service shutting down; exiting UI");
                                view.tray.set_allow_close(true);
                                view.tray.destroy();
                                cx.quit();
                            }
                            diff_ipc::UiEvent::OverlayStatus {
                                running,
                                click_through,
                            } => {
                                view.overlay_running = running;
                                view.overlay_click_through = click_through;
                                cx.notify();
                            }
                            diff_ipc::UiEvent::ConfigUpdated(cfg) => {
                                view.config = cfg;
                                cx.notify();
                            }
                            diff_ipc::UiEvent::App(_) => {}
                        });
                        if alive.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        })
        .detach();
    }

    fn spawn_connection_state_listener(
        &self,
        mut rx: tokio::sync::watch::Receiver<ServiceConnectionState>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let rt = self.rt.clone();
        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            loop {
                let next = rt
                    .spawn(async move {
                        let changed = rx.changed().await;
                        let state = rx.borrow().clone();
                        (changed, state, rx)
                    })
                    .await;
                let Ok((Ok(()), state, next_rx)) = next else {
                    break;
                };
                rx = next_rx;
                let updated = cx.update_window(window_handle, |_, window, cx| {
                    let _ = this.update(cx, |view, cx| {
                        let was_connected = view.service_conn_state.is_connected();
                        let now_connected = state.is_connected();
                        view.service_conn_state = state;
                        if !was_connected && now_connected {
                            view.show_toast("Reconnected to diff-service", cx);
                            view.bootstrap_data(window, cx);
                        }
                        cx.notify();
                    });
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn retry_service_connection(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.service_conn_state = ServiceConnectionState::Reconnecting {
            message: "Retrying connection to diff-service…".into(),
        };
        cx.notify();
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.reconnect_service().await })
                .await
                .unwrap_or_else(|e| Err(format!("Worker error: {e}")));
            let _ = cx.update_window(window_handle, |_, window, cx| {
                let _ = this.update(cx, |view, cx| match res {
                    Ok(()) => {
                        view.service_conn_state = ServiceConnectionState::Connected;
                        view.show_toast("Connected to diff-service", cx);
                        view.bootstrap_data(window, cx);
                        cx.notify();
                    }
                    Err(err) => {
                        view.service_conn_state = ServiceConnectionState::Unavailable {
                            message: err.clone(),
                        };
                        view.show_toast(err, cx);
                        cx.notify();
                    }
                });
            });
        })
        .detach();
    }

    fn render_service_status_banner(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        match &self.service_conn_state {
            ServiceConnectionState::Connected => div().into_any_element(),
            ServiceConnectionState::Reconnecting { message } => div()
                .min_h(px(36.0))
                .w_full()
                .flex_shrink_0()
                .px(px(26.0))
                .py(px(6.0))
                .bg(c(SURFACE_1))
                .border_b_1()
                .border_color(c_alpha(ACCENT_GOLD, 0.35))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_size(px(11.0))
                                .text_color(c(ACCENT_GOLD))
                                .child("SERVICE RECONNECTING"),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(c(TEXT_SECONDARY))
                                .child(message.clone()),
                        ),
                )
                .child(
                    div()
                        .id("service-retry-btn")
                        .h(px(26.0))
                        .px(px(10.0))
                        .rounded(px(6.0))
                        .bg(c(SURFACE_2))
                        .border_1()
                        .border_color(border_high())
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(c(SURFACE_3)))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.retry_service_connection(window, cx);
                        }))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(c(TEXT_PRIMARY))
                                .child("Retry now"),
                        ),
                )
                .into_any_element(),
            ServiceConnectionState::Unavailable { message } => div()
                .min_h(px(40.0))
                .w_full()
                .flex_shrink_0()
                .px(px(26.0))
                .py(px(7.0))
                .bg(c_alpha(ACCENT_RED, 0.12))
                .border_b_1()
                .border_color(c_alpha(ACCENT_RED, 0.35))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .min_w_0()
                        .child(
                            div()
                                .flex_shrink_0()
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_size(px(11.0))
                                .text_color(c(ACCENT_RED))
                                .child("SERVICE UNAVAILABLE"),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(c(TEXT_PRIMARY))
                                .child(message.clone()),
                        ),
                )
                .child(
                    div()
                        .id("service-retry-btn")
                        .flex_shrink_0()
                        .h(px(26.0))
                        .px(px(10.0))
                        .rounded(px(6.0))
                        .bg(c(SURFACE_2))
                        .border_1()
                        .border_color(border_high())
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(c(SURFACE_3)))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.retry_service_connection(window, cx);
                        }))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(c(TEXT_PRIMARY))
                                .child("Retry connection"),
                        ),
                )
                .into_any_element(),
        }
    }

    fn spawn_event_listener(
        &self,
        mut rx: tokio::sync::broadcast::Receiver<AppEvent>,
        cx: &mut Context<Self>,
    ) {
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            loop {
                let next_evt = rt
                    .spawn(async move {
                        let evt = rx.recv().await;
                        (evt, rx)
                    })
                    .await;
                let Ok((evt_res, next_rx)) = next_evt else {
                    break;
                };
                rx = next_rx;
                match evt_res {
                    Ok(event) => {
                        let alive = this.update(cx, |view, cx| {
                            view.handle_app_event(event, cx);
                        });
                        if alive.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        })
        .detach();
    }

    pub fn handle_app_event(&mut self, event: AppEvent, cx: &mut Context<Self>) {
        match event {
            AppEvent::ClientConnectionChanged { connected } => {
                if let Some(ref mut lcu) = self.lcu_status {
                    lcu.connected = connected;
                } else {
                    self.lcu_status = Some(LcuStatus {
                        connected,
                        port: None,
                        lockfile_path: None,
                        phase: self.snapshot.phase,
                    });
                }
                if !connected {
                    self.augments.clear_detected_on_disconnect();
                }
            }
            AppEvent::PhaseChanged { phase } => {
                self.snapshot.phase = phase;
                if let Some(ref mut lcu) = self.lcu_status {
                    lcu.phase = phase;
                }
                if phase == AppPhase::Disconnected {
                    self.snapshot.draft = None;
                    self.snapshot.live_game = None;
                    self.augments.clear_detected_on_disconnect();
                }
            }
            AppEvent::DraftUpdated(draft) => {
                self.snapshot.phase = AppPhase::ChampSelect;
                self.snapshot.draft = Some(draft.clone());
                self.snapshot.live_game = None;
                self.sync_live_draft(draft, cx);
            }
            AppEvent::LiveGameTick(live) => {
                self.snapshot.phase = AppPhase::InGame;
                self.snapshot.draft = None;
                self.snapshot.live_game = Some(live);
            }
            AppEvent::AugmentOptionsDetected { options } => {
                self.augments.detected_options = options;
            }
            AppEvent::RunesImported { message, .. } => {
                self.show_toast(message, cx);
            }
        }
        cx.notify();
    }

    // ── BACKEND OPERATIONS ──

    pub fn fetch_tier_list(&mut self, cx: &mut Context<Self>) {
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        let (seq, filter) = self.tl_model.begin_request();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.get_tier_list(filter).await })
                .await
                .unwrap_or_else(|e| Err(format!("Worker error: {e}")));
            let _ = this.update(cx, |view, cx| {
                if view.tl_model.apply_response(seq, res, &view.catalog) {
                    view.reset_tl_scroll();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn load_champion_build(
        &mut self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
        cx: &mut Context<Self>,
    ) {
        self.champ_req_seq = self.champ_req_seq.wrapping_add(1);
        let seq = self.champ_req_seq;
        self.champ_loading = true;
        self.champ_synced_runes = false;
        self.champ_selected_core_idx = 0;
        self.champ_custom_perks = None;
        self.champ_hovered_item = None;
        self.champ_locked_item = None;
        self.champ_tab = ChampionTab::Overview;
        self.champ_scroll.set_offset(point(px(0.0), px(0.0)));
        cx.notify();

        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.get_champion_build(champion_id, mode, role).await })
                .await
                .unwrap_or_else(|e| Err(format!("Worker error: {e}")));
            let _ = this.update(cx, |view, cx| {
                if view.champ_req_seq != seq {
                    return;
                }
                view.champ_loading = false;
                match res {
                    Ok(build) => {
                        view.champ_build = Some(build);
                    }
                    Err(err) => {
                        view.show_toast(format!("Build load failed: {err}"), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn import_active_champion_runes(&mut self, cx: &mut Context<Self>) {
        let Some(build) = self.champ_build.clone() else {
            return;
        };
        let mut runes: RunePageSetup = build.runes.clone();
        if let Some(custom) = &self.champ_custom_perks {
            runes.selected_perk_ids = custom.clone();
        }
        let cid = build.champion_id;
        let spells = if self.config.auto_import_spells {
            Some(build.summoner_spells)
        } else {
            None
        };
        self.champ_importing_runes = true;
        cx.notify();

        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.import_custom_setup(cid, runes, spells).await })
                .await
                .unwrap_or_else(|e| Err(format!("Worker error: {e}")));
            let _ = this.update(cx, |view, cx| {
                view.champ_importing_runes = false;
                match res {
                    Ok(msg) => {
                        view.champ_synced_runes = true;
                        view.show_toast(msg, cx);
                    }
                    Err(err) => view.show_toast(err, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn import_active_champion_spells(&mut self, cx: &mut Context<Self>) {
        let Some(build) = self.champ_build.clone() else {
            return;
        };
        self.champ_importing_spells = true;
        cx.notify();
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move {
                    backend
                        .import_champion_spells(build.champion_id, build.mode, build.role)
                        .await
                })
                .await
                .unwrap_or_else(|e| Err(format!("Worker error: {e}")));
            let _ = this.update(cx, |view, cx| {
                view.champ_importing_spells = false;
                match res {
                    Ok(msg) => view.show_toast(msg, cx),
                    Err(err) => view.show_toast(err, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn ensure_draft_ready(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.snapshot.draft.clone() {
            self.sync_live_draft(live, cx);
            return;
        }
        if !self.draft_seeded && !self.catalog.champion_list.is_empty() {
            self.draft_seeded = true;
            self.draft = create_sample_draft(&self.catalog);
        }
        self.reanalyze_draft(cx);
        self.load_draft_tier_list(cx);
    }

    pub fn sync_live_draft(&mut self, live: DraftState, cx: &mut Context<Self>) {
        self.draft_seeded = true;
        if let Some(local_slot) = live.allies.iter().find(|s| s.is_local_player) {
            if let Some(r) = local_slot.assigned_role {
                self.draft_local_role = r;
                self.draft_active_role = r;
            }
        }
        if live.local_champion.is_some() {
            self.draft_selected_champ = live.local_champion;
        }
        self.draft = live;
        self.reanalyze_draft(cx);
        self.load_draft_tier_list(cx);
        if let Some(cid) = self.draft_selected_champ {
            self.load_draft_build(cid, cx);
        }
    }

    pub fn reanalyze_draft(&mut self, cx: &mut Context<Self>) {
        let draft = self.draft.clone();
        let role = Some(self.draft_active_role);
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.analyze_draft(draft, role).await })
                .await;
            if let Ok(Ok(analyzed)) = res {
                let _ = this.update(cx, |view, cx| {
                    view.draft_analyzed = Some(analyzed);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn load_draft_tier_list(&mut self, cx: &mut Context<Self>) {
        let mode = self.draft.mode;
        let role = if matches!(mode, GameMode::RankedSolo | GameMode::Normal) {
            Some(self.draft_active_role)
        } else {
            None
        };
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move {
                    backend
                        .get_tier_list(TierListFilter {
                            mode,
                            role,
                            rank: RankTier::EmeraldPlus,
                            search: None,
                        })
                        .await
                })
                .await;
            if let Ok(Ok(list)) = res {
                let _ = this.update(cx, |view, cx| {
                    view.draft_tier_entries = list;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn load_draft_build(&mut self, cid: ChampionId, cx: &mut Context<Self>) {
        self.draft_selected_champ = Some(cid);
        self.draft_build_loading = true;
        // Reset per-champion build-sheet selections (same as DraftBuildSheet effect)
        self.draft_sheet_custom_slots = [None; 6];
        self.draft_sheet_contains = None;
        self.draft_sheet_selected_set = 0;
        self.draft_sheet_spell_idx = 0;
        self.draft_sheet_rune_idx = 0;
        self.draft_sheet_rune_tab = crate::models::DraftRuneTab::Recommended;
        self.draft_sheet_custom_perks = None;
        self.draft_sheet_start_idx = 0;
        self.draft_sheet_focused_early = None;
        self.draft_sheet_synced = false;
        self.draft_sheet_sort = crate::models::DraftSheetSort::Pick;
        self.draft_sheet_explorer = crate::models::DraftExplorerMode::Slots;
        let mode = self.draft.mode;
        let role = Some(self.draft_active_role);
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.get_champion_build(cid, mode, role).await })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.draft_build_loading = false;
                if let Ok(Ok(build)) = res {
                    view.draft_build = Some(build);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn assign_draft_target(
        &mut self,
        target: DraftPickerTarget,
        champ: Option<ChampionId>,
        cx: &mut Context<Self>,
    ) {
        match target {
            DraftPickerTarget::AllySlot(idx) => {
                if let Some(slot) = self.draft.allies.get_mut(idx) {
                    slot.champion_id = champ;
                    slot.completed = champ.is_some();
                    if slot.assigned_role == Some(self.draft_active_role) {
                        if let Some(cid) = champ {
                            self.load_draft_build(cid, cx);
                        }
                    }
                }
            }
            DraftPickerTarget::EnemySlot(idx) => {
                if let Some(slot) = self.draft.enemies.get_mut(idx) {
                    slot.champion_id = champ;
                    slot.completed = champ.is_some();
                }
            }
            DraftPickerTarget::AllyBan(idx) => match champ {
                Some(cid) => {
                    if idx < self.draft.ally_bans.len() {
                        self.draft.ally_bans[idx] = cid;
                    } else if self.draft.ally_bans.len() < 5 {
                        self.draft.ally_bans.push(cid);
                    }
                }
                None => {
                    if idx < self.draft.ally_bans.len() {
                        self.draft.ally_bans.remove(idx);
                    }
                }
            },
            DraftPickerTarget::EnemyBan(idx) => match champ {
                Some(cid) => {
                    if idx < self.draft.enemy_bans.len() {
                        self.draft.enemy_bans[idx] = cid;
                    } else if self.draft.enemy_bans.len() < 5 {
                        self.draft.enemy_bans.push(cid);
                    }
                }
                None => {
                    if idx < self.draft.enemy_bans.len() {
                        self.draft.enemy_bans.remove(idx);
                    }
                }
            },
        }
        self.reanalyze_draft(cx);
        cx.notify();
    }

    pub fn load_augment_tier_list(
        &mut self,
        champion_id: Option<ChampionId>,
        cx: &mut Context<Self>,
    ) {
        self.augments.loading = true;
        cx.notify();
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.get_augment_tier_list(champion_id).await })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.augments.loading = false;
                if let Ok(Ok(list)) = res {
                    view.augments.recs = list;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn update_user_config(&mut self, next: UserConfig, cx: &mut Context<Self>) {
        self.tray.set_minimize_to_tray(next.minimize_to_tray);
        self.config = next.clone();
        cx.notify();
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.update_user_config(next).await })
                .await;
            if let Ok(Ok(saved)) = res {
                let _ = this.update(cx, |view, cx| {
                    view.tray.set_minimize_to_tray(saved.minimize_to_tray);
                    view.config = saved;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn toggle_pin_champion(&mut self, cid: ChampionId, cx: &mut Context<Self>) {
        let mut next = self.config.clone();
        let cname = self.catalog.champion_name(cid);
        let msg = if let Some(pos) = next.favorite_champions.iter().position(|&id| id == cid) {
            next.favorite_champions.remove(pos);
            format!("{cname} unpinned")
        } else {
            next.favorite_champions.insert(0, cid);
            format!("{cname} pinned")
        };
        self.update_user_config(next, cx);
        self.show_toast(msg, cx);
    }

    pub fn apply_mock_scenario(&mut self, scenario: MockScenario, cx: &mut Context<Self>) {
        self.mock_scenario = scenario;
        self.active_dialog = None;
        if scenario != MockScenario::AramMayhemInGame {
            self.augments.clear_detected_on_disconnect();
        }
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.apply_mock_scenario(scenario).await })
                .await;
            if let Ok(Ok(snap)) = res {
                let _ = this.update(cx, |view, cx| {
                    view.snapshot = snap.clone();
                    match scenario {
                        MockScenario::AramMayhemInGame => {
                            view.mode = GameMode::AramMayhem;
                            view.augments.champion_filter = Some(ChampionId(222));
                            view.load_augment_tier_list(Some(ChampionId(222)), cx);
                            view.navigate(AppTab::Augments, None, None, cx);
                            view.show_toast("Simulated ARAM Mayhem in-game roll", cx);
                        }
                        MockScenario::RankedChampSelect => {
                            view.mode = GameMode::RankedSolo;
                            if let Some(d) = snap.draft {
                                view.sync_live_draft(d, cx);
                            }
                            view.navigate(AppTab::Draft, None, None, cx);
                            view.show_toast("Simulated Ranked Champ Select", cx);
                        }
                        MockScenario::AramMayhemChampSelect => {
                            view.mode = GameMode::AramMayhem;
                            if let Some(d) = snap.draft {
                                view.sync_live_draft(d, cx);
                            }
                            view.navigate(AppTab::Draft, None, None, cx);
                            view.show_toast("Simulated ARAM Mayhem Draft", cx);
                        }
                        MockScenario::Disconnected => {
                            view.augments.clear_detected_on_disconnect();
                            view.show_toast("Mock off", cx);
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn refresh_lcu_status(&mut self, cx: &mut Context<Self>) {
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move {
                    let lcu = backend.get_lcu_status().await.ok();
                    let fixtures = backend.list_fixtures().await.unwrap_or_default();
                    (lcu, fixtures)
                })
                .await;
            if let Ok((lcu, fixtures)) = res {
                let _ = this.update(cx, |view, cx| {
                    let msg = match &lcu {
                        Some(st) if st.connected => {
                            format!("LCU connected (:{})", st.port.unwrap_or_default())
                        }
                        _ => "League Client not detected".into(),
                    };
                    view.lcu_status = lcu;
                    view.fixtures = fixtures;
                    view.show_toast(msg, cx);
                });
            }
        })
        .detach();
    }

    pub fn refresh_cache(&mut self, cx: &mut Context<Self>) {
        self.settings_refreshing = true;
        cx.notify();
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move {
                    let st = backend.initialize_catalog(true).await?;
                    let cat = backend.get_catalog().await?;
                    Ok::<_, String>((st, cat))
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| {
                view.settings_refreshing = false;
                match res {
                    Ok((status, cat)) => {
                        let patch = status.patch.clone();
                        view.cache_status = Some(status);
                        view.catalog = CatalogIndex::from_static(&cat);
                        view.show_toast(format!("Catalog refreshed ({patch})"), cx);
                    }
                    Err(err) => view.show_toast(format!("Refresh failed: {err}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn record_fixture(&mut self, cx: &mut Context<Self>) {
        let label = self
            .settings_fixture_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let name = if label.is_empty() { None } else { Some(label) };
        self.settings_recording = true;
        cx.notify();
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move {
                    let saved = backend.record_fixture(name).await?;
                    let list = backend.list_fixtures().await.unwrap_or_default();
                    Ok::<_, String>((saved, list))
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| {
                view.settings_recording = false;
                match res {
                    Ok((saved, list)) => {
                        view.fixtures = list;
                        view.show_toast(format!("Recorded: {}", saved.name), cx);
                    }
                    Err(err) => view.show_toast(format!("Record failed: {err}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn replay_fixture(&mut self, id: String, cx: &mut Context<Self>) {
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.replay_fixture(id).await })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| match res {
                Ok(snap) => {
                    view.snapshot = snap.clone();
                    if let Some(d) = snap.draft {
                        view.sync_live_draft(d, cx);
                        view.navigate(AppTab::Draft, None, None, cx);
                    }
                    view.show_toast("Fixture replayed", cx);
                }
                Err(err) => view.show_toast(format!("Replay failed: {err}"), cx),
            });
        })
        .detach();
    }

    pub fn launch_overlay(&mut self, cx: &mut Context<Self>) {
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.launch_overlay().await })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| match res {
                Ok(msg) => {
                    view.overlay_running = true;
                    view.show_toast(msg, cx);
                }
                Err(err) => view.show_toast(err, cx),
            });
        })
        .detach();
    }

    pub fn stop_overlay(&mut self, cx: &mut Context<Self>) {
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.stop_overlay().await })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| match res {
                Ok(msg) => {
                    view.overlay_running = false;
                    view.show_toast(msg, cx);
                }
                Err(err) => view.show_toast(err, cx),
            });
        })
        .detach();
    }

    pub fn toggle_overlay_lock(&mut self, cx: &mut Context<Self>) {
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.toggle_overlay_click_through().await })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| match res {
                Ok(locked) => {
                    view.overlay_click_through = locked;
                    view.show_toast("Toggled overlay click-through", cx);
                }
                Err(err) => view.show_toast(err, cx),
            });
        })
        .detach();
    }

    fn spawn_tray_listener(
        &self,
        mut rx: tokio::sync::mpsc::UnboundedReceiver<TrayCommand>,
        cx: &mut Context<Self>,
    ) {
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            loop {
                let next_cmd = rt
                    .spawn(async move {
                        let cmd = rx.recv().await;
                        (cmd, rx)
                    })
                    .await;
                let Ok((Some(cmd), next_rx)) = next_cmd else {
                    break;
                };
                rx = next_rx;
                let alive = this.update(cx, |view, cx| match cmd {
                    TrayCommand::ShowWindow => {
                        cx.notify();
                    }
                    TrayCommand::CheckForUpdates => {
                        view.navigate(AppTab::Settings, None, None, cx);
                        view.check_for_updates(cx);
                    }
                    TrayCommand::Quit => {
                        view.quit_app(cx);
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn quit_app(&mut self, cx: &mut Context<Self>) {
        self.tray.set_allow_close(true);
        self.tray.destroy();
        self.backend.shutdown_overlay_sync();
        cx.quit();
    }

    pub fn check_for_updates_on_startup(&mut self, cx: &mut Context<Self>) {
        if cfg!(test)
            || std::env::var("DIFF_NO_AUTO_UPDATE")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false)
        {
            return;
        }
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.check_for_updates().await })
                .await
                .unwrap_or_else(|e| UpdateStatus::Error(e.to_string()));
            let _ = this.update(cx, |view, cx| {
                match &res {
                    UpdateStatus::Available {
                        version,
                        download_url,
                        ..
                    } => {
                        let can_self_update = download_url.is_some();
                        let version = version.clone();
                        view.update_state.status = res;
                        if view.config.auto_update && can_self_update {
                            view.show_toast(format!("Updating diff to v{version}…"), cx);
                            view.download_and_install_update(cx);
                        } else {
                            view.show_toast(format!("Update v{version} available"), cx);
                        }
                    }
                    UpdateStatus::UpToDate => {
                        view.update_state.status = UpdateStatus::UpToDate;
                    }
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn check_for_updates(&mut self, cx: &mut Context<Self>) {
        self.update_state.status = UpdateStatus::Checking;
        cx.notify();
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.check_for_updates().await })
                .await
                .unwrap_or_else(|e| UpdateStatus::Error(e.to_string()));
            let _ = this.update(cx, |view, cx| {
                let toast_msg = match &res {
                    UpdateStatus::UpToDate => Some("You're on the latest version".to_string()),
                    UpdateStatus::Available { version, .. } => Some(format!(
                        "Update v{version} available — click Install & Restart"
                    )),
                    UpdateStatus::Error(e) => Some(e.clone()),
                    _ => None,
                };
                view.update_state.status = res;
                if let Some(m) = toast_msg {
                    view.show_toast(m, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn download_and_install_update(&mut self, cx: &mut Context<Self>) {
        let UpdateStatus::Available {
            version,
            download_url,
            signature_url,
            asset_name,
            is_installer,
            ..
        } = self.update_state.status.clone()
        else {
            return;
        };

        let Some(url) = download_url else {
            self.show_toast(
                "No signed Windows release asset found for this version.",
                cx,
            );
            return;
        };
        let asset = asset_name.unwrap_or_else(|| {
            if is_installer {
                format!("diff-{version}-setup.exe")
            } else {
                format!("diff-{version}-windows-x86_64-portable.zip")
            }
        });

        self.update_state.status = UpdateStatus::Downloading {
            version: version.clone(),
            progress: 0,
        };
        cx.notify();

        let (prog_tx, mut prog_rx) = tokio::sync::mpsc::unbounded_channel::<u8>();
        let rt = self.rt.clone();
        let rt_prog = self.rt.clone();
        let ver_for_prog = version.clone();

        cx.spawn(async move |this, cx| {
            loop {
                let next = rt_prog
                    .spawn(async move {
                        let p = prog_rx.recv().await;
                        (p, prog_rx)
                    })
                    .await;
                let Ok((Some(pct), next_rx)) = next else {
                    break;
                };
                prog_rx = next_rx;
                let alive = this.update(cx, |view, cx| {
                    if matches!(view.update_state.status, UpdateStatus::Downloading { .. }) {
                        view.update_state.status = UpdateStatus::Downloading {
                            version: ver_for_prog.clone(),
                            progress: pct,
                        };
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();

        let backend = Arc::clone(&self.backend);
        cx.spawn(async move |this, cx| {
            let dl_res = rt
                .spawn(async move {
                    crate::updater::download_and_verify_update(
                        &url,
                        signature_url.as_deref(),
                        &asset,
                        move |pct| {
                            let _ = prog_tx.send(pct);
                        },
                    )
                    .await
                })
                .await
                .unwrap_or_else(|e| Err(format!("Download task failed: {e}")));

            match dl_res {
                Ok(path) => {
                    // Request coordinated shutdown of diff-service & diff-overlay before applying update.
                    if backend.is_remote_service() {
                        let _ = rt
                            .spawn({
                                let backend = Arc::clone(&backend);
                                async move { backend.shutdown_service().await }
                            })
                            .await;
                    }
                    let _ = this.update(cx, |view, cx| {
                        view.update_state.status = UpdateStatus::Installing {
                            version: version.clone(),
                        };
                        view.show_toast(
                            format!("Installing verified v{version} and restarting…"),
                            cx,
                        );
                        cx.notify();

                        view.backend.shutdown_overlay_sync();
                        match crate::updater::launch_self_update(&path, is_installer) {
                            Ok(()) => {
                                view.tray.set_allow_close(true);
                                view.tray.destroy();
                                cx.quit();
                            }
                            Err(err) => {
                                view.update_state.status = UpdateStatus::Error(err.clone());
                                view.show_toast(err, cx);
                                cx.notify();
                            }
                        }
                    });
                }
                Err(err) => {
                    let _ = this.update(cx, |view, cx| {
                        view.update_state.status = UpdateStatus::Error(err.clone());
                        view.show_toast(err, cx);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub fn submit_feedback(&mut self, cx: &mut Context<Self>) {
        let trimmed = self.feedback.message.trim().to_string();
        if trimmed.is_empty() {
            self.feedback.error = Some("Please describe your feedback first.".into());
            cx.notify();
            return;
        }
        self.feedback.submitting = true;
        self.feedback.error = None;
        let sub = FeedbackSubmission {
            category: self.feedback.category,
            message: trimmed,
            author: {
                let a = self.feedback.author.trim();
                if a.is_empty() {
                    None
                } else {
                    Some(a.to_string())
                }
            },
            include_diagnostics: self.feedback.include_diagnostics,
        };
        cx.notify();

        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.submit_feedback(sub).await })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| {
                view.feedback.submitting = false;
                match res {
                    Ok(()) => {
                        view.feedback.sent = true;
                        view.feedback.message.clear();
                        view.active_dialog = None;
                        view.show_toast("Feedback sent to Discord", cx);
                    }
                    Err(err) => {
                        view.feedback.error = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn is_any_text_input_focused(&self, window: &Window, cx: &Context<Self>) -> bool {
        [
            &self.tl_search_input,
            &self.champ_matchup_input,
            &self.draft_search_input,
            &self.augments_search_input,
            &self.settings_fixture_input,
            &self.settings_meta_url_input,
            &self.settings_webhook_input,
            &self.palette_input,
            &self.feedback_author_input,
            &self.feedback_msg_input,
        ]
        .iter()
        .any(|inp| inp.read(cx).focus_handle(cx).is_focused(window))
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let mods = &event.keystroke.modifiers;

        // Global Ctrl/Cmd + K toggles Command Palette
        if (mods.control || mods.platform) && key.eq_ignore_ascii_case("k") {
            if self.palette_mode == Some(PaletteMode::Find) {
                self.close_palette(window, cx);
            } else {
                self.open_palette(PaletteMode::Find, window, cx);
            }
            cx.stop_propagation();
            return;
        }

        // Command Palette keyboard navigation (Up / Down / Enter / Escape)
        if let Some(pmode) = self.palette_mode {
            let items = build_palette_items(
                &self.catalog,
                pmode,
                &self.config.favorite_champions,
                &self.palette_query,
            );
            match key {
                "escape" => {
                    self.close_palette(window, cx);
                    cx.stop_propagation();
                    return;
                }
                "down" if !items.is_empty() => {
                    self.palette_active_idx = (self.palette_active_idx + 1) % items.len();
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                "up" if !items.is_empty() => {
                    self.palette_active_idx =
                        (self.palette_active_idx + items.len() - 1) % items.len();
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                "enter" => {
                    self.confirm_palette_selection(window, cx);
                    cx.stop_propagation();
                    return;
                }
                _ => return,
            }
        }

        // Close open modal dialog on Escape
        if key == "escape" && self.active_dialog.is_some() {
            self.active_dialog = None;
            window.focus(&self.root_focus, cx);
            cx.stop_propagation();
            cx.notify();
            return;
        }

        let cur_tab = self.nav.current().tab;
        let tl_search_focused = self
            .tl_search_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);

        // Tier List specific Escape / `/` / Enter behavior (Stage 1 contract)
        if cur_tab == AppTab::TierList && self.active_dialog.is_none() {
            if key == "escape" {
                let action = self
                    .tl_model
                    .handle_escape(tl_search_focused, &self.catalog);
                match action {
                    EscapeAction::ClosedMenu => {
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                    EscapeAction::ClearedSearch => {
                        self.tl_search_input
                            .update(cx, |s, cx| s.set_value("", window, cx));
                        self.reset_tl_scroll();
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                    EscapeAction::BlurSearch => {
                        window.focus(&self.root_focus, cx);
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                    EscapeAction::Nothing => {}
                }
            }
            if key == "/" && !mods.control && !mods.platform && !mods.alt && !tl_search_focused {
                self.tl_model.open_menu = None;
                self.tl_search_input.update(cx, |s, cx| {
                    s.focus(window, cx);
                    s.select_all(window, cx);
                });
                cx.stop_propagation();
                cx.notify();
                return;
            }
            if key == "enter" && tl_search_focused && !self.tl_model.rows.is_empty() {
                if let Some(evt) = self.tl_model.select_first_result() {
                    self.open_champion_from_tierlist(evt, cx);
                    cx.stop_propagation();
                    return;
                }
            }
        }

        if key == "escape" && self.champ_mode_menu_open {
            self.champ_mode_menu_open = false;
            cx.stop_propagation();
            cx.notify();
            return;
        }

        let any_input = self.is_any_text_input_focused(window, cx);
        if any_input || self.active_dialog.is_some() {
            return;
        }

        // Global non-editing shortcuts: `?`, `Alt+Left/Right`, `Alt+1..4`
        if key == "?" || (mods.shift && key == "/") {
            self.active_dialog = Some(ActiveDialog::Shortcuts);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if mods.alt && key == "left" {
            if self.nav.back() {
                let cur = self.nav.current();
                if cur.tab == AppTab::Champion {
                    self.load_champion_build(cur.champion_id, self.mode, cur.role, cx);
                }
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        if mods.alt && key == "right" {
            if self.nav.forward() {
                let cur = self.nav.current();
                if cur.tab == AppTab::Champion {
                    self.load_champion_build(cur.champion_id, self.mode, cur.role, cx);
                }
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        if mods.alt {
            let target = match key {
                "1" => Some(AppTab::TierList),
                "2" => Some(AppTab::Champion),
                "3" => Some(AppTab::Draft),
                "4" => Some(AppTab::Augments),
                _ => None,
            };
            if let Some(tab) = target {
                self.navigate(tab, None, None, cx);
                cx.stop_propagation();
            }
        }
    }
}

impl Render for DiffDesktopShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for evicted in self.image_cache.take_evicted_gpu_images() {
            let _ = window.drop_image(evicted);
        }

        let vp_w = f32::from(window.viewport_size().width);
        let vp_h = f32::from(window.viewport_size().height);
        self.last_height = vp_h;
        if (vp_w >= 1400.0) != (self.last_width >= 1400.0) {
            self.last_width = vp_w;
            let (hour, _) = current_local_hour_and_next_tick_ms();
            let (_, stale) = self.scene.sync(hour, vp_w >= 1400.0);
            for old in stale {
                let _ = window.drop_image(old);
            }
        } else {
            self.last_width = vp_w;
        }

        let cur = self.nav.current();
        let show_draft_banner = !(cur.tab == AppTab::Draft && self.snapshot.draft.is_some());

        div()
            .id("diff-desktop-root")
            .track_focus(&self.root_focus)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(c(SURFACE_0))
            .text_color(c(TEXT_PRIMARY))
            .font_family(FONT_SANS)
            .on_key_down(cx.listener(Self::handle_key_down))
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
