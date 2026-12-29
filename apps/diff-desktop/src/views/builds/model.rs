use std::collections::HashSet;

use diff_types::{ChampionBuild, ItemId};

#[derive(Clone)]
pub(super) struct BuildChoice {
    pub(super) label: &'static str,
    pub(super) icon: &'static str,
    pub(super) win_rate: f32,
    pub(super) games: u32,
    pub(super) items: Vec<ItemId>,
}

pub(super) fn build_choices(build: &ChampionBuild) -> Vec<BuildChoice> {
    let sets = &build.analytics.core_sets;
    let fallback_items: Vec<ItemId> = build.items.core.iter().take(3).copied().collect();
    let base_wr = build.win_rate;
    let base_games = build.analytics.total_games;
    if sets.is_empty() {
        return vec![BuildChoice {
            label: "Recommended",
            icon: "diff/icon-sparkles.svg",
            win_rate: base_wr,
            games: base_games,
            items: fallback_items,
        }];
    }

    let mut best_sorted: Vec<&diff_types::ItemSetStat> = sets.iter().collect();
    best_sorted.sort_by(|a, b| {
        let sa = a.win_rate + (a.games.max(10) as f32).log10() * 1.4;
        let sb = b.win_rate + (b.games.max(10) as f32).log10() * 1.4;
        sb.total_cmp(&sa)
    });
    let min_games = (15.0f32).max(sets[0].games as f32 * 0.05);
    let mut wr_sorted: Vec<&diff_types::ItemSetStat> = sets.iter().collect();
    wr_sorted.sort_by(|a, b| {
        let qa = a.games as f32 >= min_games;
        let qb = b.games as f32 >= min_games;
        qb.cmp(&qa).then_with(|| b.win_rate.total_cmp(&a.win_rate))
    });
    let mut common_sorted: Vec<&diff_types::ItemSetStat> = sets.iter().collect();
    common_sorted.sort_by_key(|s| std::cmp::Reverse(s.games));

    fn pick_unique<'a>(
        candidates: &[&'a diff_types::ItemSetStat],
        used: &mut HashSet<String>,
    ) -> Option<&'a diff_types::ItemSetStat> {
        for s in candidates {
            let sig: String = s
                .items
                .iter()
                .take(3)
                .map(|x| x.item_id.0.to_string())
                .collect::<Vec<_>>()
                .join("-");
            if !used.contains(&sig) && !s.items.is_empty() {
                used.insert(sig);
                return Some(*s);
            }
        }
        candidates.first().copied()
    }

    let mut used = HashSet::new();
    let rec = pick_unique(&best_sorted, &mut used);
    let high_wr = pick_unique(&wr_sorted, &mut used);
    let common = pick_unique(&common_sorted, &mut used);

    let mut out = Vec::new();
    if let Some(rec) = rec {
        out.push(BuildChoice {
            label: "Recommended",
            icon: "diff/icon-sparkles.svg",
            win_rate: rec.win_rate,
            games: rec.games,
            items: rec.items.iter().map(|x| x.item_id).take(5).collect(),
        });
    }
    if let Some(hw) = high_wr
        && !rec.is_some_and(|r| std::ptr::eq(r, hw))
    {
        out.push(BuildChoice {
            label: "Highest WR",
            icon: "diff/icon-trending-up.svg",
            win_rate: hw.win_rate,
            games: hw.games,
            items: hw.items.iter().map(|x| x.item_id).take(5).collect(),
        });
    }
    if let Some(cm) = common
        && !rec.is_some_and(|r| std::ptr::eq(r, cm))
        && !high_wr.is_some_and(|h| std::ptr::eq(h, cm))
    {
        out.push(BuildChoice {
            label: "Most played",
            icon: "diff/icon-flame.svg",
            win_rate: cm.win_rate,
            games: cm.games,
            items: cm.items.iter().map(|x| x.item_id).take(5).collect(),
        });
    }
    out
}

fn is_boot_id(id: ItemId, extra: &HashSet<ItemId>) -> bool {
    matches!(
        id.0,
        1001 | 2422
            | 3006
            | 3009
            | 3010
            | 3013
            | 3020
            | 3047
            | 3111
            | 3117
            | 3158
            | 3170
            | 3171
            | 3172
            | 3173
            | 3174
            | 3175
            | 3176
    ) || extra.contains(&id)
}

pub(super) struct ItemRoute {
    pub(super) starter: Vec<ItemId>,
    pub(super) stops: Vec<(ItemId, &'static str)>,
    pub(super) situational: Vec<ItemId>,
}

pub(super) fn item_route(build: &ChampionBuild, active_choice: Option<&BuildChoice>) -> ItemRoute {
    let mut boot_ids: HashSet<ItemId> = HashSet::new();
    for id in build
        .items
        .boots
        .iter()
        .copied()
        .chain(build.analytics.boots.iter().filter_map(|b| b.item_id))
    {
        boot_ids.insert(id);
    }

    let starter: Vec<ItemId> = build
        .analytics
        .starting_sets
        .first()
        .map(|s| s.items.iter().map(|x| x.item_id).collect())
        .unwrap_or_else(|| build.items.starter.clone());

    let raw_core: Vec<ItemId> = match active_choice {
        Some(ch) if !ch.items.is_empty() => ch.items.clone(),
        _ => build.items.core.clone(),
    };

    let boot_in_core = raw_core
        .iter()
        .copied()
        .find(|&id| is_boot_id(id, &boot_ids));
    let boot_id = boot_in_core
        .or_else(|| build.analytics.boots.iter().find_map(|b| b.item_id))
        .or_else(|| build.items.boots.first().copied());

    let non_boot_core: Vec<ItemId> = raw_core
        .iter()
        .copied()
        .filter(|&id| !is_boot_id(id, &boot_ids))
        .collect();

    let mut used: HashSet<ItemId> = HashSet::new();
    if let Some(b) = boot_id {
        used.insert(b);
    }
    let mut legendaries: Vec<ItemId> = Vec::new();
    let push_unique = |id: ItemId, used: &mut HashSet<ItemId>, legendaries: &mut Vec<ItemId>| {
        if used.contains(&id) || is_boot_id(id, &boot_ids) {
            return;
        }
        used.insert(id);
        legendaries.push(id);
    };
    for id in non_boot_core {
        push_unique(id, &mut used, &mut legendaries);
    }
    for &id in &build.items.core {
        push_unique(id, &mut used, &mut legendaries);
    }
    for slot in [
        &build.analytics.item_1,
        &build.analytics.item_2,
        &build.analytics.item_3,
        &build.analytics.item_4,
        &build.analytics.item_5,
    ] {
        for s in slot {
            if legendaries.len() >= 5 {
                break;
            }
            if let Some(id) = s.item_id {
                push_unique(id, &mut used, &mut legendaries);
            }
        }
    }
    for &id in &build.items.situational {
        if legendaries.len() >= 5 {
            break;
        }
        push_unique(id, &mut used, &mut legendaries);
    }

    let mut stops: Vec<(ItemId, &'static str)> = Vec::new();
    if let Some(&id) = legendaries.first() {
        stops.push((id, "1st"));
    }
    if let Some(b) = boot_id {
        stops.push((b, "Boots"));
    }
    let labels = ["2nd", "3rd", "4th", "5th"];
    for (i, label) in labels.iter().enumerate() {
        if let Some(&id) = legendaries.get(i + 1) {
            stops.push((id, label));
        }
    }

    let situational: Vec<ItemId> = build
        .items
        .situational
        .iter()
        .copied()
        .filter(|id| !used.contains(id) && !is_boot_id(*id, &boot_ids))
        .take(4)
        .collect();

    ItemRoute {
        starter,
        stops,
        situational,
    }
}
