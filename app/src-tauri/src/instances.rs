//! CurseForge instances: finding them, reading which mods they have, and installing the companion mod.
//!
//! An instance is a folder with a `minecraftinstance.json` (written by the CurseForge app). Mods are found
//! by opening each jar in its `mods` folder and reading the mod id from `fabric.mod.json` (or
//! `quilt.mod.json`), so renamed files are still recognised. Installing only ever adds the companion jar
//! and removes older companion jars; nothing else in the folder is touched.

use std::cmp::Ordering;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

/// The companion mod's id in `fabric.mod.json`.
pub const COMPANION_ID: &str = "schematicvault";

/// What a mod jar says about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModJar {
    pub path: PathBuf,
    pub id: String,
    pub version: String,
    /// The `depends.minecraft` range; several alternatives are joined with `||`.
    pub minecraft: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Loader {
    Fabric,
    Quilt,
    Forge,
    NeoForge,
    Vanilla,
    /// A loader name this app doesn't know.
    Other,
}

impl Loader {
    fn from_name(name: Option<&str>) -> Loader {
        let Some(name) = name else { return Loader::Vanilla };
        let lower = name.to_ascii_lowercase();
        let prefix = lower.split('-').next().unwrap_or("");
        match prefix {
            "fabric" => Loader::Fabric,
            "quilt" => Loader::Quilt,
            "forge" => Loader::Forge,
            "neoforge" => Loader::NeoForge,
            "" => Loader::Vanilla,
            _ => Loader::Other,
        }
    }

    /// Fabric mods run here (Quilt loads Fabric mods).
    pub fn runs_fabric_mods(self) -> bool {
        matches!(self, Loader::Fabric | Loader::Quilt)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instance {
    pub name: String,
    pub path: PathBuf,
    pub game_version: String,
    pub loader: Loader,
    pub litematica: Option<String>,
    pub malilib: Option<String>,
    /// The newest installed companion version.
    pub companion: Option<String>,
    /// How many companion jars are in `mods` (more than one is a problem the next install fixes).
    pub companion_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InstanceStatus {
    NotFabric,
    NoBuild,
    UpToDate,
    UpdateAvailable,
    /// A newer companion than the bundled one is installed; the app won't replace it with an older one.
    NewerInstalled,
    NotInstalled,
}

/// `%USERPROFILE%\curseforge\minecraft\Instances`, where the CurseForge app keeps instances by default.
pub fn default_instances_dir() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    Some(PathBuf::from(home).join("curseforge").join("minecraft").join("Instances"))
}

fn parse_json(bytes: &[u8]) -> Option<Value> {
    let bytes = bytes.strip_prefix("\u{feff}".as_bytes()).unwrap_or(bytes);
    serde_json::from_slice(bytes).ok()
}

fn read_zip_entry(zip: &mut zip::ZipArchive<fs::File>, name: &str) -> Option<Vec<u8>> {
    let mut entry = zip.by_name(name).ok()?;
    let mut buf = Vec::new();
    entry.read_to_end(&mut buf).ok()?;
    Some(buf)
}

fn minecraft_range(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Array(items) => {
            let parts: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
            (!parts.is_empty()).then(|| parts.join(" || "))
        }
        _ => None,
    }
}

/// Reads a jar's mod id and version; `None` for anything that isn't a readable Fabric or Quilt mod.
pub fn read_mod_jar(path: &Path) -> Option<ModJar> {
    if !path.is_file() {
        return None;
    }
    let mut zip = zip::ZipArchive::new(fs::File::open(path).ok()?).ok()?;
    if let Some(json) = read_zip_entry(&mut zip, "fabric.mod.json").and_then(|b| parse_json(&b)) {
        return Some(ModJar {
            path: path.to_path_buf(),
            id: json.get("id")?.as_str()?.to_string(),
            version: json.get("version").and_then(Value::as_str).unwrap_or("").to_string(),
            minecraft: json.get("depends").and_then(|d| d.get("minecraft")).and_then(minecraft_range),
        });
    }
    let json = read_zip_entry(&mut zip, "quilt.mod.json").and_then(|b| parse_json(&b))?;
    let ql = json.get("quilt_loader")?;
    Some(ModJar {
        path: path.to_path_buf(),
        id: ql.get("id")?.as_str()?.to_string(),
        version: ql.get("version").and_then(Value::as_str).unwrap_or("").to_string(),
        minecraft: None,
    })
}

/// The `.jar` files directly inside `dir`, sorted by name.
fn jar_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut jars: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("jar")))
        .collect();
    jars.sort();
    jars
}

fn newest(a: Option<String>, b: &str) -> Option<String> {
    match a {
        Some(a) if compare_versions(&a, b) != Ordering::Less => Some(a),
        _ => Some(b.to_string()),
    }
}

/// The instance in `dir`, if it has a readable `minecraftinstance.json`.
pub fn read(dir: &Path) -> Option<Instance> {
    let json = parse_json(&fs::read(dir.join("minecraftinstance.json")).ok()?)?;
    let name = json.get("name").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| {
        dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    });
    let game_version = json.get("gameVersion").and_then(Value::as_str).unwrap_or("").to_string();
    let loader =
        Loader::from_name(json.get("baseModLoader").and_then(|b| b.get("name")).and_then(Value::as_str));
    let mut instance = Instance {
        name,
        path: dir.to_path_buf(),
        game_version,
        loader,
        litematica: None,
        malilib: None,
        companion: None,
        companion_count: 0,
    };
    for jar in jar_files(&dir.join("mods")).iter().filter_map(|p| read_mod_jar(p)) {
        match jar.id.as_str() {
            "litematica" => instance.litematica = newest(instance.litematica.take(), &jar.version),
            "malilib" => instance.malilib = newest(instance.malilib.take(), &jar.version),
            COMPANION_ID => {
                instance.companion = newest(instance.companion.take(), &jar.version);
                instance.companion_count += 1;
            }
            _ => {}
        }
    }
    Some(instance)
}

/// Every instance under `dir`, sorted by name (case-insensitive). A missing folder has none.
pub fn scan(dir: &Path) -> io::Result<Vec<Instance>> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut found: Vec<Instance> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .filter_map(|p| read(&p))
        .collect();
    found.sort_by_key(|i| i.name.to_lowercase());
    Ok(found)
}

/// The numeric parts of a version: "1.21.11" → [1, 21, 11]; stops at the first non-numeric part.
fn parts(v: &str) -> Vec<u64> {
    let core = v.trim().split(['-', '+']).next().unwrap_or("");
    let mut out = Vec::new();
    for p in core.split('.') {
        match p.parse::<u64>() {
            Ok(n) => out.push(n),
            Err(_) => break,
        }
    }
    out
}

/// Compares versions by their numeric parts; missing parts count as 0 ("1.21" = "1.21.0").
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let (a, b) = (parts(a), parts(b));
    for i in 0..a.len().max(b.len()) {
        let ord = a.get(i).unwrap_or(&0).cmp(b.get(i).unwrap_or(&0));
        if ord != Ordering::Equal {
            return ord;
        }
    }
    Ordering::Equal
}

/// The version one step above `v` at part `index`: bump(26.2, 1) = 26.3, bump(1.21.4, 0) = 2.
fn bump(v: &str, index: usize) -> String {
    let mut p = parts(v);
    p.resize(p.len().max(index + 1), 0);
    p.truncate(index + 1);
    p[index] += 1;
    p.iter().map(u64::to_string).collect::<Vec<_>>().join(".")
}

fn matches_one(term: &str, game: &str) -> bool {
    let term = term.trim();
    if term.is_empty() || term == "*" {
        return true;
    }
    let cmp = |v: &str| compare_versions(game, v);
    if let Some(v) = term.strip_prefix(">=") {
        return cmp(v) != Ordering::Less;
    }
    if let Some(v) = term.strip_prefix("<=") {
        return cmp(v) != Ordering::Greater;
    }
    if let Some(v) = term.strip_prefix('>') {
        return cmp(v) == Ordering::Greater;
    }
    if let Some(v) = term.strip_prefix('<') {
        return cmp(v) == Ordering::Less;
    }
    if let Some(v) = term.strip_prefix('~') {
        // ~26.2 → >=26.2 <26.3; ~1.20.4 → >=1.20.4 <1.21
        return cmp(v) != Ordering::Less && cmp(&bump(v, 1)) == Ordering::Less;
    }
    if let Some(v) = term.strip_prefix('^') {
        return cmp(v) != Ordering::Less && cmp(&bump(v, 0)) == Ordering::Less;
    }
    let v = term.strip_prefix('=').unwrap_or(term);
    if let Some(prefix) = v.strip_suffix(".x").or_else(|| v.strip_suffix(".*")) {
        let (want, have) = (parts(prefix), parts(game));
        return have.len() >= want.len() && have[..want.len()] == want[..];
    }
    // Exact: the same parts, so "1.21.1" doesn't match "1.21.11".
    parts(v) == parts(game)
}

/// Whether a Fabric `depends` range accepts a game version. Supports `*`, exact, `x`-wildcards,
/// `>=`/`<=`/`>`/`<`, `~` and `^`; space-separated terms must all match, `||` separates alternatives.
pub fn version_matches(range: &str, game: &str) -> bool {
    range.split("||").any(|alt| alt.split_whitespace().all(|term| matches_one(term, game)))
}

/// The companion jars in the app's bundled folder.
pub fn bundled_jars(dir: &Path) -> Vec<ModJar> {
    jar_files(dir).iter().filter_map(|p| read_mod_jar(p)).filter(|j| j.id == COMPANION_ID).collect()
}

/// The bundled jar built for this game version, if any; the newest one if several match.
pub fn matching_jar<'a>(jars: &'a [ModJar], game_version: &str) -> Option<&'a ModJar> {
    jars.iter()
        .filter(|j| j.minecraft.as_deref().is_some_and(|r| version_matches(r, game_version)))
        .max_by(|a, b| compare_versions(&a.version, &b.version))
}

/// What the app can do for this instance, and the jar it would install.
pub fn status<'a>(instance: &Instance, jars: &'a [ModJar]) -> (InstanceStatus, Option<&'a ModJar>) {
    if !instance.loader.runs_fabric_mods() {
        return (InstanceStatus::NotFabric, None);
    }
    let Some(jar) = matching_jar(jars, &instance.game_version) else {
        return (InstanceStatus::NoBuild, None);
    };
    let s = match instance.companion.as_deref() {
        None => InstanceStatus::NotInstalled,
        Some(v) if v == jar.version && instance.companion_count == 1 => InstanceStatus::UpToDate,
        Some(v) if compare_versions(v, &jar.version) == Ordering::Greater => InstanceStatus::NewerInstalled,
        Some(_) => InstanceStatus::UpdateAvailable,
    };
    (s, Some(jar))
}

/// Puts `jar` into `<instance>/mods` and removes every other jar whose mod id is the companion's.
/// Returns the installed path.
///
/// Old copies are moved aside first (under names the game doesn't load), so if one can't be moved, for
/// example because a running game has it locked, nothing changes. The new jar is written through a
/// temporary file; if that fails the old copies are put back. Either way there's never two copies.
pub fn install(instance_path: &Path, jar: &ModJar) -> io::Result<PathBuf> {
    let mods = instance_path.join("mods");
    fs::create_dir_all(&mods)?;
    let file_name = jar.path.file_name().ok_or_else(|| io::Error::other("bundled jar has no file name"))?;
    let target = mods.join(file_name);

    let olds: Vec<PathBuf> = jar_files(&mods)
        .into_iter()
        .filter(|p| *p != target && read_mod_jar(p).is_some_and(|m| m.id == COMPANION_ID))
        .collect();
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let put_back = |moved: &[(PathBuf, PathBuf)]| {
        for (from, aside) in moved {
            let _ = fs::rename(aside, from);
        }
    };
    for old in olds {
        let aside = mods.join(format!(".schematicvault-old-{}.tmp", uuid::Uuid::new_v4()));
        if let Err(e) = fs::rename(&old, &aside) {
            put_back(&moved);
            return Err(e);
        }
        moved.push((old, aside));
    }

    // Not a .jar while it's being written, so the game would never load it.
    let temp = mods.join(format!(".schematicvault-{}.tmp", uuid::Uuid::new_v4()));
    if let Err(e) = fs::copy(&jar.path, &temp).and_then(|_| fs::rename(&temp, &target)) {
        let _ = fs::remove_file(&temp);
        put_back(&moved);
        return Err(e);
    }
    for (_, aside) in &moved {
        // A leftover .tmp file is never loaded, so a failure here is harmless.
        let _ = fs::remove_file(aside);
    }
    Ok(target)
}
