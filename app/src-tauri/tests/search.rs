mod common;

use std::path::PathBuf;

use common::{file_repos, repos, repos_on, sample, Repos};
use schematic_vault_lib::db::{
    CategoryRepository, Db, FieldKind, FilterDefinition, Sort, FieldRepository, FieldValue, ItemRate, NewField, SchematicEdit,
    SchematicRepository,
};
use schematic_vault_lib::import::import_paths;
use schematic_vault_lib::library::FileStore;
use serde_json::json;
use uuid::Uuid;

fn search(r: &Repos, q: &str) -> Vec<String> {
    let filter = FilterDefinition { search: q.into(), ..FilterDefinition::default() };
    let mut names: Vec<String> =
        r.schematics.query(&filter, &Sort::default(), &[]).unwrap().items.into_iter().map(|s| s.name).collect();
    names.sort();
    names
}

fn named(r: &Repos, name: &str) -> Uuid {
    r.schematics.insert_imported(&sample(name)).unwrap()
}

fn rename(r: &Repos, id: Uuid, name: &str) {
    let d = r.schematics.get(id).unwrap().unwrap();
    let e = SchematicEdit {
        name: name.into(),
        category_id: d.category_id,
        description: d.description,
        author: d.author,
        source_url: d.source_url,
        notes: d.notes,
        favorite: d.favorite,
    };
    r.schematics.update(id, &e).unwrap();
}

#[test]
fn finds_chinese_substring() {
    let r = repos();
    let data = tempfile::tempdir().unwrap();
    let store = FileStore::new(data.path().to_path_buf());
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
    let report = import_paths(&[fixtures], &r.schematics, &store, &mut |_| {});
    assert_eq!(report.imported.len(), 8);
    assert_eq!(search(&r, "岩浆"), ["72k岩浆机v2"]);
}

#[test]
fn case_insensitive_across_scripts() {
    let r = repos();
    named(&r, "Éclair Farm");
    named(&r, "Other");
    assert_eq!(search(&r, "ÉCLAIR"), ["Éclair Farm"]);
    assert_eq!(search(&r, "éclair farm"), ["Éclair Farm"]);
}

#[test]
fn multi_word_and() {
    let r = repos();
    named(&r, "Iron farm");
    named(&r, "Iron golem trap");
    named(&r, "Gold farm");
    assert_eq!(search(&r, "farm iron"), ["Iron farm"]);
}

#[test]
fn edits_are_searchable() {
    let r = repos();
    let id = named(&r, "Something");
    rename(&r, id, "Witch hut");
    assert_eq!(search(&r, "witch"), ["Witch hut"]);
    // The original filename ("Something.litematic") stays searchable after a rename.
    assert_eq!(search(&r, "something"), ["Witch hut"]);
}

#[test]
fn matches_tag_label_text_field_and_output_item() {
    let r = repos();
    let farm = r.categories.list().unwrap().into_iter().find(|c| c.name == "Farm").unwrap().id;
    let fields = r.fields.list_for(Some(farm)).unwrap();
    let outputs = fields.iter().find(|f| f.name == "Output items").unwrap().id;
    let afk = fields.iter().find(|f| f.name == "AFK requirements").unwrap().id;
    let biome = r
        .fields
        .create(&NewField { category_id: Some(farm), name: "Biome".into(), kind: FieldKind::Tags, config: json!({}) })
        .unwrap();
    let badlands = r.fields.add_option(biome.id, "Badlands", None, None).unwrap();

    let a = named(&r, "A");
    let b = named(&r, "B");
    let c = named(&r, "C");
    let items = vec![ItemRate { item_id: "minecraft:iron_ingot".into(), rate: Some(1.0) }];
    r.schematics.set_field_value(a, outputs, Some(&FieldValue::ItemsWithRates(items))).unwrap();
    r.schematics.set_field_value(b, biome.id, Some(&FieldValue::Tags(vec![badlands.id]))).unwrap();
    r.schematics.set_field_value(c, afk, Some(&FieldValue::Text("Stand on the ledge".into()))).unwrap();

    assert_eq!(search(&r, "iron"), ["A"]);
    assert_eq!(search(&r, "iron ingot"), ["A"]);
    assert_eq!(search(&r, "badlands"), ["B"]);
    assert_eq!(search(&r, "ledge"), ["C"]);
}

#[test]
fn renaming_or_deleting_a_tag_updates_hits() {
    let r = repos();
    let f = r
        .fields
        .create(&NewField { category_id: None, name: "Biome".into(), kind: FieldKind::Tags, config: json!({}) })
        .unwrap();
    let opt = r.fields.add_option(f.id, "Plains", None, None).unwrap();
    let id = named(&r, "A");
    r.schematics.set_field_value(id, f.id, Some(&FieldValue::Tags(vec![opt.id]))).unwrap();
    r.fields.update_option(opt.id, "Meadow", None, None).unwrap();
    assert!(search(&r, "plains").is_empty());
    assert_eq!(search(&r, "meadow"), ["A"]);
    r.fields.delete_option(opt.id).unwrap();
    assert!(search(&r, "meadow").is_empty());
}

#[test]
fn percent_and_underscore_are_literal() {
    let r = repos();
    named(&r, "100% efficient");
    named(&r, "1000 blocks");
    named(&r, "a_b");
    named(&r, "axb");
    assert_eq!(search(&r, "100%"), ["100% efficient"]);
    assert_eq!(search(&r, "a_b"), ["a_b"]);
}

#[test]
fn blank_query_matches_everything() {
    let r = repos();
    named(&r, "A");
    named(&r, "B");
    assert_eq!(search(&r, "   "), ["A", "B"]);
}

#[test]
fn deleted_schematics_are_not_found() {
    let r = repos();
    let id = named(&r, "Gone");
    r.schematics.soft_delete(id).unwrap();
    assert!(search(&r, "gone").is_empty());
}

#[test]
fn backfill_indexes_rows_without_doc() {
    let (r, dir) = file_repos();
    named(&r, "Old row");
    drop(r);
    // Simulate a library from before search existed.
    let conn = rusqlite::Connection::open(dir.path().join("vault.db")).unwrap();
    conn.execute("DELETE FROM search_text", []).unwrap();
    drop(conn);
    let r = repos_on(Db::open(&dir.path().join("vault.db")).unwrap());
    assert_eq!(search(&r, "old"), ["Old row"]);
}
