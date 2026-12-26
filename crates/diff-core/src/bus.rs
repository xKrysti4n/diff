use diff_types::{AppEvent, AppPhase, StateSnapshot};
use tokio::sync::{broadcast, watch};

#[derive(Debug, Clone)]
pub struct EventBus {
    event_tx: broadcast::Sender<AppEvent>,
    state_tx: watch::Sender<StateSnapshot>,
}

impl EventBus {
    pub fn new(initial_patch: String, mock_mode: bool) -> Self {
        let (event_tx, _) = broadcast::channel(256);
        let initial = StateSnapshot {
            patch: initial_patch,
            phase: AppPhase::Disconnected,
            mock_mode,
            draft: None,
            live_game: None,
        };
        let (state_tx, _) = watch::channel(initial);
        Self { event_tx, state_tx }
    }

    pub fn publish(&self, event: AppEvent) {
        let _ = self.event_tx.send(event);
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<AppEvent> {
        self.event_tx.subscribe()
    }

    pub fn snapshot(&self) -> StateSnapshot {
        self.state_tx.borrow().clone()
    }

    pub fn subscribe_state(&self) -> watch::Receiver<StateSnapshot> {
        self.state_tx.subscribe()
    }

    pub fn update_state<F>(&self, mutate: F) -> StateSnapshot
    where
        F: FnOnce(&mut StateSnapshot),
    {
        self.state_tx.send_modify(mutate);
        self.snapshot()
    }
}
