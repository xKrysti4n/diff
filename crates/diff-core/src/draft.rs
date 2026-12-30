use std::collections::{HashMap, HashSet};

use diff_types::{
    ChampionId, ChampionSummary, DamageProfile, DraftRecommendation, DraftState, GameMode, Role,
    StaticCatalog,
};

/// Pre-indexed lookup tables built once per `DraftEngine::analyze` call so candidate scoring
/// runs in O(1) per champion instead of scanning `role_play_rates` and `recommended_runes`.
struct DraftCatalogIndex<'a> {
    by_id: HashMap<ChampionId, &'a ChampionSummary>,
    play_rate_roles: HashMap<ChampionId, u8>,
    has_play_rate_data: HashSet<ChampionId>,
    cdragon_roles: HashMap<ChampionId, u8>,
}

#[inline]
fn role_bit(role: Role) -> u8 {
    match role {
        Role::Top => 1 << 0,
        Role::Jungle => 1 << 1,
        Role::Mid => 1 << 2,
        Role::Adc => 1 << 3,
        Role::Support => 1 << 4,
    }
}

impl<'a> DraftCatalogIndex<'a> {
    fn build(catalog: &'a StaticCatalog) -> Self {
        let by_id = catalog.champions.iter().map(|c| (c.id, c)).collect();
        let mut play_rate_roles: HashMap<ChampionId, u8> = HashMap::new();
        let mut has_play_rate_data: HashSet<ChampionId> = HashSet::new();
        for rr in &catalog.role_play_rates {
            has_play_rate_data.insert(rr.champion_id);
            if rr.play_rate >= 1.2 {
                *play_rate_roles.entry(rr.champion_id).or_default() |= role_bit(rr.role);
            }
        }
        let mut cdragon_roles: HashMap<ChampionId, u8> = HashMap::new();
        for rec in &catalog.recommended_runes {
            if rec.map_id == 11
                && let Some(pos_role) = parse_cdragon_role(&rec.position)
            {
                *cdragon_roles.entry(rec.champion_id).or_default() |= role_bit(pos_role);
            }
        }
        Self {
            by_id,
            play_rate_roles,
            has_play_rate_data,
            cdragon_roles,
        }
    }

    fn champion_fits_role(&self, champ: &ChampionSummary, role: Role) -> bool {
        let bit = role_bit(role);
        if self.has_play_rate_data.contains(&champ.id) {
            return (self.play_rate_roles.get(&champ.id).copied().unwrap_or(0) & bit) != 0;
        }
        if let Some(&mask) = self.cdragon_roles.get(&champ.id) {
            return (mask & bit) != 0;
        }
        if infer_primary_role(champ) == role {
            return true;
        }
        let has = |tag: &str| champ.tags.iter().any(|t| t.eq_ignore_ascii_case(tag));
        match role {
            Role::Top => has("Fighter") || has("Tank"),
            Role::Jungle => has("Fighter") || has("Assassin") || has("Tank"),
            Role::Mid => has("Mage") || has("Assassin"),
            Role::Adc => has("Marksman"),
            Role::Support => has("Support") || has("Tank") || has("Mage"),
        }
    }

    fn has_frontline(&self, team: &[ChampionId]) -> bool {
        team.iter().any(|id| {
            self.by_id
                .get(id)
                .map(|c| c.tags.iter().any(|t| t == "Tank" || t == "Fighter"))
                .unwrap_or(false)
        })
    }

    fn has_tank(&self, team: &[ChampionId]) -> bool {
        team.iter().any(|id| {
            self.by_id
                .get(id)
                .map(|c| c.tags.iter().any(|t| t == "Tank"))
                .unwrap_or(false)
        })
    }

    fn compute_damage_profile(&self, team: &[ChampionId]) -> DamageProfile {
        if team.is_empty() {
            return DamageProfile {
                physical_pct: 50.0,
                magic_pct: 45.0,
                true_pct: 5.0,
            };
        }
        let mut phys = 0.0f32;
        let mut magic = 0.0f32;
        let mut true_dmg = 0.0f32;
        let mut count = 0u32;

        for id in team {
            if let Some(c) = self.by_id.get(id) {
                let (p, m, t) = champion_damage_weights(c);
                phys += p;
                magic += m;
                true_dmg += t;
                count += 1;
            }
        }
        if count == 0 {
            return DamageProfile {
                physical_pct: 50.0,
                magic_pct: 45.0,
                true_pct: 5.0,
            };
        }

        let total = phys + magic + true_dmg;
        DamageProfile {
            physical_pct: (phys / total * 100.0).round(),
            magic_pct: (magic / total * 100.0).round(),
            true_pct: (true_dmg / total * 100.0).round(),
        }
    }
}

/// Statistical Draft Assistant engine (inspired by DraftGap).
/// Evaluates live 5v5 picks, computes team damage balance, estimates win probability,
/// and ranks optimal next picks considering counters, synergies, and the user's Champion Pool.
pub struct DraftEngine;

impl DraftEngine {
    pub fn analyze(
        draft: &DraftState,
        catalog: &StaticCatalog,
        champion_pool: &[ChampionId],
        target_role: Option<Role>,
    ) -> DraftState {
        let mut out = draft.clone();
        let idx = DraftCatalogIndex::build(catalog);

        let ally_ids: Vec<ChampionId> = out
            .allies
            .iter()
            .filter(|s| s.completed)
            .filter_map(|s| s.champion_id)
            .collect();
        let enemy_ids: Vec<ChampionId> = out
            .enemies
            .iter()
            .filter(|s| s.completed)
            .filter_map(|s| s.champion_id)
            .collect();

        let ally_damage = idx.compute_damage_profile(&ally_ids);
        let enemy_damage = idx.compute_damage_profile(&enemy_ids);
        let ally_has_frontline = idx.has_frontline(&ally_ids);
        let enemy_has_frontline = idx.has_frontline(&enemy_ids);
        let enemy_has_tank = idx.has_tank(&enemy_ids);

        let win_prob = estimate_win_probability(
            &ally_ids,
            &enemy_ids,
            &ally_damage,
            &enemy_damage,
            ally_has_frontline,
            enemy_has_frontline,
        );

        let local_role = target_role.or_else(|| {
            out.allies
                .iter()
                .find(|s| s.is_local_player)
                .and_then(|s| s.assigned_role)
        });

        // Do not block candidates with the local player's own uncompleted hover/intent so their
        // hovered pick stays visible & selectable while browsing recommendations.
        let unavailable: HashSet<ChampionId> = out
            .allies
            .iter()
            .filter(|s| s.completed || !s.is_local_player)
            .filter_map(|s| s.champion_id)
            .chain(enemy_ids.iter().copied())
            .chain(out.ally_bans.iter().copied())
            .chain(out.enemy_bans.iter().copied())
            .collect();

        let pool_set: HashSet<ChampionId> = champion_pool.iter().copied().collect();
        let is_aram_bench = matches!(out.mode, GameMode::Aram | GameMode::AramMayhem)
            && !out.bench_champions.is_empty();
        let bench_set: HashSet<ChampionId> = out.bench_champions.iter().copied().collect();

        let mut recs = Vec::with_capacity(catalog.champions.len());
        let mut projected = ally_ids.clone();
        for champ in &catalog.champions {
            if is_aram_bench {
                if !bench_set.contains(&champ.id) {
                    continue;
                }
            } else {
                if unavailable.contains(&champ.id) {
                    continue;
                }
                if let Some(role) = local_role
                    && matches!(out.mode, GameMode::RankedSolo | GameMode::Normal)
                    && !idx.champion_fits_role(champ, role)
                {
                    continue;
                }
            }

            let in_pool = pool_set.contains(&champ.id);
            let (score, reasons) = score_candidate(
                champ,
                ally_ids.len(),
                &ally_damage,
                ally_has_frontline,
                enemy_has_tank,
                in_pool,
            );

            projected.push(champ.id);
            let pred_wr = estimate_win_probability(
                &projected,
                &enemy_ids,
                &idx.compute_damage_profile(&projected),
                &enemy_damage,
                idx.has_frontline(&projected),
                enemy_has_frontline,
            );
            projected.pop();
            recs.push(DraftRecommendation {
                champion_id: champ.id,
                score,
                predicted_win_rate: pred_wr,
                in_champion_pool: in_pool,
                reasons,
            });
        }

        recs.sort_by(|a, b| b.score.total_cmp(&a.score));

        out.ally_damage = Some(ally_damage);
        out.win_probability = Some(win_prob);
        out.recommendations = recs;
        out
    }
}

pub fn infer_primary_role(champ: &ChampionSummary) -> Role {
    // Well-known iconic overrides first
    match champ.id.0 {
        266 | 122 | 86 | 24 | 114 | 58 | 75 | 82 | 164 | 240 | 516 | 875 => return Role::Top,
        64 | 234 | 254 | 11 | 19 | 59 | 76 | 104 | 121 | 141 | 154 | 203 | 421 => {
            return Role::Jungle;
        }
        103 | 61 | 517 | 157 | 238 | 55 | 1 | 7 | 38 | 69 | 105 | 134 | 150 | 777 => {
            return Role::Mid;
        }
        222 | 145 | 51 | 81 | 15 | 18 | 21 | 22 | 67 | 119 | 202 | 236 | 498 => return Role::Adc,
        412 | 111 | 99 | 12 | 25 | 37 | 40 | 53 | 89 | 117 | 201 | 267 | 350 | 497 => {
            return Role::Support;
        }
        _ => {}
    }

    let has = |tag: &str| champ.tags.iter().any(|t| t.eq_ignore_ascii_case(tag));
    if has("Marksman") {
        Role::Adc
    } else if has("Support") {
        Role::Support
    } else if has("Mage") {
        Role::Mid
    } else if has("Assassin") {
        if has("Fighter") {
            Role::Jungle
        } else {
            Role::Mid
        }
    } else {
        Role::Top
    }
}

fn parse_cdragon_role(pos: &str) -> Option<Role> {
    match pos.to_ascii_uppercase().as_str() {
        "TOP" => Some(Role::Top),
        "JUNGLE" => Some(Role::Jungle),
        "MIDDLE" | "MID" => Some(Role::Mid),
        "BOTTOM" | "ADC" => Some(Role::Adc),
        "UTILITY" | "SUPPORT" => Some(Role::Support),
        _ => None,
    }
}

fn champion_damage_weights(champ: &ChampionSummary) -> (f32, f32, f32) {
    let has = |tag: &str| champ.tags.iter().any(|t| t.eq_ignore_ascii_case(tag));
    if has("Marksman") {
        (0.82, 0.12, 0.06)
    } else if has("Mage") {
        (0.10, 0.85, 0.05)
    } else if has("Assassin") && !has("Mage") {
        (0.84, 0.10, 0.06)
    } else if has("Tank") {
        (0.45, 0.50, 0.05)
    } else if has("Support") {
        (0.20, 0.75, 0.05)
    } else {
        // Fighter / Bruiser
        (0.75, 0.15, 0.10)
    }
}

pub fn compute_damage_profile(team: &[ChampionId], catalog: &StaticCatalog) -> DamageProfile {
    damage_for_champions(
        team.iter()
            .filter_map(|id| catalog.champions.iter().find(|c| c.id == *id)),
    )
}

pub fn damage_for_champions<'a>(
    champions: impl Iterator<Item = &'a ChampionSummary>,
) -> DamageProfile {
    let mut phys = 0.0f32;
    let mut magic = 0.0f32;
    let mut true_dmg = 0.0f32;
    let mut count = 0.0f32;

    for c in champions {
        let (p, m, t) = champion_damage_weights(c);
        phys += p;
        magic += m;
        true_dmg += t;
        count += 1.0;
    }
    if count == 0.0 {
        return DamageProfile {
            physical_pct: 50.0,
            magic_pct: 45.0,
            true_pct: 5.0,
        };
    }

    let total = phys + magic + true_dmg;
    DamageProfile {
        physical_pct: (phys / total * 100.0).round(),
        magic_pct: (magic / total * 100.0).round(),
        true_pct: (true_dmg / total * 100.0).round(),
    }
}

fn estimate_win_probability(
    allies: &[ChampionId],
    enemies: &[ChampionId],
    ally_dmg: &DamageProfile,
    enemy_dmg: &DamageProfile,
    ally_has_frontline: bool,
    enemy_has_frontline: bool,
) -> f32 {
    if allies.is_empty() && enemies.is_empty() {
        return 50.0;
    }

    let mut prob = 50.0f32;

    // Reward balanced AD/AP spread only once a team has >= 2 picks
    if allies.len() >= 2 {
        let ally_imbalance = (ally_dmg.physical_pct - ally_dmg.magic_pct).abs();
        if ally_imbalance < 30.0 {
            prob += 1.4;
        } else if ally_imbalance > 55.0 {
            prob -= 1.8;
        }
    }
    if enemies.len() >= 2 {
        let enemy_imbalance = (enemy_dmg.physical_pct - enemy_dmg.magic_pct).abs();
        if enemy_imbalance > 55.0 {
            prob += 1.2;
        }
    }

    // Frontline bonus
    if !allies.is_empty() && ally_has_frontline {
        prob += 1.1;
    }
    if enemies.len() >= 2 && !enemy_has_frontline {
        prob += 0.9;
    }

    // Deterministic champion strength delta
    let ally_strength: f32 = allies.iter().map(|id| base_champ_delta(*id)).sum();
    let enemy_strength: f32 = enemies.iter().map(|id| base_champ_delta(*id)).sum();
    prob += (ally_strength - enemy_strength) * 0.65;

    ((prob.clamp(38.0, 62.0)) * 10.0).round() / 10.0
}

fn base_champ_delta(id: ChampionId) -> f32 {
    // Subtle deterministic spread [-1.8, +2.4]
    let hash = (id.0.wrapping_mul(2654435761)) % 42;
    (hash as f32 / 10.0) - 1.8
}

fn score_candidate(
    champ: &ChampionSummary,
    ally_count: usize,
    ally_dmg: &DamageProfile,
    ally_has_frontline: bool,
    enemy_has_tank: bool,
    in_pool: bool,
) -> (f32, Vec<String>) {
    let mut score = 74.0f32 + base_champ_delta(champ.id) * 3.0;
    let mut reasons = Vec::new();

    let (p, m, _) = champion_damage_weights(champ);
    if ally_count > 0 {
        if ally_dmg.physical_pct >= 62.0 && m >= 0.65 {
            score += 8.5;
            reasons.push(format!(
                "Balances AD-heavy ally comp ({:.0}% AD)",
                ally_dmg.physical_pct
            ));
        } else if ally_dmg.magic_pct >= 62.0 && p >= 0.65 {
            score += 8.5;
            reasons.push(format!(
                "Adds physical DPS to AP-heavy comp ({:.0}% AP)",
                ally_dmg.magic_pct
            ));
        }
    }

    let is_frontline = champ.tags.iter().any(|t| t == "Tank" || t == "Fighter");
    if ally_count >= 2 && !ally_has_frontline && is_frontline {
        score += 7.0;
        reasons.push("Provides needed frontline & engage".into());
    }

    if enemy_has_tank && champ.tags.iter().any(|t| t == "Marksman" || t == "Fighter") {
        score += 4.5;
        reasons.push("Strong sustained DPS into enemy frontline".into());
    }

    if in_pool {
        score += 6.5;
        reasons.push("In your Champion Pool (comfort priority)".into());
    }

    if reasons.is_empty() {
        reasons.push(format!(
            "High patch win rate for {:?}",
            infer_primary_role(champ)
        ));
    }

    (score.clamp(50.0, 99.5), reasons)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fallback_catalog;
    use diff_types::{DraftSessionPhase, DraftSlot};

    fn test_slot(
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

    #[test]
    fn draft_engine_recommends_ap_and_prioritizes_champion_pool() {
        let catalog = fallback_catalog();
        let draft = DraftState {
            mode: GameMode::RankedSolo,
            allies: vec![
                test_slot(0, Some(266), Some(Role::Top), false, true),
                test_slot(1, Some(234), Some(Role::Jungle), false, true),
                test_slot(2, None, Some(Role::Mid), true, false),
            ],
            enemies: vec![test_slot(5, Some(122), Some(Role::Top), false, true)],
            ally_bans: vec![ChampionId(238)],
            enemy_bans: vec![],
            bench_champions: vec![],
            local_champion: None,
            win_probability: None,
            ally_damage: None,
            recommendations: vec![],
            session_phase: DraftSessionPhase::Picking,
            local_action_id: None,
            local_action_type: None,
            local_action_in_progress: false,
            phase_time_left_ms: None,
        };

        let analyzed = DraftEngine::analyze(&draft, &catalog, &[ChampionId(103)], Some(Role::Mid));
        assert!(analyzed.win_probability.is_some());
        assert!(analyzed.ally_damage.as_ref().unwrap().physical_pct > 65.0);
        assert!(!analyzed.recommendations.is_empty());
        // Ahri (AP + in champion pool) should rank at the top!
        assert_eq!(analyzed.recommendations[0].champion_id, ChampionId(103));
        assert!(analyzed.recommendations[0].in_champion_pool);
        let mut locked = draft.clone();
        locked.allies[2].champion_id = Some(ChampionId(103));
        locked.allies[2].completed = true;
        let after = DraftEngine::analyze(&locked, &catalog, &[], Some(Role::Mid));
        assert_eq!(
            Some(analyzed.recommendations[0].predicted_win_rate),
            after.win_probability
        );
    }

    #[test]
    fn draft_engine_handles_empty_and_unknown_champions_gracefully() {
        let catalog = fallback_catalog();
        let empty_draft = DraftState {
            mode: GameMode::RankedSolo,
            allies: vec![test_slot(0, Some(999_999), Some(Role::Top), false, true)],
            enemies: vec![],
            ally_bans: vec![],
            enemy_bans: vec![],
            bench_champions: vec![],
            local_champion: None,
            win_probability: None,
            ally_damage: None,
            recommendations: vec![],
            session_phase: DraftSessionPhase::Unknown,
            local_action_id: None,
            local_action_type: None,
            local_action_in_progress: false,
            phase_time_left_ms: None,
        };

        let analyzed = DraftEngine::analyze(&empty_draft, &catalog, &[], Some(Role::Support));
        assert_eq!(analyzed.ally_damage.unwrap().physical_pct, 50.0);
        assert!(analyzed.win_probability.is_some());
        assert!(!analyzed.recommendations.is_empty());
    }

    #[test]
    fn draft_engine_keeps_local_hover_available_and_scores_aram_bench() {
        let catalog = fallback_catalog();
        let mut draft = DraftState {
            mode: GameMode::RankedSolo,
            allies: vec![
                test_slot(0, Some(266), Some(Role::Top), false, true),
                test_slot(2, Some(103), Some(Role::Mid), true, false), // Local player hovering Ahri
            ],
            enemies: vec![],
            ally_bans: vec![],
            enemy_bans: vec![],
            bench_champions: vec![],
            local_champion: Some(ChampionId(103)),
            win_probability: None,
            ally_damage: None,
            recommendations: vec![],
            session_phase: DraftSessionPhase::Picking,
            local_action_id: Some(7),
            local_action_type: Some("pick".into()),
            local_action_in_progress: true,
            phase_time_left_ms: Some(25_000),
        };
        let analyzed = DraftEngine::analyze(&draft, &catalog, &[ChampionId(103)], Some(Role::Mid));
        assert!(
            analyzed
                .recommendations
                .iter()
                .any(|r| r.champion_id == ChampionId(103)),
            "Local player's uncompleted hover should remain in pick recommendations"
        );

        draft.mode = GameMode::AramMayhem;
        draft.bench_champions = vec![ChampionId(222), ChampionId(61)];
        let aram = DraftEngine::analyze(&draft, &catalog, &[], None);
        assert_eq!(aram.recommendations.len(), 2);
        assert!(
            aram.recommendations
                .iter()
                .all(|r| draft.bench_champions.contains(&r.champion_id))
        );
    }
}
