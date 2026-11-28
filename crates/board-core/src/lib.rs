//! Platform-independent core of Agent Board: event model, adapters, state engine.

pub mod adapters;
pub mod engine;
pub mod eventlog;
pub mod hookfile;
pub mod model;

use std::path::PathBuf;

/// `~/.agent-board`, or `$AGENT_BOARD_HOME` (same rule as the hook binary).
pub fn board_home() -> PathBuf {
    match std::env::var_os("AGENT_BOARD_HOME") {
        Some(p) => PathBuf::from(p),
        None => dirs::home_dir().unwrap_or_default().join(".agent-board"),
    }
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests;
