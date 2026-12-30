//! Tencent 101 Summoner's Rift statistics parsing and aggregation.
//!
//! The public `mlol.qt.qq.com` endpoints return compact `#`/`_`/`$` delimited
//! payloads wrapped in a `{"code":0,"data":{"_fieldValues":...}}` envelope.
//! This module unwraps those payloads, parses the rankings and per-champion
//! build data, and aggregates stored SQLite rows into a shared `MetaSnapshot`.

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use diff_types::{
    BuildAnalytics, ChampionBuild, ChampionId, GameMode, ItemBuildPath, ItemId, ItemSetStat,
    ItemSlotStat, ItemStack, MatchupEntry, MetaSnapshot, Role, RuneId, RunePageSetup, SkillKey,
    SpellPairStat, SummonerSpellId, Tier, TierListEntry, build_key,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;

pub const RANKING_LANE_ALL: &str = "ALL";
pub const RANKING_TIERS: &[u32] = &[24, 26, 27, 255];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TencentVersion {
    pub name: String,
    #[serde(default)]
    pub public_date: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TencentRankingRow {
    pub champion_id: u32,
    pub role: Role,
    pub rank: u32,
    pub tier: Tier,
    pub win_rate: f32,
    pub pick_rate: f32,
    pub ban_rate: f32,
    pub counters: Vec<u32>,
    pub trend: i8,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TencentRanking {
    pub stat_date: String,
    pub rows: Vec<TencentRankingRow>,
}

pub fn init_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS tencent_meta (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            patch TEXT NOT NULL,
            tier INTEGER NOT NULL,
            build_tier INTEGER NOT NULL DEFAULT 255,
            updated_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS tencent_rankings (
            patch TEXT NOT NULL,
            tier INTEGER NOT NULL,
            lane TEXT NOT NULL,
            stat_date TEXT NOT NULL DEFAULT '',
            payload_json TEXT NOT NULL,
            fetched_at INTEGER NOT NULL,
            PRIMARY KEY (patch, tier, lane)
        );
        CREATE TABLE IF NOT EXISTS tencent_champion_payloads (
            patch TEXT NOT NULL,
            tier INTEGER NOT NULL,
            lane TEXT NOT NULL,
            champion_id INTEGER NOT NULL,
            stat_date TEXT NOT NULL DEFAULT '',
            payload_json TEXT NOT NULL,
            fetched_at INTEGER NOT NULL,
            PRIMARY KEY (patch, tier, lane, champion_id)
        );",
    )?;
    Ok(())
}

pub fn parse_version_list(payload: &Value) -> Vec<TencentVersion> {
    let Some(entries) = payload.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| {
            let name = entry.get("name")?.as_str()?.trim();
            if !is_patch_name(name) {
                return None;
            }
            let public_date = entry
                .get("public_date")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_string();
            Some(TencentVersion {
                name: name.to_string(),
                public_date,
            })
        })
        .collect()
}

pub fn is_patch_name(value: &str) -> bool {
    let mut parts = value.trim().split('.');
    let numeric = |part: Option<&str>| {
        part.is_some_and(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
    };
    numeric(parts.next()) && numeric(parts.next()) && parts.next().is_none()
}

/// Unwrap a Tencent response envelope and return the embedded JSON payload.
/// Empty payloads (`{"R123":""}`) and non-zero error codes yield `None`.
pub fn extract_payload(payload: &Value) -> Option<Value> {
    if let Some(code) = payload.get("code")
        && !code_is_zero(code)
    {
        return None;
    }
    if let Some(result) = payload.get("result")
        && !result.is_object()
        && !result
            .as_str()
            .is_some_and(|value| value.trim_start().starts_with('{'))
        && !result
            .as_str()
            .is_some_and(|value| value.trim_start().starts_with('['))
        && !code_is_zero(result)
    {
        return None;
    }
    let data = payload.get("data")?;

    if let Some(fields) = data.get("_fieldValues").and_then(Value::as_object) {
        for value in fields.values() {
            if let Some(raw) = value.as_str() {
                let raw = raw.trim();
                if !raw.is_empty() {
                    return serde_json::from_str::<Value>(raw).ok();
                }
            } else if value.is_object() || value.is_array() {
                return Some(value.clone());
            }
        }
    }
    if let Some(result) = data.get("result") {
        if let Some(raw) = result.as_str() {
            let raw = raw.trim();
            if !raw.is_empty() {
                return serde_json::from_str::<Value>(raw).ok();
            }
        } else if result.is_object() || result.is_array() {
            return Some(result.clone());
        }
    }
    None
}

fn code_is_zero(value: &Value) -> bool {
    match value {
        Value::Number(number) => number.as_i64() == Some(0) || number.as_u64() == Some(0),
        Value::String(text) => text.trim() == "0",
        _ => false,
    }
}

pub fn stat_date_from_payload(payload: &Value) -> String {
    match payload.get("dtstatdate") {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

pub fn parse_rankings(payload: &Value) -> TencentRanking {
    let stat_date = stat_date_from_payload(payload);
    let Some(details) = payload.get("datadetails").and_then(Value::as_str) else {
        return TencentRanking {
            stat_date,
            rows: Vec::new(),
        };
    };
    let rows = details.split('#').filter_map(parse_ranking_row).collect();
    TencentRanking { stat_date, rows }
}

fn parse_ranking_row(row: &str) -> Option<TencentRankingRow> {
    let fields: Vec<&str> = row.split('_').collect();
    if fields.len() < 8 {
        return None;
    }
    let rank = fields[0].trim().parse::<u32>().ok()?;
    let champion_id = fields[1].trim().parse::<u32>().ok().filter(|&id| id > 0)?;
    let tier = map_tier_label(fields[2]);
    let role = map_lane(fields[3])?;
    let win_rate = parse_f32(fields[4]);
    let pick_rate = parse_f32(fields[5]);
    let ban_rate = parse_f32(fields[6]);

    let mut counters = fields
        .get(12)
        .map(|raw| parse_confront_champions(raw))
        .unwrap_or_default();
    if counters.is_empty() {
        counters = fields[7]
            .split(',')
            .filter_map(|token| token.trim().parse::<u32>().ok())
            .filter(|&id| id > 0)
            .collect();
    }
    counters.truncate(3);

    let trend = fields
        .get(8)
        .and_then(|raw| raw.trim().trim_start_matches('+').parse::<i32>().ok())
        .map(|value| value.clamp(-3, 3) as i8)
        .unwrap_or(0);

    Some(TencentRankingRow {
        champion_id,
        role,
        rank,
        tier,
        win_rate,
        pick_rate,
        ban_rate,
        counters,
        trend,
    })
}

fn parse_confront_champions(raw: &str) -> Vec<u32> {
    let mut ids = Vec::new();
    for entry in raw.split('|') {
        let fields: Vec<&str> = entry.split('$').collect();
        if fields.len() >= 2
            && let Ok(id) = fields[1].trim().parse::<u32>()
            && id > 0
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    ids
}

pub fn map_tier_label(label: &str) -> Tier {
    match label.trim().to_ascii_uppercase().as_str() {
        "T0" => Tier::SPlus,
        "T1" => Tier::S,
        "T2" => Tier::A,
        "T3" => Tier::B,
        "T4" => Tier::C,
        "T5" => Tier::D,
        _ => Tier::C,
    }
}

pub fn map_lane(lane: &str) -> Option<Role> {
    match lane.trim().to_ascii_uppercase().as_str() {
        "TOP" => Some(Role::Top),
        "JUNGLE" => Some(Role::Jungle),
        "MIDDLE" | "MID" => Some(Role::Mid),
        "BOTTOM" | "ADC" => Some(Role::Adc),
        "SUPPORT" | "UTILITY" => Some(Role::Support),
        _ => None,
    }
}

pub fn lane_code(role: Role) -> &'static str {
    match role {
        Role::Top => "TOP",
        Role::Jungle => "JUNGLE",
        Role::Mid => "MIDDLE",
        Role::Adc => "BOTTOM",
        Role::Support => "SUPPORT",
    }
}

pub fn display_patch(patch: &str) -> String {
    if patch.split('.').count() >= 3 {
        patch.to_string()
    } else {
        format!("{patch}.1")
    }
}

/// Build one `ChampionBuild` from the combined champion payload object stored
/// in `tencent_champion_payloads.payload_json`.
pub fn build_champion_build(
    champion_id: u32,
    role: Role,
    patch_display: &str,
    ranking: Option<&TencentRankingRow>,
    payloads: &Value,
) -> Option<ChampionBuild> {
    let non_null = |kind: &str| payloads.get(kind).filter(|value| !value.is_null());
    let build_payload = non_null("build");
    let rune_payload = non_null("runeinfo");
    let spell_payload = non_null("skill");
    let skill_point_payload = non_null("skill_point");
    let confront_payload = non_null("confront");
    if build_payload.is_none() && rune_payload.is_none() {
        return None;
    }

    let rune_rows = rune_payload.map(parse_rune_rows).unwrap_or_default();
    let total_games = estimate_total_games(&rune_rows);
    let best_rune = rune_rows
        .iter()
        .max_by(|a, b| {
            a.games
                .cmp(&b.games)
                .then_with(|| a.pick_rate.total_cmp(&b.pick_rate))
                .then_with(|| a.win_rate.total_cmp(&b.win_rate))
        })
        .cloned();

    let runes = best_rune
        .as_ref()
        .map(|row| rune_page_setup(champion_id, row))
        .unwrap_or_else(|| RunePageSetup {
            name: format!("diff • CN Meta #{champion_id}"),
            primary_style_id: 8000,
            sub_style_id: 8200,
            selected_perk_ids: Vec::new(),
        });

    let spell_rows = spell_payload.map(parse_spell_rows).unwrap_or_default();
    let summoner_spells = spell_rows
        .first()
        .map(|row| row.spells)
        .unwrap_or([SummonerSpellId(4), SummonerSpellId(14)]);
    let spell_stats: Vec<SpellPairStat> = spell_rows
        .iter()
        .take(8)
        .map(|row| SpellPairStat {
            spells: row.spells,
            win_rate: round_one(row.win_rate),
            pick_rate: round_one(row.pick_rate),
            games: estimate_games(total_games, row.pick_rate),
        })
        .collect();

    let skill_order = skill_point_payload
        .map(parse_skill_order)
        .unwrap_or_default();
    let skill_order = if skill_order.len() == 18 {
        skill_order
    } else {
        default_skill_order()
    };

    let starting_rows = build_payload
        .and_then(|payload| payload.get("starting_details"))
        .and_then(Value::as_str)
        .map(parse_item_rows)
        .unwrap_or_default();
    let shoe_rows = build_payload
        .and_then(|payload| payload.get("shoes_details"))
        .and_then(Value::as_str)
        .map(parse_item_rows)
        .unwrap_or_default();
    let core_rows = build_payload
        .and_then(|payload| payload.get("core_details"))
        .and_then(Value::as_str)
        .map(parse_item_rows)
        .unwrap_or_default();
    let forth_rows = build_payload
        .and_then(|payload| payload.get("forth_details"))
        .and_then(Value::as_str)
        .map(parse_item_rows)
        .unwrap_or_default();
    let fifth_rows = build_payload
        .and_then(|payload| payload.get("fifth_details"))
        .and_then(Value::as_str)
        .map(parse_item_rows)
        .unwrap_or_default();
    let sixth_rows = build_payload
        .and_then(|payload| payload.get("sixth_details"))
        .and_then(Value::as_str)
        .map(parse_item_rows)
        .unwrap_or_default();

    let starter = starting_rows
        .first()
        .map(|row| row.items.iter().copied().map(ItemId).collect())
        .unwrap_or_default();
    let mut boots: Vec<ItemId> = Vec::new();
    for id in shoe_rows.iter().flat_map(|row| row.items.iter().copied()) {
        let item = ItemId(id);
        if !boots.contains(&item) {
            boots.push(item);
            if boots.len() >= 2 {
                break;
            }
        }
    }
    let core: Vec<ItemId> = core_rows
        .first()
        .map(|row| row.items.iter().take(3).copied().map(ItemId).collect())
        .unwrap_or_default();
    let mut late_items: Vec<(u32, f32)> = Vec::new();
    for row in forth_rows
        .iter()
        .chain(fifth_rows.iter())
        .chain(sixth_rows.iter())
    {
        for &item_id in &row.items {
            if let Some(existing) = late_items.iter_mut().find(|(id, _)| *id == item_id) {
                existing.1 = existing.1.max(row.pick_rate);
            } else {
                late_items.push((item_id, row.pick_rate));
            }
        }
    }
    late_items.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let situational: Vec<ItemId> = late_items
        .into_iter()
        .map(|(id, _)| ItemId(id))
        .filter(|item| !core.contains(item) && !boots.contains(item))
        .take(3)
        .collect();

    let matchups = confront_payload.map(parse_matchups).unwrap_or_default();

    let analytics = BuildAnalytics {
        total_games,
        summoner_spells: spell_stats,
        starting_sets: starting_rows
            .iter()
            .take(8)
            .map(|row| item_set_stat(row, total_games, false))
            .collect(),
        early_items: Vec::new(),
        core_sets: core_rows
            .iter()
            .take(24)
            .map(|row| item_set_stat(row, total_games, false))
            .collect(),
        boots: shoe_rows
            .iter()
            .take(8)
            .filter_map(|row| item_slot_stat(row, total_games))
            .collect(),
        item_1: Vec::new(),
        item_2: Vec::new(),
        item_3: Vec::new(),
        item_4: forth_rows
            .iter()
            .take(10)
            .filter_map(|row| item_slot_stat(row, total_games))
            .collect(),
        item_5: fifth_rows
            .iter()
            .take(10)
            .filter_map(|row| item_slot_stat(row, total_games))
            .collect(),
    };

    let win_rate = ranking
        .map(|row| row.win_rate)
        .or_else(|| best_rune.as_ref().map(|row| row.win_rate))
        .unwrap_or(50.0);
    let pick_rate = ranking.map(|row| row.pick_rate).unwrap_or(0.0);

    Some(ChampionBuild {
        champion_id: ChampionId(champion_id),
        mode: GameMode::RankedSolo,
        role: Some(role),
        patch: patch_display.to_string(),
        win_rate: round_one(win_rate),
        pick_rate: round_one(pick_rate),
        runes,
        summoner_spells,
        skill_order,
        items: ItemBuildPath {
            starter,
            boots,
            core,
            situational,
        },
        matchups,
        augments: Vec::new(),
        analytics,
    })
}

#[derive(Debug, Clone)]
struct RuneRow {
    perks: Vec<u32>,
    /// Secondary rune tree code (e.g. `jj` = Resolve, `ws` = Sorcery).
    secondary_code: String,
    pick_rate: f32,
    win_rate: f32,
    games: u32,
}

fn parse_rune_rows(payload: &Value) -> Vec<RuneRow> {
    let Some(text) = payload.get("rune_top_details").and_then(Value::as_str) else {
        return Vec::new();
    };
    text.split('#')
        .filter_map(|row| {
            let fields: Vec<&str> = row.split('_').collect();
            if fields.len() < 7 {
                return None;
            }
            let perks: Vec<u32> = fields[3]
                .split(',')
                .filter_map(|token| token.trim().parse::<u32>().ok())
                .filter(|&id| id > 0)
                .collect();
            if perks.is_empty() {
                return None;
            }
            Some(RuneRow {
                perks,
                secondary_code: fields[2].trim().to_string(),
                pick_rate: parse_f32(fields[4]),
                win_rate: parse_f32(fields[5]),
                games: parse_u32(fields[6]),
            })
        })
        .collect()
}

fn rune_page_setup(champion_id: u32, row: &RuneRow) -> RunePageSetup {
    let keystone = row.perks.first().copied().unwrap_or(0);
    let secondary_style = style_code_tree(&row.secondary_code).unwrap_or_else(|| {
        if keystone_tree(keystone) == Some(8000) {
            8200
        } else {
            8000
        }
    });
    let primary_style =
        keystone_tree(keystone).unwrap_or(if secondary_style == 8100 { 8000 } else { 8100 });
    let primary_style = if primary_style == secondary_style {
        if secondary_style == 8000 { 8200 } else { 8000 }
    } else {
        primary_style
    };
    RunePageSetup {
        name: format!("diff • CN Meta #{champion_id}"),
        primary_style_id: primary_style,
        sub_style_id: secondary_style,
        selected_perk_ids: row.perks.iter().copied().map(RuneId).collect(),
    }
}

fn keystone_tree(keystone: u32) -> Option<u32> {
    match keystone {
        8005 | 8008 | 8010 | 8021 => Some(8000),
        8112 | 8128 | 9923 => Some(8100),
        8214 | 8229 | 8230 | 8992 => Some(8200),
        8351 | 8360 | 8369 => Some(8300),
        8437 | 8439 | 8465 => Some(8400),
        _ => None,
    }
}

fn style_code_tree(code: &str) -> Option<u32> {
    match code.trim().to_ascii_lowercase().as_str() {
        "jm" => Some(8000),
        "zz" => Some(8100),
        "ws" => Some(8200),
        "qd" => Some(8300),
        "jj" => Some(8400),
        _ => None,
    }
}

fn estimate_total_games(rows: &[RuneRow]) -> u32 {
    let mut estimates: Vec<f64> = rows
        .iter()
        .filter_map(|row| {
            let pick = row.pick_rate as f64;
            let games = row.games as f64;
            (games > 0.0 && pick > 0.0).then_some((games * 100.0 / pick).round())
        })
        .collect();
    if estimates.is_empty() {
        return rows.iter().map(|row| row.games).max().unwrap_or(0);
    }
    estimates.sort_by(|a, b| a.total_cmp(b));
    let mid = estimates.len() / 2;
    let total = if estimates.len().is_multiple_of(2) {
        (estimates[mid - 1] + estimates[mid]) / 2.0
    } else {
        estimates[mid]
    };
    total.round() as u32
}

#[derive(Debug, Clone)]
struct SpellRow {
    spells: [SummonerSpellId; 2],
    win_rate: f32,
    pick_rate: f32,
}

fn parse_spell_rows(payload: &Value) -> Vec<SpellRow> {
    let Some(text) = payload.get("data_details").and_then(Value::as_str) else {
        return Vec::new();
    };
    let mut rows: Vec<SpellRow> = text
        .split('#')
        .filter_map(|row| {
            let fields: Vec<&str> = row.split('_').collect();
            if fields.len() < 4 {
                return None;
            }
            let first = fields[0].trim().parse::<u32>().ok()?;
            let second = fields[1].trim().parse::<u32>().ok()?;
            if first == 0 || second == 0 {
                return None;
            }
            let mut pair = [first, second];
            pair.sort_unstable();
            Some(SpellRow {
                spells: [SummonerSpellId(pair[0]), SummonerSpellId(pair[1])],
                win_rate: parse_f32(fields[2]),
                pick_rate: parse_f32(fields[3]),
            })
        })
        .collect();
    rows.sort_by(|a, b| b.pick_rate.total_cmp(&a.pick_rate));
    rows
}

fn parse_skill_order(payload: &Value) -> Vec<SkillKey> {
    let Some(text) = payload.get("detaildetails").and_then(Value::as_str) else {
        return Vec::new();
    };
    type SkillGroup = (f32, [SkillKey; 3], Vec<(f32, Vec<SkillKey>)>);
    let mut groups: Vec<SkillGroup> = Vec::new();
    for group in text.split('$') {
        let mut parts = group.split('@');
        let Some(head) = parts.next() else {
            continue;
        };
        let head_fields: Vec<&str> = head.split(':').collect();
        if head_fields.len() < 3 {
            continue;
        }
        let priority = parse_skill_priority(head_fields[0]);
        let group_pick = parse_f32(head_fields[1]);
        let sequences: Vec<(f32, Vec<SkillKey>)> = parts
            .filter_map(|row| {
                let fields: Vec<&str> = row.split('_').collect();
                if fields.len() < 2 {
                    return None;
                }
                let sequence = parse_skill_numbers(fields[0]);
                (!sequence.is_empty()).then_some((parse_f32(fields[1]), sequence))
            })
            .collect();
        groups.push((group_pick, priority, sequences));
    }
    groups.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, priority, sequences) in groups {
        if let Some((_, sequence)) = sequences.iter().max_by(|a, b| a.0.total_cmp(&b.0)) {
            let basic = sequence
                .iter()
                .copied()
                .filter(|key| *key != SkillKey::R)
                .take(15)
                .collect();
            return expand_skill_order(basic, priority);
        }
    }
    Vec::new()
}

fn parse_skill_priority(raw: &str) -> [SkillKey; 3] {
    let mut keys: Vec<SkillKey> = raw
        .split(',')
        .filter_map(|token| match token.trim().parse::<u32>().ok()? {
            1 => Some(SkillKey::Q),
            2 => Some(SkillKey::W),
            3 => Some(SkillKey::E),
            4 => Some(SkillKey::R),
            _ => None,
        })
        .filter(|key| *key != SkillKey::R)
        .take(3)
        .collect();
    for fallback in [SkillKey::Q, SkillKey::W, SkillKey::E] {
        if keys.len() < 3 && !keys.contains(&fallback) {
            keys.push(fallback);
        }
    }
    [keys[0], keys[1], keys[2]]
}

fn parse_skill_numbers(raw: &str) -> Vec<SkillKey> {
    raw.split(',')
        .filter_map(|token| match token.trim().parse::<u32>().ok()? {
            1 => Some(SkillKey::Q),
            2 => Some(SkillKey::W),
            3 => Some(SkillKey::E),
            4 => Some(SkillKey::R),
            _ => None,
        })
        .collect()
}

fn expand_skill_order(mut basic: Vec<SkillKey>, max_order: [SkillKey; 3]) -> Vec<SkillKey> {
    basic.truncate(15);
    for key in max_order {
        let missing =
            5usize.saturating_sub(basic.iter().filter(|candidate| **candidate == key).count());
        for _ in 0..missing {
            if basic.len() < 15 {
                basic.push(key);
            }
        }
    }
    for key in [SkillKey::Q, SkillKey::W, SkillKey::E] {
        while basic.iter().filter(|candidate| **candidate == key).count() < 5 && basic.len() < 15 {
            basic.push(key);
        }
    }
    let mut out = Vec::with_capacity(18);
    let mut index = 0;
    for level in 1..=18 {
        if matches!(level, 6 | 11 | 16) {
            out.push(SkillKey::R);
        } else if let Some(&key) = basic.get(index) {
            out.push(key);
            index += 1;
        } else {
            out.push(SkillKey::Q);
        }
    }
    out
}

fn default_skill_order() -> Vec<SkillKey> {
    use SkillKey::*;
    vec![Q, W, E, Q, Q, R, Q, W, Q, W, R, W, W, E, E, R, E, E]
}

#[derive(Debug, Clone)]
struct ItemRow {
    items: Vec<u32>,
    pick_rate: f32,
    win_rate: f32,
}

fn parse_item_rows(text: &str) -> Vec<ItemRow> {
    let mut rows: Vec<ItemRow> = text
        .split('#')
        .filter_map(|row| {
            let fields: Vec<&str> = row.split('_').collect();
            if fields.len() < 4 {
                return None;
            }
            let items: Vec<u32> = fields[0]
                .split(',')
                .filter_map(|token| token.trim().parse::<u32>().ok())
                .filter(|&id| id > 0)
                .collect();
            if items.is_empty() {
                return None;
            }
            Some(ItemRow {
                items,
                pick_rate: parse_f32(fields[2]),
                win_rate: parse_f32(fields[3]),
            })
        })
        .collect();
    rows.sort_by(|a, b| {
        b.pick_rate
            .total_cmp(&a.pick_rate)
            .then_with(|| b.win_rate.total_cmp(&a.win_rate))
    });
    rows
}

fn item_set_stat(row: &ItemRow, total_games: u32, with_boots: bool) -> ItemSetStat {
    let mut stacks: Vec<ItemStack> = Vec::new();
    for &item_id in &row.items {
        if let Some(stack) = stacks
            .iter_mut()
            .find(|stack| stack.item_id == ItemId(item_id))
        {
            stack.count = stack.count.saturating_add(1);
        } else {
            stacks.push(ItemStack {
                item_id: ItemId(item_id),
                count: 1,
            });
        }
    }
    ItemSetStat {
        items: stacks,
        win_rate: round_one(row.win_rate),
        pick_rate: round_one(row.pick_rate),
        games: estimate_games(total_games, row.pick_rate),
        with_boots,
    }
}

fn item_slot_stat(row: &ItemRow, total_games: u32) -> Option<ItemSlotStat> {
    let item_id = row.items.first().copied()?;
    Some(ItemSlotStat {
        item_id: Some(ItemId(item_id)),
        win_rate: round_one(row.win_rate),
        pick_rate: round_one(row.pick_rate),
        games: estimate_games(total_games, row.pick_rate),
        avg_time_min: None,
    })
}

fn parse_matchups(payload: &Value) -> Vec<MatchupEntry> {
    let mut matchups = Vec::new();
    let mut seen = HashSet::new();
    for key in ["high_op_details", "low_op_details"] {
        let Some(text) = payload.get(key).and_then(Value::as_str) else {
            continue;
        };
        let mut rows: Vec<(u32, MatchupEntry)> = text
            .split('#')
            .filter_map(|row| {
                let fields: Vec<&str> = row.split('_').collect();
                if fields.len() < 3 {
                    return None;
                }
                let rank = fields[0].trim().parse::<u32>().ok()?;
                let opponent_id = fields[1].trim().parse::<u32>().ok().filter(|&id| id > 0)?;
                Some((
                    rank,
                    MatchupEntry {
                        opponent_id: ChampionId(opponent_id),
                        win_rate: round_one(parse_f32(fields[2])),
                        delta: round_one(parse_f32(fields.get(3).copied().unwrap_or("0"))),
                        matches: 0,
                    },
                ))
            })
            .collect();
        rows.sort_by_key(|(rank, _)| *rank);
        for (_, entry) in rows {
            if seen.insert(entry.opponent_id.0) {
                matchups.push(entry);
            }
        }
    }
    matchups
}

fn estimate_games(total_games: u32, pick_rate: f32) -> u32 {
    if total_games == 0 || pick_rate <= 0.0 {
        return 0;
    }
    let estimated = (total_games as f64 * pick_rate as f64 / 100.0).round();
    estimated.clamp(0.0, total_games as f64) as u32
}

fn parse_u32(raw: &str) -> u32 {
    raw.trim().parse::<u32>().unwrap_or(0)
}

fn parse_f32(raw: &str) -> f32 {
    raw.trim().parse::<f32>().unwrap_or(0.0)
}

fn round_one(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

/// Read the current Tencent snapshot from SQLite and aggregate it into a
/// `MetaSnapshot`. Returns `None` when no Tencent snapshot has been stored.
pub fn aggregate_tencent_from_db(conn: &Connection) -> Result<Option<MetaSnapshot>> {
    let meta: Option<(String, u32, u32)> = conn
        .query_row(
            "SELECT patch, tier, build_tier FROM tencent_meta WHERE id = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let Some((patch, rank_tier, build_tier)) = meta else {
        return Ok(None);
    };

    let ranking_json: Option<String> = conn
        .query_row(
            "SELECT payload_json FROM tencent_rankings
             WHERE patch = ?1 AND tier = ?2 AND lane = ?3",
            params![patch, rank_tier, RANKING_LANE_ALL],
            |row| row.get(0),
        )
        .optional()?;
    let Some(ranking_json) = ranking_json else {
        return Ok(None);
    };
    let ranking_value: Value = serde_json::from_str(&ranking_json)?;
    let ranking = parse_rankings(&ranking_value);
    if ranking.rows.is_empty() {
        return Ok(None);
    }

    let mut rows: Vec<TencentRankingRow> = Vec::new();
    let mut seen: HashSet<(u32, Role)> = HashSet::new();
    for row in ranking.rows {
        if seen.insert((row.champion_id, row.role)) {
            rows.push(row);
        }
    }
    rows.sort_by_key(|row| row.rank);

    let patch_display = display_patch(&patch);
    let mut builds: HashMap<String, ChampionBuild> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT lane, champion_id, payload_json FROM tencent_champion_payloads
             WHERE patch = ?1 AND tier = ?2",
        )?;
        let payload_rows = stmt.query_map(params![patch, build_tier], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, u32>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        for row in payload_rows {
            let (lane, champion_id, payload_json) = row?;
            let Some(role) = map_lane(&lane) else {
                continue;
            };
            let Ok(payloads) = serde_json::from_str::<Value>(&payload_json) else {
                continue;
            };
            let ranking_row = rows
                .iter()
                .find(|row| row.champion_id == champion_id && row.role == role);
            if let Some(build) =
                build_champion_build(champion_id, role, &patch_display, ranking_row, &payloads)
            {
                builds.insert(
                    build_key(GameMode::RankedSolo, ChampionId(champion_id), Some(role)),
                    build,
                );
            }
        }
    }

    let mut tier_entries: Vec<TierListEntry> = rows
        .iter()
        .map(|row| {
            let matches = builds
                .get(&build_key(
                    GameMode::RankedSolo,
                    ChampionId(row.champion_id),
                    Some(row.role),
                ))
                .map(|build| build.analytics.total_games)
                .unwrap_or(0);
            TierListEntry {
                champion_id: ChampionId(row.champion_id),
                role: Some(row.role),
                tier: row.tier,
                win_rate: round_one(row.win_rate),
                pick_rate: round_one(row.pick_rate),
                ban_rate: round_one(row.ban_rate),
                matches,
                counters: row.counters.iter().copied().map(ChampionId).collect(),
                trend: row.trend,
            }
        })
        .collect();
    tier_entries.sort_by(|a, b| {
        a.tier
            .cmp(&b.tier)
            .then_with(|| b.win_rate.total_cmp(&a.win_rate))
            .then_with(|| b.pick_rate.total_cmp(&a.pick_rate))
    });

    let total_player_games: u64 = builds
        .values()
        .map(|build| build.analytics.total_games as u64)
        .sum();
    let total_matches = if total_player_games > 0 {
        (total_player_games / 10).min(u32::MAX as u64) as u32
    } else {
        0
    };

    let mut tier_lists = HashMap::new();
    if !tier_entries.is_empty() {
        tier_lists.insert(GameMode::RankedSolo, tier_entries);
    }

    Ok(Some(MetaSnapshot {
        patch: patch_display,
        total_matches,
        tier_lists,
        builds,
        global_augments: Vec::new(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn envelope(inner: Value) -> Value {
        json!({
            "code": 0,
            "data": {
                "_fieldValues": { "R1": inner.to_string() },
                "result": inner.to_string()
            },
            "result": 0
        })
    }

    #[test]
    fn unwraps_envelope_and_rejects_errors_or_empty_payloads() {
        let wrapped = envelope(json!({"dtstatdate": "20261229", "datadetails": "x"}));
        let inner = extract_payload(&wrapped).expect("inner payload");
        assert_eq!(inner["dtstatdate"], "20261229");

        let empty = json!({"code": 0, "data": {"_fieldValues": {"R1": ""}, "result": ""}});
        assert!(extract_payload(&empty).is_none());

        let error = json!({"code": 500, "data": {"_fieldValues": {"R1": "{}"}}});
        assert!(extract_payload(&error).is_none());
    }

    #[test]
    fn parses_version_list_newest_first_and_skips_combined_versions() {
        let payload = json!({
            "code": 0,
            "data": [
                {"id": "233", "name": "16.24", "public_date": "2026-12-10"},
                {"id": "1", "name": "12.3&12.4", "public_date": "2022-02-16"},
                {"id": "232", "name": "16.23", "public_date": "2026-11-19"}
            ]
        });
        let versions = parse_version_list(&payload);
        assert_eq!(
            versions,
            vec![
                TencentVersion {
                    name: "16.24".into(),
                    public_date: "2026-12-10".into()
                },
                TencentVersion {
                    name: "16.23".into(),
                    public_date: "2026-11-19".into()
                }
            ]
        );
    }

    #[test]
    fn parses_ranking_rows_with_tiers_roles_counters_and_trend() {
        let row = concat!(
            "1_103_T1_MIDDLE_52.54_8.15_3.33_517,157,61_2_0_0_",
            "1$517$54.3$1.1|2$157$52.0$0.6_",
            "1$61$46.2$-2.1|2$238$47.8$-1.4_",
            "1$11$40.0$10$4"
        );
        let payload = json!({"dtstatdate": "20261229", "datadetails": format!("{row}#2_202_T2_BOTTOM_50.1_12.4_1.1_145_0_0_0_1$145$52.0$1.0_1$145$48.0$-1.0_1$145$55.0$2$1")});
        let ranking = parse_rankings(&payload);
        assert_eq!(ranking.stat_date, "20261229");
        assert_eq!(ranking.rows.len(), 2);

        let ahri = &ranking.rows[0];
        assert_eq!(ahri.champion_id, 103);
        assert_eq!(ahri.role, Role::Mid);
        assert_eq!(ahri.rank, 1);
        assert_eq!(ahri.tier, Tier::S);
        assert!((ahri.win_rate - 52.54).abs() < 0.01);
        assert!((ahri.pick_rate - 8.15).abs() < 0.01);
        assert!((ahri.ban_rate - 3.33).abs() < 0.01);
        assert_eq!(ahri.counters, vec![61, 238]);
        assert_eq!(ahri.trend, 2);

        let jinx = &ranking.rows[1];
        assert_eq!(jinx.champion_id, 202);
        assert_eq!(jinx.role, Role::Adc);
        assert_eq!(jinx.tier, Tier::A);
        assert_eq!(jinx.counters, vec![145]);
    }

    #[test]
    fn builds_champion_build_from_tencent_payloads() {
        let ranking = TencentRankingRow {
            champion_id: 103,
            role: Role::Mid,
            rank: 1,
            tier: Tier::S,
            win_rate: 52.5,
            pick_rate: 8.2,
            ban_rate: 3.3,
            counters: vec![61],
            trend: 1,
        };
        let payloads = json!({
            "build": {
                "dtstatdate": "20261229",
                "starting_details": "1056,2003,2003_1_96.83_51.02#1056,2003_2_1.5_48.95",
                "shoes_details": "3020_1_70.34_52.47#3158_2_21.32_50.52#3111_3_9.36_47.51",
                "core_details": "3118,4645,3157_1_19.62_53.74#3118,4645,3089_2_8.9_55.16",
                "forth_details": "3089_1_26.27_58.62#3157_2_25.29_60.33",
                "fifth_details": "3135_1_20.0_55.0",
                "sixth_details": "3089_1_22.92_56.4"
            },
            "runeinfo": {
                "dtstatdate": "20261229",
                "rune_top_details": "1_8112_ws_8112,8139,8140,8106,8210,8226,5005,5008,5001_57.57_50.11_500000#2_8005_jj_8005,9111,9104,8014,8451,8473,5005,5008,5011_20.0_48.0_100000",
                "rune_single_details": ""
            },
            "skill": {
                "dtstatdate": "20261229",
                "data_details": "12_4_50.06_22.73#14_4_51.24_74.88"
            },
            "skill_point": {
                "dtstatdate": "20261229",
                "detaildetails": "1,2,3:88.46:58.39@2,1,3,1,1,4,1,2,1,2,4,2,2,3,3_40.93_58.92"
            },
            "confront": {
                "dtstatdate": "20261229",
                "low_op_details": "1_55_46.19_-2.38#2_950_46.49_-2.01",
                "high_op_details": "1_69_57.13_1.04#2_86_55.17_4.79"
            }
        });
        let build = build_champion_build(103, Role::Mid, "16.24.1", Some(&ranking), &payloads)
            .expect("champion build");
        assert_eq!(build.patch, "16.24.1");
        assert_eq!(build.mode, GameMode::RankedSolo);
        assert_eq!(build.role, Some(Role::Mid));
        assert!((build.win_rate - 52.5).abs() < 0.01);
        assert!((build.pick_rate - 8.2).abs() < 0.01);

        // Estimated total games: 500000 / 0.5757 ≈ 868,508 and 100000 / 0.20 = 500,000.
        assert_eq!(build.analytics.total_games, 684_254);
        assert_eq!(build.runes.primary_style_id, 8100);
        assert_eq!(build.runes.sub_style_id, 8200);
        assert_eq!(build.runes.selected_perk_ids.len(), 9);
        assert_eq!(
            build.summoner_spells,
            [SummonerSpellId(4), SummonerSpellId(14)]
        );
        assert_eq!(build.skill_order.len(), 18);
        assert_eq!(build.skill_order[5], SkillKey::R);
        assert_eq!(build.skill_order[10], SkillKey::R);
        assert_eq!(build.skill_order[15], SkillKey::R);
        assert_eq!(
            build.items.starter,
            vec![ItemId(1056), ItemId(2003), ItemId(2003)]
        );
        assert_eq!(build.items.boots, vec![ItemId(3020), ItemId(3158)]);
        assert_eq!(
            build.items.core,
            vec![ItemId(3118), ItemId(4645), ItemId(3157)]
        );
        assert_eq!(build.items.situational, vec![ItemId(3089), ItemId(3135)]);
        assert_eq!(build.analytics.starting_sets[0].items[1].count, 2);
        assert_eq!(build.analytics.core_sets.len(), 2);
        assert_eq!(build.analytics.boots.len(), 3);
        assert_eq!(build.analytics.item_4.len(), 2);
        assert_eq!(build.analytics.item_5.len(), 1);
        assert_eq!(build.matchups.len(), 4);
        assert_eq!(build.matchups[0].opponent_id, ChampionId(69));
        assert_eq!(build.matchups[2].opponent_id, ChampionId(55));
        assert!((build.matchups[0].delta - 1.0).abs() < 0.01);
    }

    #[test]
    fn aggregates_stored_tencent_rows_into_snapshot() {
        let conn = Connection::open_in_memory().expect("memory db");
        init_schema(&conn).expect("schema");

        let ranking_payload = json!({
            "dtstatdate": "20261229",
            "datadetails": concat!(
                "1_103_T1_MIDDLE_52.54_8.15_3.33_517_1_0_0_",
                "1$517$50$0_1$61$46.2$-2.1_",
                "1$11$40.0$10$4#",
                "2_266_T2_TOP_51.0_6.0_4.0_103_0_0_0_",
                "1$103$47.0$-1.0_1$103$47.0$-1.0_",
                "1$103$53.0$2$1"
            )
        });
        conn.execute(
            "INSERT INTO tencent_rankings (patch, tier, lane, stat_date, payload_json, fetched_at)
             VALUES ('16.24', 26, 'ALL', '20261229', ?1, 1)",
            params![ranking_payload.to_string()],
        )
        .expect("ranking row");

        let champion_payload = json!({
            "build": {
                "starting_details": "1056_1_90.0_51.0",
                "shoes_details": "3020_1_80.0_52.0",
                "core_details": "3118,4645,3157_1_50.0_54.0",
                "forth_details": "",
                "fifth_details": "",
                "sixth_details": ""
            },
            "runeinfo": {
                "rune_top_details": "1_8112_ws_8112,8139,8140,8106,8210,8226,5005,5008,5001_50.0_51.0_200000"
            },
            "skill": {"data_details": "4_14_51.0_80.0"},
            "skill_point": {
                "detaildetails": "1,2,3:80.0:51.0@1,2,3,1,1,4,1,2,1,2,4,2,2,3,3_80.0_51.0"
            },
            "confront": {
                "high_op_details": "1_517_54.0_1.5",
                "low_op_details": "1_61_47.0_-1.2"
            }
        });
        conn.execute(
            "INSERT INTO tencent_champion_payloads
             (patch, tier, lane, champion_id, stat_date, payload_json, fetched_at)
             VALUES ('16.24', 255, 'MIDDLE', 103, '20261229', ?1, 1)",
            params![champion_payload.to_string()],
        )
        .expect("champion payload");
        conn.execute(
            "INSERT INTO tencent_meta (id, patch, tier, build_tier, updated_at)
             VALUES (1, '16.24', 26, 255, 1)",
            [],
        )
        .expect("meta");

        let snapshot = aggregate_tencent_from_db(&conn)
            .expect("aggregate")
            .expect("snapshot");
        assert_eq!(snapshot.patch, "16.24.1");
        assert_eq!(snapshot.builds.len(), 1);
        assert_eq!(snapshot.total_matches, 40_000);
        let entries = snapshot
            .tier_lists
            .get(&GameMode::RankedSolo)
            .expect("ranked tier list");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].champion_id, ChampionId(103));
        assert_eq!(entries[0].matches, 400_000);
        assert_eq!(entries[0].counters, vec![ChampionId(61)]);
        assert_eq!(entries[1].tier, Tier::A);

        let build = snapshot
            .builds
            .get(&build_key(
                GameMode::RankedSolo,
                ChampionId(103),
                Some(Role::Mid),
            ))
            .expect("ahri build");
        assert_eq!(build.analytics.total_games, 400_000);
        assert_eq!(build.items.core.len(), 3);
    }
}
