use std::sync::Arc;

use diff_types::{
    AppPhase, ChampionId, DraftState, FeedbackSubmission, GameMode, MockScenario, RankTier, Role,
    RunePageSetup, TierListFilter, UserConfig,
};
use gpui::{Context, point, px};

use crate::data::{CatalogIndex, UpdateStatus};
use crate::models::{AppTab, ChampionTab, DraftPickerTarget, create_sample_draft};
use crate::shell::DiffDesktopShell;

impl DiffDesktopShell {
    fn is_update_blocked_by_game(&self) -> bool {
        matches!(
            self.snapshot.phase,
            AppPhase::InGame | AppPhase::ChampSelect
        )
    }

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
        if let Some(local_slot) = live.allies.iter().find(|s| s.is_local_player)
            && let Some(r) = local_slot.assigned_role
        {
            self.draft_local_role = r;
            self.draft_active_role = r;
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
                    if slot.assigned_role == Some(self.draft_active_role)
                        && let Some(cid) = champ
                    {
                        self.load_draft_build(cid, cx);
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
                            view.show_toast(format!("Updating diff to v{version}â€¦"), cx);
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
                        "Update v{version} available â€” click Install & Restart"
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
                    let apply_now = this
                        .update(cx, |view, cx| {
                            if view.is_update_blocked_by_game() {
                                view.update_state.status = UpdateStatus::Installing {
                                    version: version.clone(),
                                };
                                view.show_toast(
                                    format!(
                                        "Update v{version} ready - installing after the match"
                                    ),
                                    cx,
                                );
                                cx.notify();
                                false
                            } else {
                                view.update_state.status = UpdateStatus::Installing {
                                    version: version.clone(),
                                };
                                view.show_toast(
                                    format!("Installing verified v{version} and restarting..."),
                                    cx,
                                );
                                cx.notify();
                                true
                            }
                        })
                        .unwrap_or(false);

                    let mut should_apply = apply_now;
                    while !should_apply {
                        let wait = rt.spawn(async {
                            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                        });
                        if wait.await.is_err() {
                            return;
                        }
                        match this.update(cx, |view, cx| {
                            if view.is_update_blocked_by_game() {
                                false
                            } else {
                                view.update_state.status = UpdateStatus::Installing {
                                    version: version.clone(),
                                };
                                view.show_toast(
                                    format!(
                                        "Match ended - installing verified v{version} and restarting..."
                                    ),
                                    cx,
                                );
                                cx.notify();
                                true
                            }
                        }) {
                            Ok(true) => {
                                should_apply = true;
                            }
                            Ok(false) => continue,
                            Err(_) => return,
                        }
                    }

                    let launched = matches!(
                        this.update(cx, |view, cx| -> Result<(), ()> {
                            view.backend.shutdown_overlay_sync();
                            match crate::updater::launch_self_update(&path, is_installer) {
                                Ok(()) => {
                                    view.tray.set_allow_close(true);
                                    Ok(())
                                }
                                Err(err) => {
                                    view.update_state.status = UpdateStatus::Error(err.clone());
                                    view.show_toast(err, cx);
                                    cx.notify();
                                    Err(())
                                }
                            }
                        }),
                        Ok(Ok(()))
                    );
                    if !launched {
                        return;
                    }

                    // The updater is already waiting for this process to exit; now stop the
                    // companion service/overlay gracefully before closing the desktop window.
                    if backend.is_remote_service() {
                        let _ = rt
                            .spawn({
                                let backend = Arc::clone(&backend);
                                async move { backend.shutdown_service().await }
                            })
                            .await;
                    }
                    let _ = this.update(cx, |view, cx| {
                        view.tray.set_allow_close(true);
                        view.tray.destroy();
                        cx.quit();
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
}
