//! Append-only record of everything the agent was asked to do.

use std::{
    fs::{File, OpenOptions},
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

pub struct Audit(Mutex<File>);

impl Audit {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(path)?;
        Ok(Self(Mutex::new(file)))
    }

    /// Writes one JSON line and waits until it reaches the disk.
    pub fn record(&self, uid: u32, id: u64, command: &str, outcome: &str) -> io::Result<()> {
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let mut line = serde_json::to_vec(&serde_json::json!({
            "time": time, "uid": uid, "id": id, "command": command, "outcome": outcome,
        }))?;
        line.push(b'\n');
        let mut file = self
            .0
            .lock()
            .map_err(|_| io::Error::other("audit lock poisoned"))?;
        file.write_all(&line)?;
        file.sync_data()
    }
}
