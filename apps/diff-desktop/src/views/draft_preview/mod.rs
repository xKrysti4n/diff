//! Standalone, opt-in draft usability prototype. All lobby events and statistics are fixtures.
//! The real Builds editor owns rune, spell, skill popup and item interactions.
mod fixture;
mod layout;
mod picks;

use std::{collections::HashMap, rc::Rc, sync::Arc, time::Duration};

use crate::{
    data::{CatalogIndex, LocalCoreDataService, ViewStyle},
    models::{AppTab, DraftSetupTab},
    shell::{DiffDesktopShell, ShellLaunchOptions},
    views::builds::{
        model::{BuildHistorySnapshot, build_choices},
        overview::OverviewRenderCtx,
    },
};
use diff_graphics::image_cache::{
    DEFAULT_MAX_DECODED_BYTES, DEFAULT_MAX_GPU_BYTES, SharedImageCache,
};
use diff_types::{ChampionId, StaticCatalog};
use diff_ui::*;
use fixture::{Lobby, PICKS, Stage, preset};
use gpui::{
    AnyElement, Application, Context, Entity, ScrollHandle, SharedString, Window, WindowBounds,
    WindowOptions, bounds, div, point, prelude::*, px, relative, size,
};
use gpui_component::{Root, scroll::Scrollbar};
use gpui_platform_windows::WindowsPlatform;

struct Preview {
    production_view: bool,
    shell: Entity<DiffDesktopShell>,
    catalog: StaticCatalog,
    lobby: Lobby,
    builds: bool,
    pool: bool,
    counter: bool,
    sort: usize,
    scroll: ScrollHandle,
    drafts: HashMap<(usize, Option<usize>), BuildHistorySnapshot>,
    initial: BuildHistorySnapshot,
}

impl Preview {
    fn new(
        catalog: StaticCatalog,
        rt: tokio::runtime::Handle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let shell = cx.new(|cx| {
            let mut s = DiffDesktopShell::with_startup(
                Arc::new(LocalCoreDataService::for_testing()),
                rt,
                SharedImageCache::new(DEFAULT_MAX_DECODED_BYTES, DEFAULT_MAX_GPU_BYTES),
                ShellLaunchOptions {
                    initial_tab: AppTab::Draft,
                    initial_view: ViewStyle::Board,
                    initial_champion: None,
                    on_champion_selected: None,
                },
                window,
                cx,
                false,
            );
            s.catalog = CatalogIndex::from_static(&catalog);
            s
        });
        cx.observe(&shell, |_, _, cx| cx.notify()).detach();
        let initial = shell.read(cx).champ_snapshot();
        let mut p = Self {
            production_view: std::env::var_os("DIFF_PREVIEW_PRODUCTION").is_some(),
            shell,
            catalog,
            lobby: Lobby::default(),
            builds: false,
            pool: false,
            counter: false,
            sort: 0,
            scroll: ScrollHandle::new(),
            drafts: HashMap::new(),
            initial,
        };
        if p.production_view {
            p.shell.update(cx, |s, cx| {
                s.draft = crate::models::create_sample_draft(&s.catalog);
                s.draft_local_role = diff_types::Role::Mid;
                s.draft_active_role = s.draft_local_role;
                s.draft_phase_tab = crate::models::DraftPhaseTab::Pick;
                s.reanalyze_draft(cx);
                s.load_draft_tier_list(cx);
            });
        } else {
            p.load(cx);
        }
        p
    }
    fn key(&self) -> (usize, Option<usize>) {
        (
            self.lobby.selected,
            self.counter.then_some(self.lobby.rival),
        )
    }
    fn save(&mut self, cx: &Context<Self>) {
        self.drafts
            .insert(self.key(), self.shell.read(cx).champ_snapshot());
    }
    fn load(&mut self, cx: &mut Context<Self>) {
        let snapshot = self
            .drafts
            .get(&self.key())
            .unwrap_or(&self.initial)
            .clone();
        let build = preset(self.lobby, &self.catalog.patch, self.counter);
        self.shell.update(cx, |s, _| {
            s.draft_build = Some(build);
            s.champ_restore(snapshot);
            s.champ_undo_stack.clear();
            s.champ_redo_stack.clear();
            s.draft_sheet_synced = false;
            s.draft_setup_tab = DraftSetupTab::Overview;
        });
    }
    fn pick(&mut self, i: usize, cx: &mut Context<Self>) {
        if self.lobby.stage == Stage::Bans {
            self.lobby.banned = i;
            if self.lobby.selected == i {
                self.save(cx);
                self.lobby.selected = usize::from(i == 0);
                self.load(cx)
            }
        } else if !self.lobby.locked && self.lobby.selected != i {
            self.save(cx);
            self.lobby.selected = i;
            self.load(cx);
        }
        cx.notify();
    }
    fn stage(&mut self, step: Option<Stage>, cx: &mut Context<Self>) {
        let old = self.key();
        self.save(cx);
        let was_locked = self.lobby.locked;
        if let Some(stage) = step {
            self.lobby.jump(stage)
        } else {
            self.lobby.advance()
        }
        if self.lobby.opponent().is_none() {
            self.counter = false
        }
        if step.is_some() && self.lobby.opponent().is_some() && !was_locked {
            self.counter = true
        }
        if step.is_none()
            && !was_locked
            && self.lobby.locked
            && self.lobby.opponent().is_some()
            && !self.builds
            && self.shell.read(cx).champ_snapshot() == self.initial
        {
            self.counter = true
        }
        if self.key() != old {
            self.load(cx)
        }
        if !self.lobby.locked || !was_locked {
            self.builds = self.lobby.locked;
            self.shell
                .update(cx, |s, _| s.draft_setup_tab = DraftSetupTab::Overview);
            self.scroll = ScrollHandle::new();
        }
        self.sort = 0;
        self.pool = false;
        cx.notify();
    }
    fn name(&self, id: u32, cx: &Context<Self>) -> String {
        self.shell
            .read(cx)
            .catalog
            .champions
            .get(&ChampionId(id))
            .map(|ch| ch.name.clone())
            .unwrap_or_else(|| {
                if id == 0 {
                    "Open".into()
                } else {
                    format!("#{id}")
                }
            })
    }
    fn icon(&self, id: u32, sz: f32, cx: &Context<Self>) -> AnyElement {
        let s = self.shell.read(cx);
        let ch = s.catalog.champions.get(&ChampionId(id));
        if id == 0 {
            return div()
                .size(px(sz))
                .rounded(px(6.))
                .bg(c(PATYNA_SURFACE))
                .flex()
                .items_center()
                .justify_center()
                .text_color(c(PATYNA_TEXT_MUTED))
                .child("–")
                .into_any_element();
        }
        game_icon(
            &s.image_cache,
            &s.rt,
            ch.map(|v| v.icon_url.as_str()),
            &self.name(id, cx),
            sz,
            6.,
            patyna_border(),
            true,
            true,
        )
        .into_any_element()
    }
    fn editor(&self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        self.shell.update(cx, |s, cx| {
            let b = s.draft_build.as_ref().expect("preview fixture");
            let mut choices = build_choices(b);
            if let Some(first) = choices.first_mut() {
                first.label = if self.counter {
                    if self.lobby.rival == 0 {
                        "vs Orianna"
                    } else {
                        "vs Yasuo"
                    }
                } else {
                    "Standard"
                };
            }
            let wide = width >= 1130.;
            match s.draft_setup_tab {
                DraftSetupTab::Overview => s.bv_render_overview(
                    OverviewRenderCtx {
                        build: b,
                        choices: &choices,
                        selected_idx: s.champ_selected_core_idx,
                        champ_key: s
                            .catalog
                            .champions
                            .get(&b.champion_id)
                            .map(|c| c.key.as_str()),
                        compact: width < 960.,
                        wide,
                        comparing: false,
                    },
                    cx,
                ),
                DraftSetupTab::Items => s.bv_render_items_tab(b, width < 920., wide, cx),
            }
        })
    }
}

fn catalog() -> StaticCatalog {
    let mut files = std::fs::read_dir(diff_core::app_data_dir().join("cache"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("catalog.json"))
        .filter(|p| p.is_file())
        .collect::<Vec<_>>();
    files.sort_by_key(|f| f.metadata().and_then(|m| m.modified()).ok());
    files
        .iter()
        .rev()
        .find_map(|f| serde_json::from_slice(&std::fs::read(f).ok()?).ok())
        .unwrap_or_else(diff_core::fallback_catalog)
}

pub fn run() -> anyhow::Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build()?;
    let handle = rt.handle().clone();
    let catalog = catalog();
    let capture = std::env::var_os("DIFF_PREVIEW_CAPTURE").map(std::path::PathBuf::from);
    let dimensions = std::env::var("DIFF_WINDOW_SIZE")
        .ok()
        .and_then(|raw| {
            let (w, h) = raw.split_once('x')?;
            Some((w.parse::<u16>().ok()?, h.parse::<u16>().ok()?))
        })
        .unwrap_or((1360, 860));
    Application::with_platform(Rc::new(WindowsPlatform::new(false)?))
        .with_assets(DiffAssets)
        .run(move |cx| {
            gpui_component::init(cx);
            load_fonts(cx);
            apply_obsidian_theme(cx);
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds(
                    point(px(32.), px(28.)),
                    size(px(dimensions.0 as f32), px(dimensions.1 as f32)),
                ))),
                window_min_size: Some(size(px(1040.), px(680.))),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("diff  ·  Draft preview".into()),
                    ..Default::default()
                }),
                focus: capture.is_none(),
                show: capture.is_none(),
                ..Default::default()
            };
            cx.spawn(async move |cx| {
                let view = Rc::new(std::cell::OnceCell::new());
                let created = view.clone();
                let win = cx
                    .open_window(options, move |w, cx| {
                        let p = cx.new(|cx| Preview::new(catalog, handle, w, cx));
                        let _ = created.set(p.clone());
                        cx.new(|cx| Root::new(p, w, cx))
                    })
                    .await?;
                if let Some(path) = capture {
                    win.update(cx, |_, w, _| {
                        w.resize(size(px(dimensions.0 as f32), px(dimensions.1 as f32)))
                    })?;
                    let p = view.get().expect("preview created");
                    for key in [
                        "picks", "first", "locked", "mid", "counter", "skills", "items",
                        "scrolled", "final", "game", "recap", "bans",
                    ] {
                        p.update(cx, |p, cx| {
                            if p.production_view {
                                use crate::models::DraftPhaseTab;
                                p.shell.update(cx, |s, cx| {
                                    s.draft_phase_tab = match key {
                                        "bans" => DraftPhaseTab::Ban,
                                        "counter" | "skills" | "items" | "scrolled" | "final" => {
                                            DraftPhaseTab::Build
                                        }
                                        "game" | "recap" => DraftPhaseTab::InGame,
                                        _ => DraftPhaseTab::Pick,
                                    };
                                    s.draft_setup_tab = if matches!(key, "items" | "scrolled") {
                                        DraftSetupTab::Items
                                    } else {
                                        DraftSetupTab::Overview
                                    };
                                    s.champ_skill_popup_pinned = key == "skills";
                                    cx.notify();
                                });
                                return;
                            }
                            match key {
                                "first" => p.stage(Some(Stage::First), cx),
                                "locked" => p.stage(None, cx),
                                "mid" => p.stage(None, cx),
                                "counter" => {
                                    p.stage(None, cx);
                                    p.choose_preset(true, cx)
                                }
                                "bans" => p.stage(Some(Stage::Bans), cx),
                                "recap" => p.switch_tab(0, cx),
                                "skills" => {
                                    p.shell.update(cx, |s, _| s.champ_skill_popup_pinned = true)
                                }
                                "items" => p.switch_tab(2, cx),
                                "scrolled" => {
                                    p.scroll.set_offset(point(px(0.), -p.scroll.max_offset().y))
                                }
                                "final" => {
                                    p.stage(None, cx);
                                    p.switch_tab(1, cx)
                                }
                                "game" => p.stage(None, cx),
                                _ => {}
                            }
                            cx.notify();
                        });
                        cx.update_window(win.into(), |_, w, cx| {
                            w.refresh();
                            w.draw(cx).clear(cx)
                        })?;
                        cx.background_executor()
                            .timer(Duration::from_millis(if key == "picks" {
                                1900
                            } else {
                                550
                            }))
                            .await;
                        let image = cx.update_window(win.into(), |_, w, cx| {
                            w.refresh();
                            w.draw(cx).clear(cx);
                            w.render_to_image()
                        })??;
                        let file = path.join(format!("{key}.png"));
                        cx.background_executor()
                            .spawn(async move { image.save(file) })
                            .await?;
                    }
                    cx.update(|cx| cx.quit());
                }
                Ok::<_, anyhow::Error>(())
            })
            .detach_and_log_err(cx);
        });
    Ok(())
}
