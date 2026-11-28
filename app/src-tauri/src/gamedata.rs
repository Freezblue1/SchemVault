//! Minecraft's item list, read from the user's installed client jar while the app runs.
//! Nothing from the jar is shipped with the app.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum GameDataError {
    #[error("could not open the game jar: {0}")]
    Io(#[from] std::io::Error),
    #[error("the game jar is not a valid zip: {0}")]
    Zip(#[from] zip::result::ZipError),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemInfo {
    /// e.g. `minecraft:iron_ingot`
    pub id: String,
    /// English name, e.g. `Iron Ingot`
    pub name: String,
}

#[derive(Debug, Clone, Default)]
pub struct ItemCatalog {
    pub game_version: Option<String>,
    items: Vec<ItemInfo>,
}

/// "iron_ingot" → "Iron ingot", matching the UI's fallback labels.
fn label_from_id(id: &str) -> String {
    let words = id.replace('_', " ");
    let mut chars = words.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

impl ItemCatalog {
    pub fn empty() -> Self {
        Self::default()
    }

    /// Items are the file stems of `assets/minecraft/items/*.json`; names come from `en_us.json`.
    pub fn from_jar(path: &Path) -> Result<Self, GameDataError> {
        let mut zip = zip::ZipArchive::new(File::open(path)?)?;
        let mut ids: Vec<String> = zip
            .file_names()
            .filter_map(|n| n.strip_prefix("assets/minecraft/items/"))
            .filter_map(|n| n.strip_suffix(".json"))
            .filter(|n| !n.contains('/'))
            .map(String::from)
            .collect();
        ids.sort();
        let lang: HashMap<String, String> = match zip.by_name("assets/minecraft/lang/en_us.json") {
            Ok(mut f) => {
                let mut s = String::new();
                f.read_to_string(&mut s)?;
                serde_json::from_str(&s).unwrap_or_default()
            }
            Err(_) => HashMap::new(),
        };
        let items = ids
            .into_iter()
            .map(|id| {
                let name = lang
                    .get(&format!("item.minecraft.{id}"))
                    .or_else(|| lang.get(&format!("block.minecraft.{id}")))
                    .cloned()
                    .unwrap_or_else(|| label_from_id(&id));
                ItemInfo { id: format!("minecraft:{id}"), name }
            })
            .collect();
        let game_version = path.file_stem().map(|s| s.to_string_lossy().into_owned());
        Ok(Self { game_version, items })
    }

    /// Case-insensitive substring search over id and name. Exact id or name matches come first,
    /// then names starting with the query, then the rest, each alphabetically by name.
    pub fn search(&self, query: &str, limit: usize) -> Vec<ItemInfo> {
        let q = query.trim().to_lowercase();
        let mut hits: Vec<(u8, &ItemInfo)> = self
            .items
            .iter()
            .filter_map(|it| {
                let id = it.id.to_lowercase();
                let short = id.trim_start_matches("minecraft:");
                let name = it.name.to_lowercase();
                let rank = if q.is_empty() {
                    2
                } else if short == q || id == q || name == q || short.replace('_', " ") == q {
                    0
                } else if name.starts_with(&q) || short.starts_with(&q) {
                    1
                } else if name.contains(&q) || id.contains(&q) || short.replace('_', " ").contains(&q) {
                    2
                } else {
                    return None;
                };
                Some((rank, it))
            })
            .collect();
        hits.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
        hits.into_iter().take(limit).map(|(_, it)| it.clone()).collect()
    }
}

/// Numeric parts of a release folder name ("1.21.4" → [1, 21, 4]); `None` for snapshots,
/// modloader profiles and anything else with letters.
fn release_parts(name: &str) -> Option<Vec<u32>> {
    name.split('.').map(|p| p.parse::<u32>().ok()).collect()
}

/// The newest release jar under any of `roots`, each laid out as `<version>/<version>.jar`.
pub fn find_client_jar(roots: &[PathBuf]) -> Option<PathBuf> {
    let mut best: Option<(Vec<u32>, PathBuf)> = None;
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(parts) = release_parts(&name) else { continue };
            let jar = entry.path().join(format!("{name}.jar"));
            if !jar.is_file() {
                continue;
            }
            if best.as_ref().map(|(b, _)| parts > *b).unwrap_or(true) {
                best = Some((parts, jar));
            }
        }
    }
    best.map(|(_, p)| p)
}

/// CurseForge's and the official launcher's version folders on Windows.
pub fn default_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE") {
        roots.push(PathBuf::from(home).join("curseforge").join("minecraft").join("Install").join("versions"));
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        roots.push(PathBuf::from(appdata).join(".minecraft").join("versions"));
    }
    roots
}
