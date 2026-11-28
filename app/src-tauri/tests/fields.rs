use schematic_vault_lib::db::Db;

#[test]
fn seeds_farm_fields_in_order() {
    let db = Db::open_in_memory().unwrap();
    assert_eq!(
        db.field_names("Farm").unwrap(),
        [
            "Output items",
            "Supported versions",
            "Difficulty",
            "Carpet required",
            "Carpet rules",
            "Other required mods",
            "AFK requirements",
            "How it works",
        ]
    );
}

#[test]
fn seeds_building_and_tree_fields() {
    let db = Db::open_in_memory().unwrap();
    assert_eq!(db.field_names("Building").unwrap(), ["Style", "Size", "Type"]);
    assert_eq!(db.field_names("Tree").unwrap(), ["Species", "Size", "Origin"]);
    assert!(db.field_names("Redstone").unwrap().is_empty());
}
