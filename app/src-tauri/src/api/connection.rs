//! `connection.json`: how the mod finds the running app.

use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

pub const CONNECTION_FILE: &str = "connection.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInfo {
    pub api_version: u32,
    /// e.g. `http://127.0.0.1:51234/api/v1`
    pub base_url: String,
    pub port: u16,
    pub token: String,
    pub app_version: String,
    /// The app's process id, so a reader can tell a stale file from a running app.
    pub pid: u32,
    pub started_at: String,
}

/// Writes the file atomically (temp file, then rename) and returns its path.
pub fn write(dir: &Path, info: &ConnectionInfo) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(CONNECTION_FILE);
    let tmp = dir.join(format!(".{CONNECTION_FILE}.tmp"));
    let json = serde_json::to_vec_pretty(info).map_err(io::Error::other)?;
    std::fs::write(&tmp, json)?;
    if let Err(e) = std::fs::rename(&tmp, &path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(path)
}

/// Removes the file; a missing file is fine.
pub fn remove(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(CONNECTION_FILE));
}
