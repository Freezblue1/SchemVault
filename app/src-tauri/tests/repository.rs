use schematic_vault_lib::db::{FilterDefinition, Sort, Db, NewSchematic, SchematicRepository, SqliteSchematicRepository};
use schematic_vault_lib::library::{sha256_hex, FileStore};

fn sample(hash: &str) -> NewSchematic {
    NewSchematic {
        name: "Iron Farm".into(),
        author: "someone".into(),
        description: String::new(),
        mc_data_version: 3953,
        mc_version: "1.21".into(),
        litematic_version: 7,
        size: [10, 20, 30],
        region_count: 1,
        block_count: 1234,
        original_filename: "Iron Farm.litematic".into(),
        file_created_at: None,
        file_modified_at: None,
        sha256: hash.into(),
        size_bytes: 999,
        stored_path: format!("library/{}/{hash}.litematic", &hash[..2]),
        materials: vec![
            ("minecraft:glass".into(), 5),
            ("minecraft:hopper".into(), 40),
            ("minecraft:chest".into(), 12),
        ],
        preview_png: Some(vec![1, 2, 3]),
    }
}

fn repo() -> SqliteSchematicRepository {
    SqliteSchematicRepository::new(Db::open_in_memory().unwrap())
}

#[test]
fn migrations_seed_six_categories() {
    let db = Db::open_in_memory().unwrap();
    let names = db.category_names().unwrap();
    assert_eq!(names, ["Farm", "Building", "Tree", "Redstone", "Decoration", "Other"]);
}

#[test]
fn insert_then_list_and_get() {
    let repo = repo();
    let id = repo.insert_imported(&sample("ab12")).unwrap();

    let list = repo.query(&FilterDefinition::default(), &Sort::default(), &[]).unwrap().items;
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, id);
    assert_eq!(list[0].name, "Iron Farm");
    assert_eq!(list[0].size, [10, 20, 30]);
    assert!(list[0].has_preview);

    let detail = repo.get(id).unwrap().unwrap();
    assert_eq!(detail.sha256, "ab12");
    assert_eq!(detail.mc_version, "1.21");
    let items: Vec<_> = detail.materials.iter().map(|m| (m.item_id.as_str(), m.count)).collect();
    assert_eq!(
        items,
        [("minecraft:hopper", 40), ("minecraft:chest", 12), ("minecraft:glass", 5)]
    );
    assert!(detail.preview_png_base64.is_some());
    assert_eq!(detail.created_at, detail.updated_at);
}

#[test]
fn soft_deleted_hidden_from_list_and_get() {
    let repo = repo();
    let id = repo.insert_imported(&sample("cd34")).unwrap();
    repo.soft_delete(id).unwrap();
    assert!(repo.query(&FilterDefinition::default(), &Sort::default(), &[]).unwrap().items.is_empty());
    assert!(repo.get(id).unwrap().is_none());
}

#[test]
fn find_by_hash_reports_deleted() {
    let repo = repo();
    assert!(repo.find_by_hash("ef56").unwrap().is_none());
    let id = repo.insert_imported(&sample("ef56")).unwrap();
    let live = repo.find_by_hash("ef56").unwrap().unwrap();
    assert_eq!((live.schematic_id, live.deleted), (id, false));
    repo.soft_delete(id).unwrap();
    let gone = repo.find_by_hash("ef56").unwrap().unwrap();
    assert_eq!((gone.schematic_id, gone.deleted), (id, true));
}

#[test]
fn duplicate_live_hash_is_rejected() {
    let repo = repo();
    repo.insert_imported(&sample("aa00")).unwrap();
    assert!(repo.insert_imported(&sample("aa00")).is_err());
}

#[test]
fn store_is_content_addressed() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileStore::new(dir.path().to_path_buf());
    let bytes = b"some litematic bytes";
    let a = store.store(bytes).unwrap();
    let b = store.store(bytes).unwrap();
    assert_eq!(a.rel_path, b.rel_path);
    assert_eq!(a.sha256, sha256_hex(bytes));
    assert_eq!(a.size_bytes, bytes.len() as u64);
    assert_eq!(a.rel_path, format!("library/{}/{}.litematic", &a.sha256[..2], a.sha256));
    assert_eq!(std::fs::read(dir.path().join(&a.rel_path)).unwrap(), bytes);
}

#[test]
fn sha256_hex_known_value() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn preview_png_returns_stored_bytes() {
    let repo = repo();
    let id = repo.insert_imported(&sample("ab12")).unwrap();
    assert_eq!(repo.preview_png(id).unwrap(), Some(vec![1, 2, 3]));
}

#[test]
fn preview_png_none_without_preview() {
    let repo = repo();
    let id = repo.insert_imported(&NewSchematic { preview_png: None, ..sample("cd34") }).unwrap();
    assert_eq!(repo.preview_png(id).unwrap(), None);
    assert_eq!(repo.preview_png(uuid::Uuid::new_v4()).unwrap(), None);
    let with = repo.insert_imported(&sample("ef56")).unwrap();
    repo.soft_delete(with).unwrap();
    assert_eq!(repo.preview_png(with).unwrap(), None);
}
