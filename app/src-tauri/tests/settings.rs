use schematic_vault_lib::settings::{load, save, Settings, SETTINGS_FILE};

#[test]
fn settings_defaults_and_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let s = load(dir.path());
    assert_eq!(s, Settings { curseforge_instances_dir: None, api_enabled: true });

    let changed = Settings { curseforge_instances_dir: Some("D:/Games/Instances".into()), api_enabled: false };
    save(dir.path(), &changed).unwrap();
    assert_eq!(load(dir.path()), changed);
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.path().join(SETTINGS_FILE)).unwrap()).unwrap();
    assert_eq!(json["curseforgeInstancesDir"], "D:/Games/Instances");
    assert_eq!(json["apiEnabled"], false);
    // Only the settings file is left (no temp file).
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn damaged_settings_are_defaults() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(SETTINGS_FILE), "{ not json").unwrap();
    assert_eq!(load(dir.path()), Settings::default());
    // A file missing a key keeps the other one.
    std::fs::write(dir.path().join(SETTINGS_FILE), r#"{ "apiEnabled": false }"#).unwrap();
    assert_eq!(load(dir.path()), Settings { curseforge_instances_dir: None, api_enabled: false });
}

#[test]
fn save_creates_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let nested = dir.path().join("a").join("b");
    save(&nested, &Settings::default()).unwrap();
    assert_eq!(load(&nested), Settings::default());
}
