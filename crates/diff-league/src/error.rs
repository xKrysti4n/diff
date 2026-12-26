use thiserror::Error;

#[derive(Debug, Error)]
pub enum LeagueError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("invalid lockfile format: {0}")]
    InvalidLockfile(String),
    #[error("League Client is not running (lockfile not found)")]
    ClientNotRunning,
    #[error("LCU API error ({status}): {body}")]
    Api { status: u16, body: String },
    #[error("WebSocket error: {0}")]
    WebSocket(String),
    #[error("fixture not found: {0}")]
    FixtureNotFound(String),
}
