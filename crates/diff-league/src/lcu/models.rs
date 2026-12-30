use std::collections::HashSet;

use diff_types::{AppPhase, ChampionId, DraftSessionPhase, DraftSlot, DraftState, GameMode, Role};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuGameflowSession {
    #[serde(default)]
    pub phase: String,
    #[serde(default)]
    pub game_data: LcuGameData,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuGameData {
    #[serde(default)]
    pub queue: LcuQueueInfo,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuQueueInfo {
    #[serde(default)]
    pub id: u32,
    #[serde(default)]
    pub game_mode: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuBenchChampion {
    #[serde(default)]
    pub champion_id: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuChampSelectTimer {
    #[serde(default)]
    pub phase: String,
    #[serde(default)]
    pub adjusted_time_left_in_phase: i64,
    #[serde(default)]
    pub total_time_in_phase: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuChampSelectSession {
    #[serde(default)]
    pub local_player_cell_id: i64,
    #[serde(default)]
    pub my_team: Vec<LcuTeamMember>,
    #[serde(default)]
    pub their_team: Vec<LcuTeamMember>,
    #[serde(default)]
    pub bench_champions: Vec<LcuBenchChampion>,
    #[serde(default)]
    pub bans: LcuBans,
    #[serde(default)]
    pub actions: Vec<Vec<LcuChampSelectAction>>,
    #[serde(default)]
    pub timer: LcuChampSelectTimer,
    #[serde(default)]
    pub is_spectating: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuTeamMember {
    #[serde(default)]
    pub cell_id: i64,
    #[serde(default)]
    pub champion_id: u32,
    #[serde(default)]
    pub champion_pick_intent: u32,
    #[serde(default)]
    pub assigned_position: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuBans {
    #[serde(default)]
    pub my_team_bans: Vec<u32>,
    #[serde(default)]
    pub their_team_bans: Vec<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuChampSelectAction {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub actor_cell_id: i64,
    #[serde(default)]
    pub champion_id: u32,
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub is_in_progress: bool,
    #[serde(default)]
    pub is_ally_action: bool,
    #[serde(rename = "type", default)]
    pub action_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuRunePage {
    pub id: u64,
    pub name: String,
    pub primary_style_id: u32,
    pub sub_style_id: u32,
    pub selected_perk_ids: Vec<u32>,
    pub current: bool,
    #[serde(default)]
    pub is_editable: bool,
    #[serde(default)]
    pub is_deletable: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuCreateRunePage {
    pub name: String,
    pub primary_style_id: u32,
    pub sub_style_id: u32,
    pub selected_perk_ids: Vec<u32>,
    pub current: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuMySelectionPatch {
    pub spell1_id: u32,
    pub spell2_id: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuActionPatch {
    pub champion_id: u32,
    pub completed: bool,
}

pub fn map_gameflow_phase(phase: &str) -> AppPhase {
    match phase {
        "ChampSelect" => AppPhase::ChampSelect,
        "InProgress" | "GameStart" | "Reconnect" => AppPhase::InGame,
        "Lobby" | "Matchmaking" | "ReadyCheck" | "WaitingForStats" | "PreEndOfGame"
        | "EndOfGame" => AppPhase::Lobby,
        _ => AppPhase::Lobby,
    }
}

pub fn map_queue_to_game_mode(queue_id: u32, game_mode: &str, queue_name: &str) -> GameMode {
    let lower_mode = game_mode.to_lowercase();
    let lower_name = queue_name.to_lowercase();

    if lower_mode == "kiwi"
        || lower_mode == "mayhem"
        || lower_name.contains("mayhem")
        || lower_name.contains("chaos")
        || matches!(queue_id, 2400..=2450 | 3240 | 3270 | 3280)
    {
        return GameMode::AramMayhem;
    }
    if lower_mode == "cherry"
        || lower_mode == "arena"
        || lower_name.contains("arena")
        || matches!(queue_id, 1700..=1750)
    {
        return GameMode::Arena;
    }
    if lower_mode == "aram" || queue_id == 450 {
        return GameMode::Aram;
    }
    if queue_id == 420 || queue_id == 440 || lower_name.contains("ranked") {
        return GameMode::RankedSolo;
    }
    GameMode::Normal
}

pub fn map_position_to_role(pos: &str) -> Option<Role> {
    match pos.to_lowercase().as_str() {
        "top" => Some(Role::Top),
        "jungle" => Some(Role::Jungle),
        "middle" | "mid" => Some(Role::Mid),
        "bottom" | "adc" => Some(Role::Adc),
        "utility" | "support" => Some(Role::Support),
        _ => None,
    }
}

fn infer_session_phase(session: &LcuChampSelectSession, mode: GameMode) -> DraftSessionPhase {
    let timer_upper = session.timer.phase.trim().to_ascii_uppercase();
    match timer_upper.as_str() {
        "PLANNING" => return DraftSessionPhase::Planning,
        "FINALIZATION" | "GAME_STARTING" => return DraftSessionPhase::Finalization,
        _ => {}
    }

    let flat: Vec<&LcuChampSelectAction> = session.actions.iter().flatten().collect();
    if flat.is_empty() {
        if matches!(mode, GameMode::Aram | GameMode::AramMayhem)
            || session.my_team.iter().any(|m| m.champion_id > 0)
        {
            return DraftSessionPhase::Finalization;
        }
        return DraftSessionPhase::Unknown;
    }

    if flat
        .iter()
        .any(|a| a.is_in_progress && a.action_type == "ban")
    {
        return DraftSessionPhase::Banning;
    }
    if flat
        .iter()
        .any(|a| a.is_in_progress && a.action_type == "pick")
    {
        return DraftSessionPhase::Picking;
    }

    let any_open_ban = flat.iter().any(|a| !a.completed && a.action_type == "ban");
    let any_open_pick = flat.iter().any(|a| !a.completed && a.action_type == "pick");
    if any_open_ban {
        DraftSessionPhase::Banning
    } else if any_open_pick {
        DraftSessionPhase::Picking
    } else {
        DraftSessionPhase::Finalization
    }
}

pub fn map_champ_select_to_draft(session: &LcuChampSelectSession, mode: GameMode) -> DraftState {
    let flat_actions: Vec<&LcuChampSelectAction> = session.actions.iter().flatten().collect();
    let timer_upper = session.timer.phase.trim().to_ascii_uppercase();
    let in_finalization = matches!(timer_upper.as_str(), "FINALIZATION" | "GAME_STARTING");

    let is_completed_pick = |cell_id: i64| -> bool {
        flat_actions
            .iter()
            .any(|a| a.action_type == "pick" && a.actor_cell_id == cell_id && a.completed)
    };
    let in_progress_action_for = |cell_id: i64| -> Option<&LcuChampSelectAction> {
        flat_actions
            .iter()
            .copied()
            .find(|a| a.actor_cell_id == cell_id && a.is_in_progress && !a.completed)
    };
    let active_pick_champ = |cell_id: i64| -> Option<u32> {
        flat_actions
            .iter()
            .find(|a| {
                a.action_type == "pick"
                    && a.actor_cell_id == cell_id
                    && a.is_in_progress
                    && a.champion_id > 0
            })
            .map(|a| a.champion_id)
    };

    let map_member = |m: &LcuTeamMember| -> DraftSlot {
        let locked = m.champion_id > 0
            && (is_completed_pick(m.cell_id)
                || in_finalization
                || matches!(mode, GameMode::Aram | GameMode::AramMayhem));
        let active_pick = active_pick_champ(m.cell_id);
        let champ = if m.champion_id > 0 {
            Some(ChampionId(m.champion_id))
        } else if let Some(cid) = active_pick {
            Some(ChampionId(cid))
        } else if m.champion_pick_intent > 0 {
            Some(ChampionId(m.champion_pick_intent))
        } else {
            None
        };
        let is_acting = in_progress_action_for(m.cell_id).is_some();
        let is_hovering = champ.is_some() && !locked;

        DraftSlot {
            cell_id: m.cell_id.max(0) as u32,
            champion_id: champ,
            assigned_role: map_position_to_role(&m.assigned_position),
            is_local_player: m.cell_id == session.local_player_cell_id,
            completed: locked,
            is_acting,
            is_hovering,
        }
    };

    let allies: Vec<DraftSlot> = session.my_team.iter().map(map_member).collect();
    let enemies: Vec<DraftSlot> = session.their_team.iter().map(map_member).collect();

    let local_champion = allies
        .iter()
        .find(|s| s.is_local_player)
        .and_then(|s| s.champion_id);

    // Collect bans from BOTH `session.bans` and completed `ban` actions in `session.actions`
    // (Riot LCU often leaves `session.bans.*` empty until ten_bans_reveal finishes).
    let ally_cells: HashSet<i64> = session.my_team.iter().map(|m| m.cell_id).collect();
    let enemy_cells: HashSet<i64> = session.their_team.iter().map(|m| m.cell_id).collect();

    let mut ally_bans: Vec<ChampionId> = Vec::new();
    let mut ally_ban_seen: HashSet<ChampionId> = HashSet::new();
    for &id in &session.bans.my_team_bans {
        if id > 0 && ally_ban_seen.insert(ChampionId(id)) {
            ally_bans.push(ChampionId(id));
        }
    }

    let mut enemy_bans: Vec<ChampionId> = Vec::new();
    let mut enemy_ban_seen: HashSet<ChampionId> = HashSet::new();
    for &id in &session.bans.their_team_bans {
        if id > 0 && enemy_ban_seen.insert(ChampionId(id)) {
            enemy_bans.push(ChampionId(id));
        }
    }

    for action in &flat_actions {
        if action.action_type == "ban" && action.completed && action.champion_id > 0 {
            let cid = ChampionId(action.champion_id);
            let is_ally = ally_cells.contains(&action.actor_cell_id)
                || (!enemy_cells.contains(&action.actor_cell_id) && action.is_ally_action);
            if is_ally {
                if ally_ban_seen.insert(cid) {
                    ally_bans.push(cid);
                }
            } else if enemy_ban_seen.insert(cid) {
                enemy_bans.push(cid);
            }
        }
    }

    let bench_champions = session
        .bench_champions
        .iter()
        .map(|b| b.champion_id)
        .filter(|&id| id > 0)
        .map(ChampionId)
        .collect();

    // Find the local player's currently active (in-progress) or next upcoming action
    let local_in_progress = in_progress_action_for(session.local_player_cell_id);
    let local_next_action = local_in_progress.or_else(|| {
        flat_actions.iter().copied().find(|a| {
            a.actor_cell_id == session.local_player_cell_id
                && !a.completed
                && matches!(a.action_type.as_str(), "ban" | "pick")
        })
    });
    let local_action_id = local_next_action.map(|a| a.id);
    let local_action_type = local_next_action.map(|a| a.action_type.clone());
    let local_action_in_progress = local_in_progress.is_some();

    let session_phase = infer_session_phase(session, mode);
    let phase_time_left_ms = if session.timer.adjusted_time_left_in_phase > 0 {
        Some(session.timer.adjusted_time_left_in_phase)
    } else {
        None
    };

    DraftState {
        mode,
        allies,
        enemies,
        ally_bans,
        enemy_bans,
        bench_champions,
        local_champion,
        win_probability: None,
        ally_damage: None,
        recommendations: Vec::new(),
        session_phase,
        local_action_id,
        local_action_type,
        local_action_in_progress,
        phase_time_left_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_lcu_queue_ids_to_game_mode_including_custom_aram_chaos() {
        assert_eq!(
            map_queue_to_game_mode(3270, "KIWI", "ARAM: Chaos"),
            GameMode::AramMayhem
        );
        assert_eq!(
            map_queue_to_game_mode(2400, "KIWI", "ARAM Mayhem"),
            GameMode::AramMayhem
        );
        assert_eq!(map_queue_to_game_mode(450, "ARAM", "ARAM"), GameMode::Aram);
        assert_eq!(
            map_queue_to_game_mode(420, "CLASSIC", "Ranked Solo/Duo"),
            GameMode::RankedSolo
        );
        assert_eq!(
            map_queue_to_game_mode(1700, "CHERRY", "Arena"),
            GameMode::Arena
        );
    }

    #[test]
    fn maps_lcu_champ_select_into_draft_state() {
        let session = LcuChampSelectSession {
            local_player_cell_id: 2,
            my_team: vec![
                LcuTeamMember {
                    cell_id: 2,
                    champion_id: 103,
                    champion_pick_intent: 0,
                    assigned_position: "middle".into(),
                },
                LcuTeamMember {
                    cell_id: 3,
                    champion_id: 0,
                    champion_pick_intent: 222,
                    assigned_position: "bottom".into(),
                },
            ],
            their_team: vec![LcuTeamMember {
                cell_id: 7,
                champion_id: 517,
                champion_pick_intent: 0,
                assigned_position: "middle".into(),
            }],
            bench_champions: vec![],
            bans: LcuBans {
                my_team_bans: vec![238, 0],
                their_team_bans: vec![157],
            },
            actions: vec![vec![LcuChampSelectAction {
                id: 10,
                actor_cell_id: 2,
                champion_id: 103,
                completed: true,
                is_in_progress: false,
                is_ally_action: true,
                action_type: "pick".into(),
            }]],
            timer: LcuChampSelectTimer {
                phase: "FINALIZATION".into(),
                adjusted_time_left_in_phase: 28_000,
                total_time_in_phase: 30_000,
            },
            is_spectating: false,
        };

        let draft = map_champ_select_to_draft(&session, GameMode::RankedSolo);
        assert_eq!(draft.local_champion, Some(ChampionId(103)));
        assert_eq!(draft.allies.len(), 2);
        assert!(draft.allies[0].completed);
        assert!(!draft.allies[0].is_hovering);
        assert_eq!(draft.allies[0].assigned_role, Some(Role::Mid));
        assert_eq!(draft.allies[1].champion_id, Some(ChampionId(222)));
        assert!(draft.allies[1].is_hovering);
        assert!(!draft.allies[1].completed);
        assert_eq!(draft.ally_bans, vec![ChampionId(238)]);
        assert_eq!(draft.enemy_bans, vec![ChampionId(157)]);
        assert_eq!(draft.session_phase, DraftSessionPhase::Finalization);
        assert_eq!(draft.phase_time_left_ms, Some(28_000));
    }

    #[test]
    fn extracts_bans_from_actions_and_detects_local_turn() {
        let session = LcuChampSelectSession {
            local_player_cell_id: 1,
            my_team: vec![
                LcuTeamMember {
                    cell_id: 0,
                    champion_id: 0,
                    champion_pick_intent: 0,
                    assigned_position: "utility".into(),
                },
                LcuTeamMember {
                    cell_id: 1,
                    champion_id: 0,
                    champion_pick_intent: 103,
                    assigned_position: "middle".into(),
                },
            ],
            their_team: vec![LcuTeamMember {
                cell_id: 5,
                champion_id: 0,
                champion_pick_intent: 0,
                assigned_position: "".into(),
            }],
            bench_champions: vec![],
            bans: LcuBans::default(), // Empty until ten_bans_reveal
            actions: vec![vec![
                LcuChampSelectAction {
                    id: 1,
                    actor_cell_id: 0,
                    champion_id: 238,
                    completed: true,
                    is_in_progress: false,
                    is_ally_action: true,
                    action_type: "ban".into(),
                },
                LcuChampSelectAction {
                    id: 2,
                    actor_cell_id: 1,
                    champion_id: 0,
                    completed: false,
                    is_in_progress: true,
                    is_ally_action: true,
                    action_type: "ban".into(),
                },
                LcuChampSelectAction {
                    id: 3,
                    actor_cell_id: 5,
                    champion_id: 157,
                    completed: true,
                    is_in_progress: false,
                    is_ally_action: false,
                    action_type: "ban".into(),
                },
            ]],
            timer: LcuChampSelectTimer {
                phase: "BAN_PICK".into(),
                adjusted_time_left_in_phase: 19_500,
                total_time_in_phase: 27_000,
            },
            is_spectating: false,
        };

        let draft = map_champ_select_to_draft(&session, GameMode::RankedSolo);
        assert_eq!(draft.session_phase, DraftSessionPhase::Banning);
        assert_eq!(draft.ally_bans, vec![ChampionId(238)]);
        assert_eq!(draft.enemy_bans, vec![ChampionId(157)]);
        assert_eq!(draft.local_action_id, Some(2));
        assert_eq!(draft.local_action_type.as_deref(), Some("ban"));
        assert!(draft.local_action_in_progress);
        assert!(draft.allies[1].is_acting);
        assert!(draft.allies[1].is_hovering);
        assert_eq!(draft.allies[1].champion_id, Some(ChampionId(103)));
    }
}
