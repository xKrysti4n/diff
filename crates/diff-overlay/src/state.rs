use diff_types::{AppPhase, OverlayCommand, OverlayPayload, StateSnapshot};

#[derive(Debug, Clone)]
pub enum OverlayEvent {
    Command(OverlayCommand),
    TabHeld(bool),
    HotkeyTogglePin,
    HotkeyToggleClickThrough,
    HotkeyFocusAugments,
    IpcConnectionChanged(bool),
}

pub struct OverlayState {
    pub ipc_connected: bool,
    pub tab_held: bool,
    pub pinned: bool,
    pub click_through: bool,
    pub focus_augment_search: bool,
    pub augment_query: String,
    pub payload: OverlayPayload,
}

impl OverlayState {
    pub fn is_visible(&self) -> bool {
        self.tab_held || self.pinned
    }
}

impl Default for OverlayState {
    fn default() -> Self {
        Self {
            ipc_connected: false,
            tab_held: false,
            pinned: false,
            click_through: true,
            focus_augment_search: false,
            augment_query: String::new(),
            payload: OverlayPayload {
                snapshot: StateSnapshot {
                    patch: "—".into(),
                    phase: AppPhase::Disconnected,
                    mock_mode: true,
                    draft: None,
                    live_game: None,
                },
                champion_name: None,
                champion_win_rate: None,
                skill_order: Vec::new(),
                next_items: Vec::new(),
                augments: Vec::new(),
                champ_select_allies: Vec::new(),
                champ_select_bench: Vec::new(),
            },
        }
    }
}
