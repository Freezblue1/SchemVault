//! Tauri commands for settings, CurseForge instances, backups and app info. Thin, like `commands`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use tauri::State;

use crate::api::ApiControl;
use crate::backup::{self, BackupManifest, Prepared};
use crate::db::Db;
use crate::instances::{self, Instance, InstanceStatus, Loader, ModJar};
use crate::settings::{self, Settings};

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub struct SystemState {
    pub db: Db,
    pub data_dir: PathBuf,
    /// Where `settings.json` (and the API's connection file) live.
    pub config_dir: PathBuf,
    /// Folders that may hold the bundled companion jars; the first one with any is used.
    pub mods_dirs: Vec<PathBuf>,
    pub app_version: String,
    pub settings: Mutex<Settings>,
    /// Checked backups waiting for the user to confirm, by token.
    pub pending: Mutex<HashMap<String, Prepared>>,
}

impl SystemState {
    fn settings(&self) -> Settings {
        self.settings.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn update_settings(&self, change: impl FnOnce(&mut Settings)) -> CmdResult<Settings> {
        let mut guard = self.settings.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = guard.clone();
        change(&mut next);
        settings::save(&self.config_dir, &next).map_err(|e| format!("The settings couldn't be saved: {e}"))?;
        *guard = next.clone();
        Ok(next)
    }

    fn instances_dir(&self) -> Option<PathBuf> {
        match self.settings().curseforge_instances_dir {
            Some(d) => Some(PathBuf::from(d)),
            None => instances::default_instances_dir(),
        }
    }

    fn bundled(&self) -> Vec<ModJar> {
        self.mods_dirs.iter().map(|d| instances::bundled_jars(d)).find(|j| !j.is_empty()).unwrap_or_default()
    }

    fn backups_dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }
}

// ---- Settings ----

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    /// `null` = the default folder.
    pub instances_dir: Option<String>,
    pub default_instances_dir: Option<String>,
    pub api_enabled: bool,
    pub api_running: bool,
}

async fn settings_view(sys: &SystemState, api: &ApiControl) -> SettingsView {
    let s = sys.settings();
    SettingsView {
        instances_dir: s.curseforge_instances_dir,
        default_instances_dir: instances::default_instances_dir().map(|p| p.to_string_lossy().into_owned()),
        api_enabled: s.api_enabled,
        api_running: api.info().await.is_some(),
    }
}

#[tauri::command]
pub async fn get_settings(sys: State<'_, SystemState>, api: State<'_, ApiControl>) -> CmdResult<SettingsView> {
    Ok(settings_view(&sys, &api).await)
}

#[tauri::command]
pub async fn set_instances_dir(
    sys: State<'_, SystemState>,
    api: State<'_, ApiControl>,
    path: Option<String>,
) -> CmdResult<SettingsView> {
    let path = path.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
    sys.update_settings(|s| s.curseforge_instances_dir = path)?;
    Ok(settings_view(&sys, &api).await)
}

#[tauri::command]
pub async fn set_api_enabled(
    sys: State<'_, SystemState>,
    api: State<'_, ApiControl>,
    enabled: bool,
) -> CmdResult<SettingsView> {
    sys.update_settings(|s| s.api_enabled = enabled)?;
    if enabled {
        api.start().await.map_err(|e| format!("The local API couldn't start: {e}"))?;
    } else {
        api.stop().await;
    }
    Ok(settings_view(&sys, &api).await)
}

// ---- Instances ----

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceView {
    pub name: String,
    pub path: String,
    pub game_version: String,
    pub loader: Loader,
    pub litematica: Option<String>,
    pub malilib: Option<String>,
    pub companion: Option<String>,
    pub status: InstanceStatus,
    /// The bundled version this instance would get, when there's a build for it.
    pub bundled_version: Option<String>,
}

fn instance_view(i: Instance, jars: &[ModJar]) -> InstanceView {
    let (status, jar) = instances::status(&i, jars);
    InstanceView {
        bundled_version: jar.map(|j| j.version.clone()),
        name: i.name,
        path: i.path.to_string_lossy().into_owned(),
        game_version: i.game_version,
        loader: i.loader,
        litematica: i.litematica,
        malilib: i.malilib,
        companion: i.companion,
        status,
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstancesView {
    pub dir: Option<String>,
    pub exists: bool,
    /// The companion version the app ships (`null` if no jars are bundled).
    pub bundled_version: Option<String>,
    pub instances: Vec<InstanceView>,
}

fn list_instances_blocking(sys: &SystemState) -> CmdResult<InstancesView> {
    let jars = sys.bundled();
    let bundled_version = jars.iter().map(|j| j.version.clone()).max_by(|a, b| instances::compare_versions(a, b));
    let Some(dir) = sys.instances_dir() else {
        return Ok(InstancesView { dir: None, exists: false, bundled_version, instances: Vec::new() });
    };
    let found = instances::scan(&dir).map_err(|e| format!("The instances folder couldn't be read: {e}"))?;
    Ok(InstancesView {
        dir: Some(dir.to_string_lossy().into_owned()),
        exists: dir.is_dir(),
        bundled_version,
        instances: found.into_iter().map(|i| instance_view(i, &jars)).collect(),
    })
}

#[tauri::command]
pub async fn list_instances(app: tauri::AppHandle) -> CmdResult<InstancesView> {
    tauri::async_runtime::spawn_blocking(move || {
        let sys = tauri::Manager::state::<SystemState>(&app);
        list_instances_blocking(&sys)
    })
    .await
    .map_err(err)?
}

fn same_path(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Only folders directly inside the instances folder can be installed into.
fn checked_instance(sys: &SystemState, path: &str) -> CmdResult<Instance> {
    let path = PathBuf::from(path);
    let dir = sys.instances_dir().ok_or("No instances folder is set.")?;
    if !path.parent().is_some_and(|p| same_path(p, &dir)) {
        return Err("That folder isn't in the instances folder.".into());
    }
    instances::read(&path).ok_or_else(|| "That folder isn't a CurseForge instance.".into())
}

#[tauri::command]
pub async fn install_mod(app: tauri::AppHandle, instance_path: String) -> CmdResult<InstanceView> {
    tauri::async_runtime::spawn_blocking(move || {
        let sys = tauri::Manager::state::<SystemState>(&app);
        let instance = checked_instance(&sys, &instance_path)?;
        let jars = sys.bundled();
        let (status, jar) = instances::status(&instance, &jars);
        let jar = match (status, jar) {
            (InstanceStatus::NotFabric, _) => return Err("The companion mod needs a Fabric instance.".into()),
            (InstanceStatus::NewerInstalled, _) => {
                return Err("A newer version of the companion mod is already installed.".into());
            }
            (_, None) => return Err(format!("There's no build of the companion mod for {}.", instance.game_version)),
            (_, Some(j)) => j.clone(),
        };
        instances::install(&instance.path, &jar).map_err(|e| {
            format!("The mod couldn't be installed: {e}. If the game is running, close it and try again.")
        })?;
        let updated = instances::read(&instance.path).ok_or("The instance couldn't be read after installing.")?;
        Ok(instance_view(updated, &jars))
    })
    .await
    .map_err(err)?
}

// ---- Backups ----

#[tauri::command]
pub async fn export_backup(app: tauri::AppHandle, path: String) -> CmdResult<BackupManifest> {
    tauri::async_runtime::spawn_blocking(move || {
        let sys = tauri::Manager::state::<SystemState>(&app);
        backup::export(&sys.db, &sys.data_dir, Path::new(&path), &sys.app_version).map_err(err)
    })
    .await
    .map_err(err)?
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestorePreview {
    pub token: String,
    pub manifest: BackupManifest,
    /// Schematics in the backup.
    pub schematic_count: u64,
    /// Schematics in the current library.
    pub current_count: u64,
}

#[tauri::command]
pub async fn inspect_backup(app: tauri::AppHandle, path: String) -> CmdResult<RestorePreview> {
    tauri::async_runtime::spawn_blocking(move || {
        let sys = tauri::Manager::state::<SystemState>(&app);
        let prepared = backup::inspect(Path::new(&path), &sys.data_dir).map_err(err)?;
        let current_count = sys.db.schematic_count().map_err(err)?;
        let token = uuid::Uuid::new_v4().simple().to_string();
        let preview = RestorePreview {
            token: token.clone(),
            manifest: prepared.manifest.clone(),
            schematic_count: prepared.schematic_count,
            current_count,
        };
        sys.pending.lock().unwrap_or_else(|e| e.into_inner()).insert(token, prepared);
        Ok(preview)
    })
    .await
    .map_err(err)?
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    /// Where the replaced library was saved.
    pub safety_backup: String,
    pub schematic_count: u64,
}

#[tauri::command]
pub async fn restore_backup(app: tauri::AppHandle, token: String) -> CmdResult<RestoreResult> {
    tauri::async_runtime::spawn_blocking(move || {
        let sys = tauri::Manager::state::<SystemState>(&app);
        let prepared = sys
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&token)
            .ok_or("This backup is no longer ready to restore. Choose it again.")?;
        let safety = backup::restore(&sys.db, &sys.data_dir, prepared, &sys.app_version)
            .map_err(|e| format!("The backup couldn't be restored, and your library is unchanged: {e}"))?;
        Ok(RestoreResult {
            safety_backup: safety.to_string_lossy().into_owned(),
            schematic_count: sys.db.schematic_count().map_err(err)?,
        })
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub fn cancel_restore(sys: State<'_, SystemState>, token: String) {
    // Dropping the prepared backup removes its staging folder.
    let removed = sys.pending.lock().unwrap_or_else(|e| e.into_inner()).remove(&token);
    drop(removed);
}

// ---- App ----

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub data_dir: String,
    pub backups_dir: String,
}

#[tauri::command]
pub fn app_info(sys: State<'_, SystemState>) -> AppInfo {
    AppInfo {
        version: sys.app_version.clone(),
        data_dir: sys.data_dir.to_string_lossy().into_owned(),
        backups_dir: sys.backups_dir().to_string_lossy().into_owned(),
    }
}

/// Opens a folder in Explorer: the data folder, the backups folder, the instances folder or an instance.
#[tauri::command]
pub fn open_path(sys: State<'_, SystemState>, path: String) -> CmdResult<()> {
    let path = PathBuf::from(path);
    if same_path(&path, &sys.backups_dir()) || path == sys.backups_dir() {
        std::fs::create_dir_all(&path).map_err(err)?;
    }
    let instances = sys.instances_dir();
    let allowed = same_path(&path, &sys.data_dir)
        || same_path(&path, &sys.backups_dir())
        || instances.as_deref().is_some_and(|d| {
            same_path(&path, d) || path.parent().is_some_and(|p| same_path(p, d))
        });
    if !allowed || !path.is_dir() {
        return Err("That folder can't be opened from here.".into());
    }
    // Explorer reports exit code 1 even when it opened the folder, so only a failure to launch counts.
    std::process::Command::new("explorer").arg(&path).spawn().map_err(err)?;
    Ok(())
}
