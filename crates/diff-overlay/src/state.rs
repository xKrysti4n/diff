use diff_types::{
    AppPhase, AugmentId, OverlayCommand, OverlayPayload, OverlaySelectedAugment, StateSnapshot,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AugmentBannerPlacement {
    /// Compact ARAMHex-style banner nestled inside the empty lower frame of each card.
    OnCard,
    /// Clean banner positioned right above each augment card.
    AboveCard,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowBounds {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub foreground: bool,
}

#[derive(Debug, Clone)]
pub enum OverlayEvent {
    Command(OverlayCommand),
    TabHeld(bool),
    HotkeyTogglePin,
    HotkeyToggleClickThrough,
    HotkeyFocusAugments,
    HotkeyTogglePlacement,
    IpcConnectionChanged(bool),
    ClientWindowUpdated {
        league_client: Option<WindowBounds>,
        league_game: Option<WindowBounds>,
    },
    LiveAugmentsDetected {
        /// Slot-ordered detected augment IDs (3 or 4 cards; `None` if a slot couldn't be read).
        slots: Vec<Option<AugmentId>>,
    },
    LiveAugmentsCleared {
        /// Which card slot (0..count) the cursor was over when cards vanished, if any.
        picked_slot: Option<usize>,
    },
}

pub struct OverlayState {
    pub ipc_connected: bool,
    pub tab_held: bool,
    pub pinned: bool,
    pub click_through: bool,
    pub focus_augment_search: bool,
    pub augment_query: String,
    pub banner_placement: AugmentBannerPlacement,
    pub selected_bench_idx: Option<usize>,
    pub league_client_bounds: Option<WindowBounds>,
    pub league_game_bounds: Option<WindowBounds>,
    pub live_detected_slots: Vec<Option<AugmentId>>,
    pub picked_augments: Vec<OverlaySelectedAugment>,
    pub payload: OverlayPayload,
}

impl OverlayState {
    pub fn has_live_detected_augments(&self) -> bool {
        self.live_detected_slots.iter().any(|s| s.is_some())
    }

    pub fn has_payload_detected_augments(&self) -> bool {
        self.payload.augments.iter().any(|a| a.detected_now)
    }

    /// True when the overlay should render its full HUD (TAB held or pinned).
    pub fn show_full_hud(&self) -> bool {
        self.tab_held || self.pinned
    }

    /// True when Champ Select auto-overlay should show over the League Client window.
    pub fn show_champ_select_auto(&self) -> bool {
        if self.payload.snapshot.phase != AppPhase::ChampSelect
            || self.payload.champ_select_allies.is_empty()
        {
            return false;
        }
        // In mock mode show when pinned/TAB; in live mode auto-show whenever League Client is foreground
        if self.payload.snapshot.mock_mode {
            return self.show_full_hud();
        }
        self.league_client_bounds
            .map(|b| b.foreground)
            .unwrap_or(false)
            || self.show_full_hud()
    }

    /// True when the 3-card augment overlay should auto-show (even without holding TAB).
    pub fn show_augment_cards(&self) -> bool {
        if self.has_live_detected_augments() {
            return true;
        }
        self.has_payload_detected_augments() && self.show_full_hud()
    }

    pub fn is_visible(&self) -> bool {
        self.show_full_hud() || self.show_champ_select_auto() || self.show_augment_cards()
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
            banner_placement: AugmentBannerPlacement::OnCard,
            selected_bench_idx: None,
            league_client_bounds: None,
            league_game_bounds: None,
            live_detected_slots: Vec::new(),
            picked_augments: Vec::new(),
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
                team_damage_profile: None,
                comp_warnings: Vec::new(),
                selected_augments: Vec::new(),
                adaptive_build_augment: None,
            },
        }
    }
}
