use schematic_vault_lib::db::{
    Builtins, CategoryFilter, Condition, Db, FilterDefinition, Range, SavedFilterRepository, SqliteSavedFilterRepository,
    VersionSpan,
};
use uuid::Uuid;

fn repo_at(dir: &tempfile::TempDir) -> SqliteSavedFilterRepository {
    SqliteSavedFilterRepository::new(Db::open(&dir.path().join("vault.db")).unwrap())
}

#[test]
fn create_list_rename_delete() {
    let dir = tempfile::tempdir().unwrap();
    let repo = repo_at(&dir);
    let a = repo.create("Plains farms", &FilterDefinition::default()).unwrap();
    let b = repo.create("Favorites", &FilterDefinition::default()).unwrap();
    assert_eq!(repo.list().unwrap().iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Plains farms", "Favorites"]);
    repo.rename(a.id, "Plains").unwrap();
    repo.delete(b.id).unwrap();
    let left = repo.list().unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].name, "Plains");
    assert!(repo.create("  ", &FilterDefinition::default()).is_err());
}

#[test]
fn definition_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let repo = repo_at(&dir);
    let def = FilterDefinition {
        category: CategoryFilter::Id(Uuid::new_v4()),
        search: "iron 岩浆".into(),
        compatible_with: Some("1.21.4".into()),
        builtins: Builtins {
            favorite: Some(true),
            size_x: Range { min: Some(1.0), max: None },
            size_y: Range { min: None, max: Some(64.0) },
            size_z: Range::default(),
            block_count: Range { min: Some(10.0), max: Some(5000.0) },
            made_in: Some(VersionSpan { from: Some("1.17".into()), to: None }),
        },
        conditions: vec![Condition {
            field_id: Uuid::new_v4(),
            text: Some("ledge".into()),
            range: Some(Range { min: Some(2.0), max: Some(4.0) }),
            boolean: Some(false),
            options: vec![Uuid::new_v4()],
            items: vec!["minecraft:iron_ingot".into()],
            min_rate: Some(1000.0),
        }],
        ids: None,
    };
    let saved = repo.create("Everything", &def).unwrap();
    let back = repo.list().unwrap().into_iter().find(|f| f.id == saved.id).unwrap();
    assert_eq!(back.definition, def);
}

#[test]
fn ids_are_never_saved() {
    let dir = tempfile::tempdir().unwrap();
    let repo = repo_at(&dir);
    let def = FilterDefinition { ids: Some(vec![Uuid::new_v4()]), ..FilterDefinition::default() };
    repo.create("Review", &def).unwrap();
    assert_eq!(repo.list().unwrap()[0].definition.ids, None);
}

#[test]
fn unparseable_definition_loads_as_default() {
    let dir = tempfile::tempdir().unwrap();
    let repo = repo_at(&dir);
    let saved = repo.create("Old", &FilterDefinition::default()).unwrap();
    let conn = rusqlite::Connection::open(dir.path().join("vault.db")).unwrap();
    conn.execute("UPDATE saved_filters SET definition = '{\"category\": 42}' WHERE id = ?1", [saved.id.to_string()])
        .unwrap();
    let back = repo.list().unwrap();
    assert_eq!(back[0].name, "Old");
    assert_eq!(back[0].definition, FilterDefinition::default());
}
