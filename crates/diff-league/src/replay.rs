use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use diff_core::{app_data_dir, EventBus};
use diff_types::{AppEvent, AppPhase, FixtureSummary, GameMode, StateSnapshot};
use serde::{Deserialize, Serialize};
use tracing::info;

use crate::lcu::{
    map_champ_select_to_draft, map_gameflow_phase, map_queue_to_game_mode, LcuChampSelectSession,
    LcuClient,
};
use crate::LeagueError;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordedLcuFixture {
    pub id: String,
    pub name: String,
    pub recorded_at_unix: u64,
    pub mode: GameMode,
    pub phase: AppPhase,
    pub champ_select: Option<LcuChampSelectSession>,
}

#[derive(Debug, Clone)]
pub struct FixtureStore {
    dir: PathBuf,
}

impl FixtureStore {
    pub fn new() -> Self {
        Self {
            dir: app_data_dir().join("fixtures"),
        }
    }

    pub fn list(&self) -> Vec<FixtureSummary> {
        let mut items: Vec<FixtureSummary> = builtin_fixtures()
            .into_iter()
            .map(|f| FixtureSummary {
                id: f.id,
                name: f.name,
                mode: f.mode,
                phase: f.phase,
                builtin: true,
            })
            .collect();

        if let Ok(entries) = std::fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                if let Ok(raw) = std::fs::read_to_string(&path) {
                    if let Ok(f) = serde_json::from_str::<RecordedLcuFixture>(&raw) {
                        items.push(FixtureSummary {
                            id: f.id,
                            name: f.name,
                            mode: f.mode,
                            phase: f.phase,
                            builtin: false,
                        });
                    }
                }
            }
        }

        items
    }

    pub fn load(&self, id: &str) -> Result<RecordedLcuFixture, LeagueError> {
        if let Some(f) = builtin_fixtures().into_iter().find(|f| f.id == id) {
            return Ok(f);
        }

        let path = self.dir.join(format!("{id}.json"));
        if !path.is_file() {
            return Err(LeagueError::FixtureNotFound(id.to_string()));
        }
        let raw = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn save(&self, fixture: &RecordedLcuFixture) -> Result<PathBuf, LeagueError> {
        std::fs::create_dir_all(&self.dir)?;
        let path = self.dir.join(format!("{}.json", fixture.id));
        let json = serde_json::to_string_pretty(fixture)?;
        std::fs::write(&path, json)?;
        info!(path = %path.display(), id = %fixture.id, "Saved LCU fixture");
        Ok(path)
    }

    pub async fn record_from_lcu(
        &self,
        lcu: &LcuClient,
        name: Option<&str>,
    ) -> Result<FixtureSummary, LeagueError> {
        let gameflow = lcu.get_gameflow_session().await?;
        let phase = map_gameflow_phase(&gameflow.phase);
        let mode = map_queue_to_game_mode(
            gameflow.game_data.queue.id,
            &gameflow.game_data.queue.game_mode,
            &gameflow.game_data.queue.name,
        );

        let champ_select = if phase == AppPhase::ChampSelect {
            lcu.get_champ_select_session().await.ok()
        } else {
            None
        };

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let id = format!("lcu_{now}");
        let label = name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Recorded {:?} ({now})", mode));

        let fixture = RecordedLcuFixture {
            id: id.clone(),
            name: label.clone(),
            recorded_at_unix: now,
            mode,
            phase,
            champ_select,
        };
        self.save(&fixture)?;

        Ok(FixtureSummary {
            id,
            name: label,
            mode,
            phase,
            builtin: false,
        })
    }

    pub fn replay(&self, id: &str, bus: &EventBus) -> Result<StateSnapshot, LeagueError> {
        let fixture = self.load(id)?;
        Ok(apply_fixture(&fixture, bus))
    }
}

impl Default for FixtureStore {
    fn default() -> Self {
        Self::new()
    }
}

pub fn apply_fixture(fixture: &RecordedLcuFixture, bus: &EventBus) -> StateSnapshot {
    let draft = fixture
        .champ_select
        .as_ref()
        .map(|s| map_champ_select_to_draft(s, fixture.mode));

    let snap = bus.update_state(|s| {
        s.phase = fixture.phase;
        s.draft = draft.clone();
        s.live_game = None;
    });

    bus.publish(AppEvent::ClientConnectionChanged { connected: true });
    bus.publish(AppEvent::PhaseChanged {
        phase: fixture.phase,
    });
    if let Some(d) = draft {
        bus.publish(AppEvent::DraftUpdated(d));
    }

    snap
}

fn builtin_fixtures() -> Vec<RecordedLcuFixture> {
    let ranked_json = r#"{
        "localPlayerCellId": 2,
        "myTeam": [
            { "cellId": 0, "championId": 266, "championPickIntent": 0, "assignedPosition": "top" },
            { "cellId": 1, "championId": 234, "championPickIntent": 0, "assignedPosition": "jungle" },
            { "cellId": 2, "championId": 103, "championPickIntent": 0, "assignedPosition": "middle" },
            { "cellId": 3, "championId": 222, "championPickIntent": 0, "assignedPosition": "bottom" },
            { "cellId": 4, "championId": 412, "championPickIntent": 0, "assignedPosition": "utility" }
        ],
        "theirTeam": [
            { "cellId": 5, "championId": 122, "championPickIntent": 0, "assignedPosition": "top" },
            { "cellId": 6, "championId": 64, "championPickIntent": 0, "assignedPosition": "jungle" },
            { "cellId": 7, "championId": 517, "championPickIntent": 0, "assignedPosition": "middle" },
            { "cellId": 8, "championId": 145, "championPickIntent": 0, "assignedPosition": "bottom" },
            { "cellId": 9, "championId": 111, "championPickIntent": 0, "assignedPosition": "utility" }
        ],
        "bans": { "myTeamBans": [238, 51], "theirTeamBans": [157, 61] },
        "actions": [[
            { "actorCellId": 2, "championId": 103, "completed": true, "type": "pick" }
        ]]
    }"#;

    let mayhem_json = r#"{
        "localPlayerCellId": 0,
        "myTeam": [
            { "cellId": 0, "championId": 222, "championPickIntent": 0, "assignedPosition": "" },
            { "cellId": 1, "championId": 103, "championPickIntent": 0, "assignedPosition": "" },
            { "cellId": 2, "championId": 266, "championPickIntent": 0, "assignedPosition": "" },
            { "cellId": 3, "championId": 111, "championPickIntent": 0, "assignedPosition": "" },
            { "cellId": 4, "championId": 99, "championPickIntent": 0, "assignedPosition": "" }
        ],
        "theirTeam": [],
        "bans": { "myTeamBans": [], "theirTeamBans": [] },
        "actions": []
    }"#;

    vec![
        RecordedLcuFixture {
            id: "builtin_ranked_ahri_mid".into(),
            name: "LCU Fixture: Ranked Solo — Ahri Mid vs Sylas".into(),
            recorded_at_unix: 0,
            mode: GameMode::RankedSolo,
            phase: AppPhase::ChampSelect,
            champ_select: serde_json::from_str(ranked_json).ok(),
        },
        RecordedLcuFixture {
            id: "builtin_aram_mayhem_jinx".into(),
            name: "LCU Fixture: ARAM Mayhem — Jinx Roll".into(),
            recorded_at_unix: 0,
            mode: GameMode::AramMayhem,
            phase: AppPhase::ChampSelect,
            champ_select: serde_json::from_str(mayhem_json).ok(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use diff_types::ChampionId;

    #[test]
    fn replays_builtin_lcu_fixture_onto_event_bus() {
        let store = FixtureStore::new();
        let bus = EventBus::new("15.24.1".into(), true);
        let snap = store
            .replay("builtin_ranked_ahri_mid", &bus)
            .expect("replay builtin fixture");

        assert_eq!(snap.phase, AppPhase::ChampSelect);
        let draft = snap.draft.expect("draft state");
        assert_eq!(draft.local_champion, Some(ChampionId(103)));
        assert_eq!(draft.allies.len(), 5);
        assert_eq!(draft.enemies.len(), 5);
    }
}
