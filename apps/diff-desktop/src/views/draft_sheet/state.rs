use std::collections::HashSet;

use diff_types::{ItemId, ItemSetStat, RuneId};
use gpui::Context;

use crate::models::{DraftRuneTab, build_draft_rune_options, ensure_core_sets, map_set_to_slots};
use crate::shell::DiffDesktopShell;

impl DiffDesktopShell {
    fn draft_sheet_active_setup(&self) -> Option<diff_types::RunePageSetup> {
        let build = self.draft_build.as_ref()?;
        let all = build_draft_rune_options(build, &self.catalog);
        let displayed: Vec<_> = if self.draft_sheet_rune_tab == DraftRuneTab::Recommended {
            let recs: Vec<_> = all.iter().filter(|r| r.recommended).cloned().collect();
            if recs.is_empty() { all.clone() } else { recs }
        } else {
            all.clone()
        };
        let idx = if self.draft_sheet_rune_idx < displayed.len() {
            self.draft_sheet_rune_idx
        } else {
            0
        };
        let opt = displayed.get(idx).cloned().or_else(|| all.first().cloned());
        match opt {
            Some(opt) => {
                let mut setup = opt.setup;
                if let Some(custom) = &self.draft_sheet_custom_perks {
                    setup.selected_perk_ids = custom.clone();
                }
                Some(setup)
            }
            None => Some(build.runes.clone()),
        }
    }

    pub(super) fn draft_sheet_active_slots(&self) -> [Option<ItemId>; 6] {
        let Some(build) = self.draft_build.as_ref() else {
            return [None; 6];
        };
        let all_sets = ensure_core_sets(build);
        let set_size = if self.draft_sheet_set_size == 0 {
            3
        } else {
            self.draft_sheet_set_size
        };
        let exact: Vec<ItemSetStat> = all_sets
            .iter()
            .filter(|s| s.items.len() == set_size)
            .cloned()
            .collect();
        let sets = if exact.is_empty() { all_sets } else { exact };
        let idx = if self.draft_sheet_selected_set < sets.len() {
            self.draft_sheet_selected_set
        } else {
            0
        };
        let mut boot_candidates: Vec<ItemId> = build.items.boots.to_vec();
        boot_candidates.extend(build.analytics.boots.iter().filter_map(|b| b.item_id));
        let mut slots = match sets.get(idx) {
            Some(set) => {
                let ids: Vec<ItemId> = set.items.iter().map(|x| x.item_id).collect();
                map_set_to_slots(&ids, &boot_candidates)
            }
            None => {
                let mut ids: Vec<ItemId> = build.items.boots.iter().take(1).copied().collect();
                ids.extend(build.items.core.iter().copied());
                map_set_to_slots(&ids, &boot_candidates)
            }
        };
        for (i, custom) in self.draft_sheet_custom_slots.iter().enumerate() {
            if let Some(v) = custom {
                slots[i] = *v;
            }
        }
        slots
    }
}

pub(super) fn cx_items(this: &DiffDesktopShell) -> Vec<Option<ItemId>> {
    // Collect all item ids from the active build's core sets (for the "Contains" cycler)
    let Some(build) = this.draft_build.as_ref() else {
        return Vec::new();
    };
    let all = ensure_core_sets(build);
    let size = if this.draft_sheet_set_size == 0 {
        3
    } else {
        this.draft_sheet_set_size
    };
    let exact: Vec<ItemSetStat> = all
        .iter()
        .filter(|s| s.items.len() == size)
        .cloned()
        .collect();
    let sets = if exact.is_empty() { all } else { exact };
    let mut ids = Vec::new();
    let mut seen = HashSet::new();
    for s in sets {
        for st in s.items {
            if seen.insert(st.item_id) {
                ids.push(Some(st.item_id));
            }
        }
    }
    ids
}

pub(super) fn make_customize_listener(
    row_index: usize,
    is_secondary: bool,
    perk_id: RuneId,
    cx: &mut Context<DiffDesktopShell>,
) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static {
    cx.listener(move |this, _, _, cx| {
        let Some(setup) = this.draft_sheet_active_setup() else {
            return;
        };
        let mut next = this
            .draft_sheet_custom_perks
            .clone()
            .unwrap_or(setup.selected_perk_ids);
        while next.len() < 9 {
            next.push(RuneId(5008));
        }
        if !is_secondary {
            if row_index < next.len() {
                next[row_index] = perk_id;
            }
        } else if next[4] != perk_id && next[5] != perk_id {
            next[4] = next[5];
            next[5] = perk_id;
        }
        this.draft_sheet_custom_perks = Some(next);
        this.draft_sheet_synced = false;
        cx.notify();
    })
}
