//! Live Client Data API poller (`https://127.0.0.1:2999/liveclientdata/allgamedata`).
//! Uses safe loopback polling with exponential backoff when no match is active.

use std::sync::Arc;
use std::time::Duration;

use diff_core::AppCore;
use diff_types::{AppEvent, AppPhase, ChampionId, GameMode, ItemId, LiveGameState, StaticCatalog};
use serde::Deserialize;
use tracing::{debug, info};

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

pub fn map_live_game_data(data: &AllGameData, catalog: &StaticCatalog) -> Option<LiveGameState> {
    let player = data
        .all_players
        .iter()
        .find(|p| {
            (!data.active_player.riot_id.is_empty() && p.riot_id == data.active_player.riot_id)
                || (!data.active_player.summoner_name.is_empty()
                    && p.summoner_name == data.active_player.summoner_name)
        })
        .or_else(|| data.all_players.first())?;

    let champ_name_lower = player.champion_name.to_lowercase();
    let champion_id = catalog
        .champions
        .iter()
        .find(|c| {
            c.name.to_lowercase() == champ_name_lower || c.key.to_lowercase() == champ_name_lower
        })
        .map(|c| c.id)
        .unwrap_or(ChampionId(0));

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

    Some(LiveGameState {
        champion_id,
        mode,
        game_time_secs: data.game_data.game_time,
        level: data.active_player.level,
        current_items,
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
                    "items": [{ "itemID": 6672 }, { "itemID": 3006 }]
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
        assert_eq!(live.current_items, vec![ItemId(6672), ItemId(3006)]);
    }
}
