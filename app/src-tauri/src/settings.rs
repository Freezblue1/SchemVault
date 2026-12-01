//! App settings for this computer, kept in `settings.json` in the app config folder.

use std::io::{self, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};

pub const SETTINGS_FILE: &str = "settings.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Where CurseForge keeps instances; `None` means the default folder.
    pub curseforge_instances_dir: Option<String>,
    /// Whether the local API for the companion mod runs.
    pub api_enabled: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { curseforge_instances_dir: None, api_enabled: true }
    }
}

/// The saved settings; the defaults when there's no file or it can't be read.
pub fn load(dir: &Path) -> Settings {
    std::fs::read(dir.join(SETTINGS_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Saves the settings (through a temporary file, so a crash never leaves half a file).
pub fn save(dir: &Path, settings: &Settings) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(&serde_json::to_vec_pretty(settings).expect("settings serialize"))?;
    tmp.as_file().sync_all()?;
    tmp.persist(dir.join(SETTINGS_FILE)).map_err(|e| e.error)?;
    Ok(())
}
