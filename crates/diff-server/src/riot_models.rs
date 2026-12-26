use diff_types::{GameMode, Role};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct LeagueListDto {
    #[serde(default)]
    pub entries: Vec<LeagueEntryDto>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LeagueEntryDto {
    #[serde(default)]
    pub puuid: String,
    #[serde(rename = "leaguePoints", default)]
    pub league_points: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchDto {
    pub metadata: MatchMetadata,
    pub info: MatchInfo,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchMetadata {
    pub match_id: String,
    #[serde(default)]
    pub participants: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchInfo {
    #[serde(default)]
    pub game_duration: u64,
    #[serde(default)]
    pub game_version: String,
    #[serde(default)]
    pub queue_id: u32,
    #[serde(default)]
    pub participants: Vec<ParticipantDto>,
    #[serde(default)]
    pub teams: Vec<TeamDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParticipantDto {
    #[serde(default)]
    pub participant_id: u32,
    pub champion_id: u32,
    pub team_id: u32,
    #[serde(default)]
    pub team_position: String,
    pub win: bool,
    #[serde(default)]
    pub summoner1_id: u32,
    #[serde(default)]
    pub summoner2_id: u32,
    #[serde(default)]
    pub item0: u32,
    #[serde(default)]
    pub item1: u32,
    #[serde(default)]
    pub item2: u32,
    #[serde(default)]
    pub item3: u32,
    #[serde(default)]
    pub item4: u32,
    #[serde(default)]
    pub item5: u32,
    #[serde(default)]
    pub player_augment1: u32,
    #[serde(default)]
    pub player_augment2: u32,
    #[serde(default)]
    pub player_augment3: u32,
    #[serde(default)]
    pub player_augment4: u32,
    #[serde(default)]
    pub player_augment5: u32,
    #[serde(default)]
    pub player_augment6: u32,
    #[serde(default)]
    pub perks: Option<PerksDto>,
}

impl ParticipantDto {
    pub fn items(&self) -> [u32; 6] {
        [
            self.item0, self.item1, self.item2, self.item3, self.item4, self.item5,
        ]
    }

    pub fn augments(&self) -> [u32; 6] {
        [
            self.player_augment1,
            self.player_augment2,
            self.player_augment3,
            self.player_augment4,
            self.player_augment5,
            self.player_augment6,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerksDto {
    pub stat_perks: PerkStatsDto,
    #[serde(default)]
    pub styles: Vec<PerkStyleDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerkStatsDto {
    pub defense: u32,
    pub flex: u32,
    pub offense: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerkStyleDto {
    pub style: u32,
    #[serde(default)]
    pub selections: Vec<PerkSelectionDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerkSelectionDto {
    pub perk: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamDto {
    pub team_id: u32,
    #[serde(default)]
    pub bans: Vec<BanDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BanDto {
    pub champion_id: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchTimelineDto {
    #[serde(default)]
    pub metadata: MatchMetadata,
    pub info: TimelineInfoDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineInfoDto {
    #[serde(default)]
    pub frames: Vec<TimelineFrameDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineFrameDto {
    #[serde(default)]
    pub events: Vec<TimelineEventDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEventDto {
    #[serde(rename = "type", default)]
    pub event_type: String,
    #[serde(default)]
    pub timestamp: u64,
    #[serde(default)]
    pub participant_id: u32,
    #[serde(default)]
    pub item_id: u32,
    #[serde(default)]
    pub before_id: u32,
    #[serde(default)]
    pub after_id: u32,
}

pub fn platform_to_regional(platform: &str) -> &'static str {
    match platform.to_uppercase().as_str() {
        "EUW1" | "EUN1" | "TR1" | "RU" | "ME1" => "europe",
        "NA1" | "BR1" | "LA1" | "LA2" => "americas",
        "KR" | "JP1" => "asia",
        "OC1" | "PH2" | "SG2" | "TH2" | "TW2" | "VN2" => "sea",
        _ => "europe",
    }
}

pub fn map_queue_id(queue_id: u32) -> GameMode {
    match queue_id {
        420 | 440 => GameMode::RankedSolo,
        450 => GameMode::Aram,
        2400..=2450 | 3240 | 3270 | 3280 => GameMode::AramMayhem,
        1700..=1750 => GameMode::Arena,
        _ => GameMode::Normal,
    }
}

pub fn map_team_position(pos: &str) -> Option<Role> {
    match pos {
        "TOP" => Some(Role::Top),
        "JUNGLE" => Some(Role::Jungle),
        "MIDDLE" => Some(Role::Mid),
        "BOTTOM" => Some(Role::Adc),
        "UTILITY" => Some(Role::Support),
        _ => None,
    }
}

pub fn short_patch(game_version: &str) -> String {
    let parts: Vec<&str> = game_version.split('.').collect();
    if parts.len() >= 2 {
        format!("{}.{}.1", parts[0], parts[1])
    } else if !game_version.is_empty() {
        game_version.to_string()
    } else {
        "15.24.1".into()
    }
}
