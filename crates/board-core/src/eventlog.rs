//! Incremental reader for `events.jsonl` (append-only, written by the hook).

use crate::model::RawEvent;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub struct EventLog {
    path: PathBuf,
    offset: u64,
}

impl EventLog {
    pub fn new(path: PathBuf) -> Self {
        Self { path, offset: 0 }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Events appended since the last call. Partial trailing lines wait for the next call.
    pub fn read_new(&mut self) -> Vec<RawEvent> {
        let Ok(mut f) = std::fs::File::open(&self.path) else { return vec![] };
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        if len < self.offset {
            self.offset = 0; // truncated or replaced
        }
        if len == self.offset || f.seek(SeekFrom::Start(self.offset)).is_err() {
            return vec![];
        }
        let mut buf = Vec::new();
        if f.read_to_end(&mut buf).is_err() {
            return vec![];
        }
        let Some(last_nl) = buf.iter().rposition(|&b| b == b'\n') else { return vec![] };
        self.offset += last_nl as u64 + 1;
        buf[..=last_nl]
            .split(|&b| b == b'\n')
            .filter(|l| !l.is_empty())
            .filter_map(|l| serde_json::from_slice::<RawEvent>(l).ok())
            .collect()
    }

    /// Drop events older than `keep_since` when the file grows past `max_bytes`.
    /// Call before the first `read_new`.
    pub fn compact(&mut self, keep_since: u64, max_bytes: u64) -> std::io::Result<()> {
        let len = std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        if len <= max_bytes {
            return Ok(());
        }
        let text = std::fs::read_to_string(&self.path)?;
        let kept: String = text
            .lines()
            .filter(|l| serde_json::from_str::<RawEvent>(l).is_ok_and(|e| e.ts >= keep_since))
            .map(|l| format!("{l}\n"))
            .collect();
        let tmp = self.path.with_extension("jsonl.tmp");
        std::fs::write(&tmp, kept)?;
        std::fs::rename(tmp, &self.path)?;
        self.offset = 0;
        Ok(())
    }
}
