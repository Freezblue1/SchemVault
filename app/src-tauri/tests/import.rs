use std::path::{Path, PathBuf};

use schematic_vault_lib::db::{FilterDefinition, Sort, Db, SchematicRepository, SqliteSchematicRepository};
use schematic_vault_lib::import::{add_part_from_file, import_paths, ImportProgress, ImportReport};
use schematic_vault_lib::library::FileStore;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

struct Env {
    repo: SqliteSchematicRepository,
    store: FileStore,
    _data: tempfile::TempDir,
}

fn env() -> Env {
    let data = tempfile::tempdir().unwrap();
    Env {
        repo: SqliteSchematicRepository::new(Db::open_in_memory().unwrap()),
        store: FileStore::new(data.path().to_path_buf()),
        _data: data,
    }
}

fn run(env: &Env, paths: &[PathBuf]) -> (ImportReport, Vec<ImportProgress>) {
    let mut progress = Vec::new();
    let report = import_paths(paths, &env.repo, &env.store, &mut |p| progress.push(p));
    (report, progress)
}

fn copy_fixture(name: &str, to: &Path) {
    std::fs::copy(fixtures_dir().join(name), to).unwrap();
}

#[test]
fn imports_fixture_folder() {
    let env = env();
    let (report, progress) = run(&env, &[fixtures_dir()]);
    assert_eq!(report.imported.len(), 8, "{report:?}");
    assert!(report.failed.is_empty() && report.duplicates.is_empty());
    assert_eq!(progress.last().map(|p| (p.done, p.total)), Some((8, 8)));

    let list = env.repo.query(&FilterDefinition::default(), &Sort::default(), &[]).unwrap().items;
    let names: Vec<&str> = list.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"72k岩浆机v2"));
    assert!(names.contains(&"The S.S.S v1.1.2"), "Unnamed falls back to filename: {names:?}");
    assert!(names.contains(&"600w刷石机-世界纪录属于中国-QQDT的团队"));

    let lava = list.iter().find(|s| s.name == "72k岩浆机v2").unwrap();
    assert_eq!((lava.mc_version.as_str(), lava.size), ("1.20.4", [77, 121, 77]));
    assert_eq!(lava.block_count, 203_702);

    // Stored copies are byte-identical to the originals.
    for item in &report.imported {
        let d = env.repo.get(item.id).unwrap().unwrap();
        let stored = env.store.root().join(format!("library/{}/{}.litematic", &d.sha256[..2], d.sha256));
        let original = std::fs::read(fixtures_dir().join(&d.original_filename)).unwrap();
        assert_eq!(std::fs::read(stored).unwrap(), original, "{}", d.original_filename);
        assert!(!d.materials.is_empty());
    }
}

#[test]
fn second_import_reports_duplicates() {
    let env = env();
    run(&env, &[fixtures_dir()]);
    let (report, _) = run(&env, &[fixtures_dir()]);
    assert!(report.imported.is_empty());
    assert_eq!(report.duplicates.len(), 8);
    assert!(report.duplicates.iter().all(|d| !d.previously_deleted));
    assert_eq!(env.repo.query(&FilterDefinition::default(), &Sort::default(), &[]).unwrap().items.len(), 8);
}

#[test]
fn corrupt_file_reported_others_imported() {
    let env = env();
    let dir = tempfile::tempdir().unwrap();
    copy_fixture("DynastIce Jr.litematic", &dir.path().join("DynastIce Jr.litematic"));
    let nested = dir.path().join("nested");
    std::fs::create_dir(&nested).unwrap();
    copy_fixture("Iron Farm 256 Pod OW.litematic", &nested.join("Iron Farm.LITEMATIC"));
    std::fs::write(dir.path().join("broken.litematic"), b"random bytes, not gzip").unwrap();
    std::fs::write(dir.path().join("readme.txt"), b"hello").unwrap();

    let (report, _) = run(&env, &[dir.path().to_path_buf()]);
    assert_eq!(report.imported.len(), 2, "{report:?}");
    assert_eq!(report.failed.len(), 1);
    assert!(report.failed[0].path.ends_with("broken.litematic"));
    assert!(!report.failed[0].reason.is_empty());
    assert_eq!(report.skipped, 1);
    // A file that failed to parse is never copied into the store.
    let stored: usize = walk_count(&env.store.root().join("library"));
    assert_eq!(stored, 2);
}

fn walk_count(dir: &Path) -> usize {
    if !dir.exists() {
        return 0;
    }
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path();
            if p.is_dir() { walk_count(&p) } else { 1 }
        })
        .sum()
}

#[test]
fn same_file_twice_in_one_batch() {
    let env = env();
    let dir = tempfile::tempdir().unwrap();
    copy_fixture("DynastIce Jr.litematic", &dir.path().join("a.litematic"));
    copy_fixture("DynastIce Jr.litematic", &dir.path().join("b.litematic"));
    let (report, _) = run(&env, &[dir.path().to_path_buf()]);
    assert_eq!(report.imported.len(), 1);
    assert_eq!(report.duplicates.len(), 1);
    assert_eq!(report.duplicates[0].existing_id, report.imported[0].id);
}

#[test]
fn unnamed_falls_back_to_filename() {
    let env = env();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("My Copy.litematic");
    copy_fixture("The S.S.S v1.1.2.litematic", &path);
    let (report, _) = run(&env, &[path]);
    assert_eq!(report.imported[0].name, "My Copy");
}

#[test]
fn individual_files_can_be_dropped() {
    let env = env();
    let (report, _) = run(
        &env,
        &[fixtures_dir().join("DynastIce Jr.litematic"), fixtures_dir().join("72k岩浆机v2.litematic")],
    );
    assert_eq!(report.imported.len(), 2);
}

#[test]
fn missing_path_is_reported_not_fatal() {
    let env = env();
    let (report, _) = run(
        &env,
        &[fixtures_dir().join("does-not-exist.litematic"), fixtures_dir().join("DynastIce Jr.litematic")],
    );
    assert_eq!(report.imported.len(), 1);
    assert_eq!(report.failed.len(), 1);
}

#[test]
fn previously_deleted_is_flagged() {
    let env = env();
    let file = fixtures_dir().join("DynastIce Jr.litematic");
    let (first, _) = run(&env, std::slice::from_ref(&file));
    env.repo.soft_delete(first.imported[0].id).unwrap();
    let (again, _) = run(&env, &[file]);
    assert!(again.imported.is_empty());
    assert_eq!(again.duplicates.len(), 1);
    assert!(again.duplicates[0].previously_deleted);
}

// ---- adding a file as a part of an existing farm ----

fn import_one(env: &Env, name: &str) -> uuid::Uuid {
    let (report, _) = run(env, &[fixtures_dir().join(name)]);
    report.imported[0].id
}

#[test]
fn add_part_from_file_adds_a_part() {
    let env = env();
    let farm = import_one(&env, "Iron Farm 256 Pod OW.litematic");
    let part = add_part_from_file(&fixtures_dir().join("DynastIce Jr.litematic"), farm, &env.repo, &env.store).unwrap();
    let d = env.repo.get(farm).unwrap().unwrap();
    assert_eq!(d.parts.len(), 2);
    assert_eq!((d.parts[1].id, d.parts[1].name.as_str()), (part, "DynastIce Jr"));
    let (_, path) = env.repo.part_stored_path(farm, Some(part)).unwrap().unwrap();
    assert_eq!(
        std::fs::read(env.store.root().join(path)).unwrap(),
        std::fs::read(fixtures_dir().join("DynastIce Jr.litematic")).unwrap()
    );
}

#[test]
fn add_part_refuses_a_file_in_this_farm() {
    let env = env();
    let farm = import_one(&env, "Iron Farm 256 Pod OW.litematic");
    let err = add_part_from_file(&fixtures_dir().join("Iron Farm 256 Pod OW.litematic"), farm, &env.repo, &env.store)
        .unwrap_err();
    assert_eq!(err, "That file is already a part of this farm");
}

#[test]
fn add_part_refuses_a_file_in_another_farm() {
    let env = env();
    let farm = import_one(&env, "Iron Farm 256 Pod OW.litematic");
    import_one(&env, "DynastIce Jr.litematic");
    let err =
        add_part_from_file(&fixtures_dir().join("DynastIce Jr.litematic"), farm, &env.repo, &env.store).unwrap_err();
    assert_eq!(err, "That file is already in your library as DynastIce Jr. Use Join instead.");
    assert_eq!(env.repo.parts(farm).unwrap().len(), 1);
}

#[test]
fn add_part_reuses_file_of_deleted_schematic() {
    let env = env();
    let farm = import_one(&env, "Iron Farm 256 Pod OW.litematic");
    let gone = import_one(&env, "DynastIce Jr.litematic");
    env.repo.soft_delete(gone).unwrap();
    add_part_from_file(&fixtures_dir().join("DynastIce Jr.litematic"), farm, &env.repo, &env.store).unwrap();
    assert_eq!(env.repo.parts(farm).unwrap().len(), 2);
    assert_eq!(walk_count(&env.store.root().join("library")), 2);
}

#[test]
fn add_part_reports_an_unreadable_file() {
    let env = env();
    let farm = import_one(&env, "Iron Farm 256 Pod OW.litematic");
    let bad = env.store.root().join("bad.litematic");
    std::fs::write(&bad, b"not a schematic").unwrap();
    assert!(add_part_from_file(&bad, farm, &env.repo, &env.store).is_err());
    assert_eq!(env.repo.parts(farm).unwrap().len(), 1);
}
