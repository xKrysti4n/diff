use diff_types::{AppPhase, ChampionId, DraftSlot, DraftState, GameMode, Role};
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
    pub actor_cell_id: i64,
    #[serde(default)]
    pub champion_id: u32,
    #[serde(default)]
    pub completed: bool,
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

pub fn map_champ_select_to_draft(session: &LcuChampSelectSession, mode: GameMode) -> DraftState {
    let is_completed_pick = |cell_id: i64| -> bool {
        session
            .actions
            .iter()
            .flatten()
            .any(|a| a.action_type == "pick" && a.actor_cell_id == cell_id && a.completed)
    };

    let map_member = |m: &LcuTeamMember| -> DraftSlot {
        let champ = if m.champion_id > 0 {
            Some(ChampionId(m.champion_id))
        } else if m.champion_pick_intent > 0 {
            Some(ChampionId(m.champion_pick_intent))
        } else {
            None
        };
        DraftSlot {
            cell_id: m.cell_id.max(0) as u32,
            champion_id: champ,
            assigned_role: map_position_to_role(&m.assigned_position),
            is_local_player: m.cell_id == session.local_player_cell_id,
            completed: m.champion_id > 0
                && (is_completed_pick(m.cell_id)
                    || matches!(mode, GameMode::Aram | GameMode::AramMayhem)),
        }
    };

    let allies: Vec<DraftSlot> = session.my_team.iter().map(map_member).collect();
    let enemies: Vec<DraftSlot> = session.their_team.iter().map(map_member).collect();

    let local_champion = allies
        .iter()
        .find(|s| s.is_local_player)
        .and_then(|s| s.champion_id);

    let ally_bans = session
        .bans
        .my_team_bans
        .iter()
        .copied()
        .filter(|&id| id > 0)
        .map(ChampionId)
        .collect();
    let enemy_bans = session
        .bans
        .their_team_bans
        .iter()
        .copied()
        .filter(|&id| id > 0)
        .map(ChampionId)
        .collect();

    let bench_champions = session
        .bench_champions
        .iter()
        .map(|b| b.champion_id)
        .filter(|&id| id > 0)
        .map(ChampionId)
        .collect();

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
                actor_cell_id: 2,
                champion_id: 103,
                completed: true,
                action_type: "pick".into(),
            }]],
        };

        let draft = map_champ_select_to_draft(&session, GameMode::RankedSolo);
        assert_eq!(draft.local_champion, Some(ChampionId(103)));
        assert_eq!(draft.allies.len(), 2);
        assert!(draft.allies[0].completed);
        assert_eq!(draft.allies[0].assigned_role, Some(Role::Mid));
        assert_eq!(draft.allies[1].champion_id, Some(ChampionId(222)));
        assert_eq!(draft.ally_bans, vec![ChampionId(238)]);
        assert_eq!(draft.enemy_bans, vec![ChampionId(157)]);
    }
}
