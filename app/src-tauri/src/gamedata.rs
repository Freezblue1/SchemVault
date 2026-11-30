//! Minecraft's item list, read from the user's installed client jar while the app runs.
//! Nothing from the jar is shipped with the app.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, RwLock, RwLockReadGuard};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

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

#[derive(Debug, Default)]
pub struct ItemCatalog {
    pub game_version: Option<String>,
    items: Vec<ItemInfo>,
    /// Kept open so icon lookups don't re-read the jar's index each time.
    jar: Option<Mutex<zip::ZipArchive<File>>>,
    /// Icon bytes by short item id; misses are cached too.
    icon_cache: Mutex<HashMap<String, Option<Vec<u8>>>>,
}

/// Texture slots to show, best first: flat items use `layer0`; for blocks the side reads better
/// than the top (logs show bark, grass shows green instead of an untinted grey top).
const TEXTURE_KEYS: [&str; 9] = ["layer0", "all", "side", "front", "top", "end", "particle", "texture", "cross"];
const MAX_DEPTH: usize = 8;

/// `minecraft:block/stone` → `block/stone`; other namespaces aren't in the vanilla jar.
fn short_ref(r: &str) -> Option<&str> {
    let r = r.strip_prefix("minecraft:").unwrap_or(r);
    (!r.contains(':')).then_some(r)
}

fn read_entry(zip: &mut zip::ZipArchive<File>, name: &str) -> Option<Vec<u8>> {
    let mut f = zip.by_name(name).ok()?;
    let mut buf = Vec::with_capacity(f.size() as usize);
    f.read_to_end(&mut buf).ok()?;
    Some(buf)
}

fn read_json(zip: &mut zip::ZipArchive<File>, name: &str) -> Option<Value> {
    serde_json::from_slice(&read_entry(zip, name)?).ok()
}

/// The first string under a `"model"` key, depth-first. Item definitions nest plain models
/// inside `select`/`range_dispatch`/`condition` entries; any of them is a fine icon.
fn first_model(v: &Value) -> Option<&str> {
    match v {
        Value::Object(m) => {
            if let Some(Value::String(s)) = m.get("model") {
                return Some(s);
            }
            m.values().find_map(first_model)
        }
        Value::Array(a) => a.iter().find_map(first_model),
        _ => None,
    }
}

/// A model's `textures`, merged along its `parent` chain (the child's entries win).
fn merged_textures(zip: &mut zip::ZipArchive<File>, model: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut next = Some(model.to_string());
    for _ in 0..MAX_DEPTH {
        let Some(m) = next.take() else { break };
        let Some(m) = short_ref(&m) else { break };
        if m.starts_with("builtin/") {
            break;
        }
        let Some(json) = read_json(zip, &format!("assets/minecraft/models/{m}.json")) else { break };
        if let Some(Value::Object(t)) = json.get("textures") {
            for (k, v) in t {
                if let Value::String(s) = v {
                    out.entry(k.clone()).or_insert_with(|| s.clone());
                }
            }
        }
        next = json.get("parent").and_then(Value::as_str).map(String::from);
    }
    out
}

/// The first preferred slot that resolves (following `#slot` references) to a texture path.
fn pick_texture(t: &HashMap<String, String>) -> Option<String> {
    TEXTURE_KEYS.iter().find_map(|key| {
        let mut v = t.get(*key)?;
        for _ in 0..MAX_DEPTH {
            match v.strip_prefix('#') {
                Some(slot) => v = t.get(slot)?,
                None => return short_ref(v).map(String::from),
            }
        }
        None
    })
}

fn resolve_icon(zip: &mut zip::ZipArchive<File>, id: &str) -> Option<Vec<u8>> {
    let from_model = read_json(zip, &format!("assets/minecraft/items/{id}.json"))
        .and_then(|def| first_model(&def).map(String::from))
        .and_then(|model| pick_texture(&merged_textures(zip, &model)))
        .and_then(|tex| read_entry(zip, &format!("assets/minecraft/textures/{tex}.png")));
    from_model.or_else(|| {
        ["item/{}", "block/{}", "block/{}_side", "block/{}_front", "block/{}_top"]
            .iter()
            .find_map(|pat| read_entry(zip, &format!("assets/minecraft/textures/{}.png", pat.replace("{}", id))))
    })
}

/// "iron_ingot" → "Iron ingot", matching the UI's fallback labels.
pub(crate) fn label_from_id(id: &str) -> String {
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
        Ok(Self { game_version, items, jar: Some(Mutex::new(zip)), icon_cache: Mutex::default() })
    }

    /// The item's inventory icon as PNG bytes, following the game's item → model → texture chain,
    /// then common texture names. `None` when nothing fits (the UI shows a letter instead).
    pub fn icon_png(&self, item_id: &str) -> Option<Vec<u8>> {
        let id = item_id.trim();
        let id = id.strip_prefix("minecraft:").unwrap_or(id);
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
            return None;
        }
        if let Some(hit) = self.icon_cache.lock().unwrap_or_else(|e| e.into_inner()).get(id) {
            return hit.clone();
        }
        let found = self.jar.as_ref().and_then(|jar| {
            let mut zip = jar.lock().unwrap_or_else(|e| e.into_inner());
            resolve_icon(&mut zip, id)
        });
        self.icon_cache.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), found.clone());
        found
    }

    /// The English name of an item id (`minecraft:` optional).
    pub fn name_of(&self, id: &str) -> Option<&str> {
        let full = if id.contains(':') { id.to_string() } else { format!("minecraft:{id}") };
        self.items.iter().find(|i| i.id == full).map(|i| i.name.as_str())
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

/// The catalog as the app holds it: empty until the background load finishes, which icon
/// requests can wait for so icons shown right at startup don't miss.
#[derive(Debug, Default)]
pub struct SharedCatalog {
    catalog: RwLock<ItemCatalog>,
    ready: Mutex<bool>,
    loaded: Condvar,
}

impl SharedCatalog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn read(&self) -> RwLockReadGuard<'_, ItemCatalog> {
        self.catalog.read().unwrap_or_else(|e| e.into_inner())
    }

    /// Ends loading, with the loaded catalog or `None` when no game jar was found.
    pub fn finish(&self, catalog: Option<ItemCatalog>) {
        if let Some(c) = catalog {
            *self.catalog.write().unwrap_or_else(|e| e.into_inner()) = c;
        }
        *self.ready.lock().unwrap_or_else(|e| e.into_inner()) = true;
        self.loaded.notify_all();
    }

    /// Waits up to `timeout` for loading to finish; true when it has.
    pub fn wait_ready(&self, timeout: Duration) -> bool {
        let ready = self.ready.lock().unwrap_or_else(|e| e.into_inner());
        let (ready, _) = self
            .loaded
            .wait_timeout_while(ready, timeout, |r| !*r)
            .unwrap_or_else(|e| e.into_inner());
        *ready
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
