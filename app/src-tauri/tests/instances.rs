use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use schematic_vault_lib::instances::{
    bundled_jars, install, matching_jar, read_mod_jar, scan, status, version_matches, InstanceStatus, Loader,
};

/// Writes a jar holding a `fabric.mod.json` with the given id, version and Minecraft range.
fn fake_jar(path: &Path, id: &str, version: &str, minecraft: Option<&str>) {
    let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
    zip.start_file::<_, ()>("fabric.mod.json", zip::write::FileOptions::default()).unwrap();
    let depends = match minecraft {
        Some(mc) => format!(r#", "depends": {{ "fabricloader": ">=0.15", "minecraft": "{mc}" }}"#),
        None => String::new(),
    };
    write!(zip, r#"{{ "schemaVersion": 1, "id": "{id}", "version": "{version}"{depends} }}"#).unwrap();
    zip.finish().unwrap();
}

fn fake_quilt_jar(path: &Path, id: &str, version: &str) {
    let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
    zip.start_file::<_, ()>("quilt.mod.json", zip::write::FileOptions::default()).unwrap();
    write!(zip, r#"{{ "schema_version": 1, "quilt_loader": {{ "id": "{id}", "version": "{version}" }} }}"#).unwrap();
    zip.finish().unwrap();
}

/// Writes `<root>/<folder>/minecraftinstance.json` (with a BOM, like CurseForge) and an empty `mods`.
fn fake_instance(root: &Path, folder: &str, name: &str, game: &str, loader: Option<&str>) -> PathBuf {
    let dir = root.join(folder);
    fs::create_dir_all(dir.join("mods")).unwrap();
    let base = match loader {
        Some(l) => format!(r#"{{ "name": "{l}", "minecraftVersion": "{game}" }}"#),
        None => "null".into(),
    };
    let json = format!("\u{feff}{{ \"name\": \"{name}\", \"gameVersion\": \"{game}\", \"baseModLoader\": {base} }}");
    fs::write(dir.join("minecraftinstance.json"), json).unwrap();
    dir
}

/// Bundled jars like the app ships: 1.21.11 exact, ~26.2, ~26.3, all at `version`.
fn bundled(dir: &Path, version: &str) -> PathBuf {
    let b = dir.join("bundled");
    fs::create_dir_all(&b).unwrap();
    fake_jar(&b.join(format!("schematicvault-{version}+1.21.11.jar")), "schematicvault", version, Some("1.21.11"));
    fake_jar(&b.join(format!("schematicvault-{version}+26.2.jar")), "schematicvault", version, Some("~26.2"));
    fake_jar(&b.join(format!("schematicvault-{version}+26.3.jar")), "schematicvault", version, Some("~26.3"));
    b
}

fn jar_names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> =
        fs::read_dir(dir.join("mods")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

#[test]
fn scan_reads_name_version_loader() {
    let tmp = tempfile::tempdir().unwrap();
    fake_instance(tmp.path(), "a", "l'alsace", "26.2", Some("fabric-0.20.1-26.2"));
    fake_instance(tmp.path(), "b", "Big Forge Pack", "1.20.1", Some("forge-47.2.0"));
    fake_instance(tmp.path(), "c", "Neo", "1.21.1", Some("neoforge-21.1.1"));
    fake_instance(tmp.path(), "d", "Quilted", "1.20.4", Some("quilt-0.26.0"));
    fake_instance(tmp.path(), "e", "Plain", "1.21.4", None);
    fs::create_dir_all(tmp.path().join("not-an-instance")).unwrap();

    let found = scan(tmp.path()).unwrap();
    let summary: Vec<(String, String, Loader)> =
        found.iter().map(|i| (i.name.clone(), i.game_version.clone(), i.loader)).collect();
    assert_eq!(
        summary,
        vec![
            ("Big Forge Pack".into(), "1.20.1".into(), Loader::Forge),
            ("l'alsace".into(), "26.2".into(), Loader::Fabric),
            ("Neo".into(), "1.21.1".into(), Loader::NeoForge),
            ("Plain".into(), "1.21.4".into(), Loader::Vanilla),
            ("Quilted".into(), "1.20.4".into(), Loader::Quilt),
        ]
    );
    assert_eq!(found[1].path, tmp.path().join("a"));
}

#[test]
fn scan_finds_mods_by_id_not_file_name() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = fake_instance(tmp.path(), "a", "Pack", "26.2", Some("fabric-0.20.1-26.2"));
    fake_jar(&dir.join("mods/whatever-1.jar"), "litematica", "0.28.3", Some("26.2"));
    fake_jar(&dir.join("mods/lib.jar"), "malilib", "0.29.6", Some("26.2"));
    fake_jar(&dir.join("mods/renamed.jar"), "schematicvault", "0.5.0", Some("~26.2"));
    fake_jar(&dir.join("mods/schematicvault-fake.jar"), "something-else", "1.0", None);

    let i = &scan(tmp.path()).unwrap()[0];
    assert_eq!(i.litematica.as_deref(), Some("0.28.3"));
    assert_eq!(i.malilib.as_deref(), Some("0.29.6"));
    assert_eq!(i.companion.as_deref(), Some("0.5.0"));
}

#[test]
fn quilt_jars_are_read() {
    let tmp = tempfile::tempdir().unwrap();
    let jar = tmp.path().join("q.jar");
    fake_quilt_jar(&jar, "litematica", "0.20.0");
    let m = read_mod_jar(&jar).unwrap();
    assert_eq!((m.id.as_str(), m.version.as_str()), ("litematica", "0.20.0"));
}

#[test]
fn scan_skips_broken_and_odd_files() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = fake_instance(tmp.path(), "a", "Pack", "26.2", Some("fabric-0.20.1-26.2"));
    fs::write(dir.join("mods/broken.jar"), b"not a zip").unwrap();
    fs::write(dir.join("mods/readme.txt"), b"hi").unwrap();
    fs::create_dir_all(dir.join("mods/folder.jar")).unwrap();
    fake_jar(&dir.join("mods/litematica.jar.disabled"), "litematica", "0.1", None);
    fake_jar(&dir.join("mods/ok.jar"), "litematica", "0.28.3", None);
    // An instance whose manifest is broken is left out.
    fs::create_dir_all(tmp.path().join("bad")).unwrap();
    fs::write(tmp.path().join("bad/minecraftinstance.json"), "{ nope").unwrap();

    let found = scan(tmp.path()).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].litematica.as_deref(), Some("0.28.3"));
    assert!(read_mod_jar(&dir.join("mods/broken.jar")).is_none());
}

#[test]
fn missing_instances_dir_is_empty() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(scan(&tmp.path().join("nope")).unwrap().is_empty());
}

#[test]
fn version_ranges() {
    assert!(version_matches("1.21.11", "1.21.11"));
    assert!(!version_matches("1.21.11", "1.21.10"));
    assert!(!version_matches("1.21.11", "1.21.1"));
    assert!(version_matches("~26.2", "26.2"));
    assert!(version_matches("~26.2", "26.2.1"));
    assert!(!version_matches("~26.2", "26.20"));
    assert!(!version_matches("~26.2", "26.3"));
    assert!(version_matches(">=1.20 <1.21", "1.20.6"));
    assert!(!version_matches(">=1.20 <1.21", "1.21"));
    assert!(!version_matches(">=1.20 <1.21", "1.19.4"));
    assert!(version_matches(">1.19", "1.20"));
    assert!(version_matches("<=1.20", "1.20"));
    assert!(version_matches("*", "1.16.5"));
    assert!(version_matches("1.20.x", "1.20.4"));
}

#[test]
fn matching_picks_the_jar_for_the_version() {
    let tmp = tempfile::tempdir().unwrap();
    let jars = bundled_jars(&bundled(tmp.path(), "1.0.0"));
    assert_eq!(jars.len(), 3);
    let name = |g: &str| {
        matching_jar(&jars, g).map(|j| j.path.file_name().unwrap().to_string_lossy().into_owned())
    };
    assert_eq!(name("26.2").as_deref(), Some("schematicvault-1.0.0+26.2.jar"));
    assert_eq!(name("26.2.1").as_deref(), Some("schematicvault-1.0.0+26.2.jar"));
    assert_eq!(name("1.21.11").as_deref(), Some("schematicvault-1.0.0+1.21.11.jar"));
    assert_eq!(name("1.21.10"), None);
}

#[test]
fn status_per_case() {
    let tmp = tempfile::tempdir().unwrap();
    let jars = bundled_jars(&bundled(tmp.path(), "1.0.0"));
    let root = tmp.path().join("inst");
    fake_instance(&root, "forge", "Forge", "26.2", Some("forge-1"));
    fake_instance(&root, "vanilla", "Vanilla", "26.2", None);
    fake_instance(&root, "nobuild", "No build", "1.21.10", Some("fabric-0.20.1-1.21.10"));
    let up = fake_instance(&root, "uptodate", "Up", "26.2", Some("fabric-0.20.1-26.2"));
    fake_jar(&up.join("mods/sv.jar"), "schematicvault", "1.0.0", Some("~26.2"));
    let old = fake_instance(&root, "old", "Old", "26.3", Some("fabric-0.20.1-26.3"));
    fake_jar(&old.join("mods/sv.jar"), "schematicvault", "0.5.0", Some("~26.3"));
    fake_instance(&root, "fresh", "Fresh", "1.21.11", Some("quilt-0.26"));

    let found = scan(&root).unwrap();
    let get = |n: &str| {
        let i = found.iter().find(|i| i.name == n).unwrap();
        let (s, jar) = status(i, &jars);
        (s, jar.map(|j| j.version.clone()))
    };
    assert_eq!(get("Forge"), (InstanceStatus::NotFabric, None));
    assert_eq!(get("Vanilla"), (InstanceStatus::NotFabric, None));
    assert_eq!(get("No build"), (InstanceStatus::NoBuild, None));
    assert_eq!(get("Up"), (InstanceStatus::UpToDate, Some("1.0.0".into())));
    assert_eq!(get("Old"), (InstanceStatus::UpdateAvailable, Some("1.0.0".into())));
    assert_eq!(get("Fresh"), (InstanceStatus::NotInstalled, Some("1.0.0".into())));
}

#[test]
fn install_adds_jar_and_removes_old_companion_only() {
    let tmp = tempfile::tempdir().unwrap();
    let jars = bundled_jars(&bundled(tmp.path(), "1.0.0"));
    let dir = fake_instance(tmp.path(), "a", "Pack", "26.2", Some("fabric-0.20.1-26.2"));
    fake_jar(&dir.join("mods/schematicvault-0.5.0+26.2.jar"), "schematicvault", "0.5.0", Some("~26.2"));
    fake_jar(&dir.join("mods/my-renamed-copy.jar"), "schematicvault", "0.4.0", Some("~26.2"));
    fake_jar(&dir.join("mods/litematica.jar"), "litematica", "0.28.3", None);
    fake_jar(&dir.join("mods/schematicvault-lookalike.jar"), "schematicdrop", "1.1.0", None);
    fs::write(dir.join("mods/broken.jar"), b"junk").unwrap();
    fs::write(dir.join("mods/notes.txt"), b"keep me").unwrap();

    let jar = matching_jar(&jars, "26.2").unwrap();
    let placed = install(&dir, jar).unwrap();

    assert_eq!(placed, dir.join("mods/schematicvault-1.0.0+26.2.jar"));
    assert_eq!(fs::read(&placed).unwrap(), fs::read(&jar.path).unwrap());
    assert_eq!(
        jar_names(&dir),
        vec!["broken.jar", "litematica.jar", "notes.txt", "schematicvault-1.0.0+26.2.jar", "schematicvault-lookalike.jar"]
    );
    assert_eq!(scan(tmp.path()).unwrap()[0].companion.as_deref(), Some("1.0.0"));
}

#[test]
fn install_twice_is_idempotent() {
    let tmp = tempfile::tempdir().unwrap();
    let jars = bundled_jars(&bundled(tmp.path(), "1.0.0"));
    let dir = fake_instance(tmp.path(), "a", "Pack", "26.3", Some("fabric-0.20.1-26.3"));
    let jar = matching_jar(&jars, "26.3").unwrap();
    install(&dir, jar).unwrap();
    install(&dir, jar).unwrap();
    assert_eq!(jar_names(&dir), vec!["schematicvault-1.0.0+26.3.jar"]);
}

#[test]
fn install_creates_a_missing_mods_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let jars = bundled_jars(&bundled(tmp.path(), "1.0.0"));
    let dir = fake_instance(tmp.path(), "a", "Pack", "26.3", Some("fabric-0.20.1-26.3"));
    fs::remove_dir(dir.join("mods")).unwrap();
    install(&dir, matching_jar(&jars, "26.3").unwrap()).unwrap();
    assert_eq!(jar_names(&dir), vec!["schematicvault-1.0.0+26.3.jar"]);
}

/// A locked old jar (Windows keeps files open by a running game locked) must not leave two copies.
#[cfg(windows)]
#[test]
fn install_changes_nothing_when_an_old_jar_is_locked() {
    use std::os::windows::fs::OpenOptionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let jars = bundled_jars(&bundled(tmp.path(), "1.0.0"));
    let dir = fake_instance(tmp.path(), "a", "Pack", "26.2", Some("fabric-0.20.1-26.2"));
    let old = dir.join("mods/schematicvault-0.5.0+26.2.jar");
    fake_jar(&old, "schematicvault", "0.5.0", Some("~26.2"));
    // Open without FILE_SHARE_DELETE, so it can't be removed.
    let _lock = fs::OpenOptions::new().read(true).share_mode(1 /* FILE_SHARE_READ */).open(&old).unwrap();

    assert!(install(&dir, matching_jar(&jars, "26.2").unwrap()).is_err());
    assert_eq!(jar_names(&dir), vec!["schematicvault-0.5.0+26.2.jar"]);
}

#[test]
fn newer_installed_jar_is_not_downgraded() {
    let tmp = tempfile::tempdir().unwrap();
    let jars = bundled_jars(&bundled(tmp.path(), "1.0.0"));
    let root = tmp.path().join("inst");
    let newer = fake_instance(&root, "newer", "Newer", "26.2", Some("fabric-0.20.1-26.2"));
    fake_jar(&newer.join("mods/sv.jar"), "schematicvault", "1.2.0", Some("~26.2"));
    let dup = fake_instance(&root, "dup", "Dup", "26.2", Some("fabric-0.20.1-26.2"));
    fake_jar(&dup.join("mods/a.jar"), "schematicvault", "1.0.0", Some("~26.2"));
    fake_jar(&dup.join("mods/b.jar"), "schematicvault", "1.0.0", Some("~26.2"));

    let found = scan(&root).unwrap();
    let get = |n: &str| status(found.iter().find(|i| i.name == n).unwrap(), &jars).0;
    assert_eq!(get("Newer"), InstanceStatus::NewerInstalled);
    // Two copies of the same version still need the cleanup an update does.
    assert_eq!(get("Dup"), InstanceStatus::UpdateAvailable);
}

/// Leftover jars from an older app version next to the new ones: the newest build wins.
#[test]
fn matching_prefers_the_newest_bundled_build() {
    let tmp = tempfile::tempdir().unwrap();
    let b = bundled(tmp.path(), "1.0.1");
    fake_jar(&b.join("schematicvault-1.0.0+26.2.jar"), "schematicvault", "1.0.0", Some("~26.2"));
    let jars = bundled_jars(&b);
    assert_eq!(matching_jar(&jars, "26.2").unwrap().version, "1.0.1");
}
