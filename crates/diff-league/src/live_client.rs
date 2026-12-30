//! Live Client Data API poller (`https://127.0.0.1:2999/liveclientdata/allgamedata`).
//! Uses safe loopback polling with exponential backoff when no match is active.

use std::sync::Arc;
use std::time::Duration;

use diff_core::AppCore;
use diff_types::{
    AppEvent, AppPhase, ChampionId, GameMode, ItemId, LiveGamePlayer, LiveGameState, Role,
    StaticCatalog,
};
use serde::Deserialize;
use tracing::{debug, info};

use crate::lcu::map_position_to_role;

const LIVE_CLIENT_URL: &str = "https://127.0.0.1:2999/liveclientdata/allgamedata";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllGameData {
    pub active_player: ActivePlayer,
    #[serde(default)]
    pub all_players: Vec<LivePlayer>,
    pub game_data: LiveGameData,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivePlayer {
    #[serde(default)]
    pub level: u8,
    #[serde(default)]
    pub riot_id: String,
    #[serde(default)]
    pub summoner_name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LivePlayerScores {
    #[serde(default)]
    pub kills: u16,
    #[serde(default)]
    pub deaths: u16,
    #[serde(default)]
    pub assists: u16,
    #[serde(default)]
    pub creep_score: u16,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LivePlayer {
    #[serde(default)]
    pub champion_name: String,
    #[serde(default)]
    pub riot_id: String,
    #[serde(default)]
    pub summoner_name: String,
    #[serde(default)]
    pub team: String,
    #[serde(default)]
    pub position: String,
    #[serde(default)]
    pub level: u8,
    #[serde(default)]
    pub scores: LivePlayerScores,
    #[serde(default)]
    pub items: Vec<LiveItem>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveItem {
    #[serde(rename = "itemID")]
    pub item_id: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveGameData {
    #[serde(default)]
    pub game_mode: String,
    #[serde(default)]
    pub game_time: f32,
}

fn normalize_champ_token(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn resolve_champion_id(name: &str, catalog: &StaticCatalog) -> ChampionId {
    let lower = name.trim().to_lowercase();
    if let Some(c) = catalog
        .champions
        .iter()
        .find(|c| c.name.to_lowercase() == lower || c.key.to_lowercase() == lower)
    {
        return c.id;
    }
    let norm = normalize_champ_token(name);
    if norm == "wukong"
        && let Some(c) = catalog
            .champions
            .iter()
            .find(|c| c.key.eq_ignore_ascii_case("MonkeyKing"))
    {
        return c.id;
    }
    catalog
        .champions
        .iter()
        .find(|c| normalize_champ_token(&c.name) == norm || normalize_champ_token(&c.key) == norm)
        .map(|c| c.id)
        .unwrap_or(ChampionId(0))
}

pub fn map_live_game_data(data: &AllGameData, catalog: &StaticCatalog) -> Option<LiveGameState> {
    let local_idx = data
        .all_players
        .iter()
        .position(|p| {
            (!data.active_player.riot_id.is_empty() && p.riot_id == data.active_player.riot_id)
                || (!data.active_player.summoner_name.is_empty()
                    && p.summoner_name == data.active_player.summoner_name)
        })
        .or_else(|| (!data.all_players.is_empty()).then_some(0))?;

    let player = &data.all_players[local_idx];
    let local_team = player.team.clone();
    let champion_id = resolve_champion_id(&player.champion_name, catalog);
    let local_role: Option<Role> = map_position_to_role(&player.position);

    let mode = match data.game_data.game_mode.to_lowercase().as_str() {
        "aram" => GameMode::Aram,
        "cherry" | "arena" => GameMode::Arena,
        "kiwi" | "mayhem" => GameMode::AramMayhem,
        "classic" => GameMode::RankedSolo,
        _ => GameMode::Normal,
    };

    let current_items = player
        .items
        .iter()
        .filter(|i| i.item_id > 0)
        .map(|i| ItemId(i.item_id))
        .collect();

    let players: Vec<LiveGamePlayer> = data
        .all_players
        .iter()
        .enumerate()
        .map(|(idx, p)| {
            let is_local_player = idx == local_idx;
            let is_ally = if local_team.is_empty() {
                is_local_player
            } else {
                p.team.eq_ignore_ascii_case(&local_team)
            };
            LiveGamePlayer {
                champion_id: resolve_champion_id(&p.champion_name, catalog),
                champion_name: p.champion_name.clone(),
                is_ally,
                is_local_player,
                assigned_role: map_position_to_role(&p.position),
                level: if is_local_player && data.active_player.level > 0 {
                    data.active_player.level
                } else {
                    p.level
                },
                items: p
                    .items
                    .iter()
                    .filter(|i| i.item_id > 0)
                    .map(|i| ItemId(i.item_id))
                    .collect(),
                kills: p.scores.kills,
                deaths: p.scores.deaths,
                assists: p.scores.assists,
                creep_score: p.scores.creep_score,
            }
        })
        .collect();

    Some(LiveGameState {
        champion_id,
        mode,
        game_time_secs: data.game_data.game_time,
        level: data.active_player.level,
        current_items,
        local_role,
        players,
    })
}

/// Runs the resilient Live Client Data API poller with exponential backoff (2s -> 8s idle, 1.5s active).
pub async fn run_live_client_poller(core: Arc<AppCore>) {
    let http = match reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_secs(2))
        .build()
    {
        Ok(c) => c,
        Err(_) => return,
    };

    let mut was_in_game = false;
    let mut backoff_secs = 2u64;

    loop {
        if core.get_config().await.mock_mode {
            tokio::time::sleep(Duration::from_secs(3)).await;
            continue;
        }

        match http.get(LIVE_CLIENT_URL).send().await {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(data) = resp.json::<AllGameData>().await {
                    let catalog = core.get_catalog_arc().await;
                    if let Some(live) = map_live_game_data(&data, &catalog) {
                        if !was_in_game {
                            info!(
                                champion_id = live.champion_id.0,
                                mode = ?live.mode,
                                "Live Client Data API connected (match in progress)"
                            );
                            was_in_game = true;
                        }
                        backoff_secs = 2;

                        core.bus.update_state(|s| {
                            s.phase = AppPhase::InGame;
                            s.live_game = Some(live.clone());
                        });
                        core.bus.publish(AppEvent::LiveGameTick(live));
                    }
                }
                tokio::time::sleep(Duration::from_millis(1500)).await;
            }
            _ => {
                if was_in_game {
                    debug!("Live Client Data API ended (match finished)");
                    was_in_game = false;
                    core.bus.update_state(|s| {
                        s.live_game = None;
                        if s.phase == AppPhase::InGame {
                            s.phase = AppPhase::Lobby;
                        }
                    });
                    core.bus.publish(AppEvent::PhaseChanged {
                        phase: AppPhase::Lobby,
                    });
                }
                tokio::time::sleep(Duration::from_secs(backoff_secs)).await;
                backoff_secs = (backoff_secs * 2).min(8);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use diff_core::fallback_catalog;

    #[test]
    fn maps_live_client_allgamedata_payload() {
        let raw = r#"{
            "activePlayer": { "level": 11, "riotId": "Player#EUW", "summonerName": "Player" },
            "allPlayers": [
                {
                    "championName": "Jinx",
                    "riotId": "Player#EUW",
                    "summonerName": "Player",
                    "team": "ORDER",
                    "position": "BOTTOM",
                    "level": 11,
                    "scores": { "kills": 5, "deaths": 1, "assists": 7, "creepScore": 142 },
                    "items": [{ "itemID": 6672 }, { "itemID": 3006 }]
                },
                {
                    "championName": "Kai'Sa",
                    "riotId": "Enemy#EUW",
                    "summonerName": "Enemy",
                    "team": "CHAOS",
                    "position": "BOTTOM",
                    "level": 10,
                    "scores": { "kills": 2, "deaths": 3, "assists": 1, "creepScore": 120 },
                    "items": [{ "itemID": 3006 }]
                }
            ],
            "gameData": { "gameMode": "ARAM", "gameTime": 312.5 }
        }"#;

        let parsed: AllGameData = serde_json::from_str(raw).expect("parse live data");
        let catalog = fallback_catalog();
        let live = map_live_game_data(&parsed, &catalog).expect("mapped live state");

        assert_eq!(live.champion_id, ChampionId(222));
        assert_eq!(live.mode, GameMode::Aram);
        assert_eq!(live.level, 11);
        assert_eq!(live.local_role, Some(Role::Adc));
        assert_eq!(live.current_items, vec![ItemId(6672), ItemId(3006)]);
        assert_eq!(live.players.len(), 2);
        assert!(live.players[0].is_ally && live.players[0].is_local_player);
        assert_eq!(live.players[0].kills, 5);
        assert_eq!(live.players[0].creep_score, 142);
        assert!(!live.players[1].is_ally);
        assert_eq!(live.players[1].assigned_role, Some(Role::Adc));
    }
}
