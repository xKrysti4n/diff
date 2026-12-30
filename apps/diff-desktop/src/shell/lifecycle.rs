use std::sync::Arc;
use std::time::Duration;

use diff_graphics::current_local_hour_and_next_tick_ms;
use diff_types::{AppEvent, AppPhase, LcuStatus, MockScenario};
use diff_ui::{
    ACCENT_GOLD, ACCENT_RED, FONT_MONO, SURFACE_1, SURFACE_2, SURFACE_3, TEXT_PRIMARY,
    TEXT_SECONDARY, border_high, c, c_alpha,
};
use gpui::prelude::*;
use gpui::{Context, Window, div, px};
use tracing::info;

use crate::data::{CatalogIndex, ServiceConnectionState};
use crate::models::AppTab;
use crate::shell::DiffDesktopShell;
use crate::tray::TrayCommand;

impl DiffDesktopShell {
    pub(super) fn spawn_image_cache_listener(&self, cx: &mut Context<Self>) {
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

    pub(super) fn schedule_minute_scene_refresh(&self, window: &Window, cx: &mut Context<Self>) {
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

    pub(super) fn refresh_scene(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (hour, _) = current_local_hour_and_next_tick_ms();
        let motion_secs = self.patyna_backdrop.read(cx).current_motion_secs();
        let (changed, stale) = self.scene.sync_with_motion(hour, motion_secs, false);
        for old in stale {
            let _ = window.drop_image(old);
        }
        if changed {
            let prepared = Arc::clone(&self.scene.prepared);
            self.patyna_backdrop.update(cx, |backdrop, cx| {
                backdrop.set_prepared(prepared, cx);
            });
            cx.notify();
        }
    }

    pub(super) fn sync_patyna_motion(&self, window: &Window, cx: &mut Context<Self>) {
        let on_patyna = matches!(
            self.nav.current().tab,
            AppTab::TierList | AppTab::Champion | AppTab::Draft
        );
        self.patyna_backdrop.update(cx, |backdrop, cx| {
            backdrop.sync_activity(on_patyna, window, cx);
        });
    }

    pub(super) fn bootstrap_data(&mut self, window: &Window, cx: &mut Context<Self>) {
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

                            if view.tl_model.apply_response(seq, entries, &view.catalog)
                                && !view.logged_first_ready
                            {
                                view.logged_first_ready = true;
                                info!(
                                    elapsed_ms = view.started_at.elapsed().as_millis(),
                                    rows = view.tl_model.rows.len(),
                                    patch = %view.catalog.patch,
                                    "Tier List interactive"
                                );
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
                            if !explicit_tab && let Some(saved) = saved_nav {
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

                            // Hydrate active live session immediately even if on another tab
                            if let Some(live_draft) = view.snapshot.draft.clone() {
                                view.sync_live_draft(live_draft, cx);
                            } else if let Some(live_game) = view.snapshot.live_game.clone() {
                                view.sync_live_ingame(&live_game, cx);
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

    pub(super) fn spawn_connection_state_listener(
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
            message: "Retrying connection to diff-serviceâ€¦".into(),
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

    pub(super) fn render_service_status_banner(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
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
                let prev_phase = self.snapshot.phase;
                self.snapshot.phase = phase;
                if let Some(ref mut lcu) = self.lcu_status {
                    lcu.phase = phase;
                }
                if phase != AppPhase::ChampSelect {
                    self.snapshot.draft = None;
                }
                if phase != AppPhase::InGame {
                    self.snapshot.live_game = None;
                }
                if matches!(phase, AppPhase::Disconnected | AppPhase::Lobby) {
                    self.augments.clear_detected_on_disconnect();
                    if matches!(prev_phase, AppPhase::ChampSelect | AppPhase::InGame) {
                        self.clear_live_draft_session(cx);
                    }
                }
            }
            AppEvent::DraftUpdated(draft) => {
                let entering_champ_select =
                    self.snapshot.phase != AppPhase::ChampSelect && !self.draft_live_session_active;
                self.snapshot.phase = AppPhase::ChampSelect;
                self.snapshot.draft = Some(draft.clone());
                self.snapshot.live_game = None;
                self.sync_live_draft(draft, cx);
                // Smoothly bring the player into Draft on a new Champ Select pop unless they
                // are busy in Settings or an open modal/palette.
                if entering_champ_select
                    && self.nav.current().tab != AppTab::Settings
                    && self.nav.current().tab != AppTab::Draft
                    && self.active_dialog.is_none()
                    && self.palette_mode.is_none()
                {
                    self.navigate(AppTab::Draft, None, None, cx);
                }
            }
            AppEvent::LiveGameTick(live) => {
                self.snapshot.phase = AppPhase::InGame;
                self.snapshot.draft = None;
                self.snapshot.live_game = Some(live.clone());
                self.sync_live_ingame(&live, cx);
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

    // â”€â”€ BACKEND OPERATIONS â”€â”€

    pub(super) fn spawn_tray_listener(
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
}
