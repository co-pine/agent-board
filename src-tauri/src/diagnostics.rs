use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::sync::Once;

const MAX_FILE_BYTES: u64 = 1024 * 1024;

#[derive(Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    AppStarted {
        app_version: &'static str,
        elapsed_ms: u64,
        connected_tools: usize,
        shortcut: &'static str,
    },
    PanelOpen {
        source: &'static str,
        outcome: &'static str,
        used_fallback_position: bool,
        elapsed_ms: u64,
    },
    NotificationDecision {
        kind: &'static str,
        tool: Option<&'static str>,
        guessed: bool,
        outcome: &'static str,
    },
    ToolConnection {
        operation: &'static str,
        tool: Option<&'static str>,
        outcome: &'static str,
        elapsed_ms: u64,
    },
    CursorWaitInferred {
        quiet_ms: u64,
    },
    CursorWaitResolved {
        outcome: &'static str,
        waited_ms: u64,
    },
    SessionJump {
        source: &'static str,
        tool: Option<&'static str>,
        target: Option<&'static str>,
        outcome: &'static str,
        elapsed_ms: u64,
    },
    SnapshotRead {
        lock_wait_ms: u64,
        tool_refresh_ms: u64,
        snapshot_ms: u64,
        sessions: usize,
    },
}

#[derive(Serialize)]
struct Record {
    ts: u64,
    version: u8,
    #[serde(flatten)]
    event: Event,
}

pub struct Diagnostics {
    sender: SyncSender<Record>,
    queue_warning: Once,
}

impl Diagnostics {
    pub fn new(home: &Path) -> Self {
        let (sender, receiver) = mpsc::sync_channel::<Record>(256);
        let path = home.join("diagnostics.jsonl");
        let previous = home.join("diagnostics.previous.jsonl");
        let spawn = std::thread::Builder::new().name("board-diagnostics".into()).spawn(move || {
            let mut reported_error = false;
            for record in receiver {
                match append(&path, &previous, &record, MAX_FILE_BYTES) {
                    Ok(()) => reported_error = false,
                    Err(err) if !reported_error => {
                        eprintln!("[agent-board] diagnostics write failed: {}", err.kind());
                        reported_error = true;
                    }
                    Err(_) => {}
                }
            }
        });
        if let Err(err) = spawn {
            eprintln!("[agent-board] diagnostics writer failed to start: {}", err.kind());
        }
        Self { sender, queue_warning: Once::new() }
    }

    pub fn record(&self, event: Event) {
        let record = Record { ts: board_core::now_ms(), version: 1, event };
        if let Err(TrySendError::Full(_)) = self.sender.try_send(record) {
            self.queue_warning.call_once(|| eprintln!("[agent-board] diagnostics queue full; some events were dropped"));
        }
    }
}

fn append(path: &Path, previous: &Path, record: &Record, max_bytes: u64) -> io::Result<()> {
    let mut line = serde_json::to_vec(record)?;
    line.push(b'\n');
    let bytes = match fs::metadata(path) {
        Ok(metadata) => metadata.len(),
        Err(err) if err.kind() == io::ErrorKind::NotFound => 0,
        Err(err) => return Err(err),
    };
    if bytes > 0 && bytes.saturating_add(line.len() as u64) > max_bytes {
        fs::rename(path, previous)?;
    }
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)?.write_all(&line)
}
