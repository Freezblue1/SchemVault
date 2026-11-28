mod common;

use common::repos;
use schematic_vault_lib::db::{CategoryRepository, Db, FieldKind, FieldRepository, NewField};
use serde_json::json;
use uuid::Uuid;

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

fn category_id(r: &common::Repos, name: &str) -> Uuid {
    r.categories.list().unwrap().into_iter().find(|c| c.name == name).unwrap().id
}

fn new_field(category: Option<Uuid>, name: &str, kind: FieldKind) -> NewField {
    NewField { category_id: category, name: name.into(), kind, config: json!({}) }
}

#[test]
fn list_for_category_includes_all_category_fields_last() {
    let r = repos();
    let farm = category_id(&r, "Farm");
    r.fields.create(&new_field(None, "Tested", FieldKind::Boolean)).unwrap();
    let names: Vec<_> = r.fields.list_for(Some(farm)).unwrap().into_iter().map(|f| f.name).collect();
    assert_eq!(names.first().unwrap(), "Output items");
    assert_eq!(names.last().unwrap(), "Tested");
    let global: Vec<_> = r.fields.list_for(None).unwrap().into_iter().map(|f| f.name).collect();
    assert_eq!(global, ["Tested"]);
}

#[test]
fn seeded_field_has_kind_config_and_options() {
    let r = repos();
    let fields = r.fields.list_for(Some(category_id(&r, "Building"))).unwrap();
    assert_eq!(fields[0].kind, FieldKind::Tags);
    let labels: Vec<_> = fields[0].options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(labels, ["medieval", "modern", "japanese", "fantasy", "rustic"]);
    let farm = r.fields.list_for(Some(category_id(&r, "Farm"))).unwrap();
    let difficulty = farm.iter().find(|f| f.name == "Difficulty").unwrap();
    assert_eq!(difficulty.kind, FieldKind::Number);
    assert_eq!(difficulty.config, json!({"min": 1, "max": 5, "step": 1}));
}

#[test]
fn create_field_appends_and_get_finds_it() {
    let r = repos();
    let farm = category_id(&r, "Farm");
    let f = r.fields.create(&new_field(Some(farm), "Biome", FieldKind::Tags)).unwrap();
    assert_eq!(r.fields.list_for(Some(farm)).unwrap().last().unwrap().id, f.id);
    assert_eq!(r.fields.get(f.id).unwrap().unwrap().name, "Biome");
}

#[test]
fn rename_config_reorder_and_delete_field() {
    let r = repos();
    let farm = category_id(&r, "Farm");
    let mut ids: Vec<_> = r.fields.list_for(Some(farm)).unwrap().into_iter().map(|f| f.id).collect();
    r.fields.rename(ids[0], "Outputs").unwrap();
    r.fields.update_config(ids[0], json!({"note": 1})).unwrap();
    ids.swap(0, 1);
    r.fields.reorder(&ids).unwrap();
    let after = r.fields.list_for(Some(farm)).unwrap();
    assert_eq!(after[0].name, "Supported versions");
    assert_eq!(after[1].name, "Outputs");
    assert_eq!(after[1].config, json!({"note": 1}));
    r.fields.delete(after[1].id).unwrap();
    assert!(r.fields.list_for(Some(farm)).unwrap().iter().all(|f| f.id != after[1].id));
    assert!(r.fields.get(after[1].id).unwrap().is_none());
}

#[test]
fn add_option_reuses_case_insensitive_match() {
    let r = repos();
    let f = r.fields.create(&new_field(Some(category_id(&r, "Farm")), "Biome", FieldKind::Tags)).unwrap();
    let a = r.fields.add_option(f.id, "Plains", None, None).unwrap();
    let b = r.fields.add_option(f.id, "  plains ", None, None).unwrap();
    let c = r.fields.add_option(f.id, "ÉTÉ", None, None).unwrap();
    let d = r.fields.add_option(f.id, "été", None, None).unwrap();
    assert_eq!(a.id, b.id);
    assert_eq!(c.id, d.id);
    assert_eq!(r.fields.get(f.id).unwrap().unwrap().options.len(), 2);
}

#[test]
fn option_update_reorder_and_delete() {
    let r = repos();
    let f = r.fields.create(&new_field(Some(category_id(&r, "Farm")), "Biome", FieldKind::Tags)).unwrap();
    let a = r.fields.add_option(f.id, "plains", None, None).unwrap();
    let b = r.fields.add_option(f.id, "desert", Some("#c9a227"), Some("minecraft:sand")).unwrap();
    r.fields.update_option(a.id, "Plains", Some("#5b8c3a"), None).unwrap();
    r.fields.reorder_options(f.id, &[b.id, a.id]).unwrap();
    let opts = r.fields.get(f.id).unwrap().unwrap().options;
    assert_eq!(opts[0].label, "desert");
    assert_eq!(opts[0].icon_item.as_deref(), Some("minecraft:sand"));
    assert_eq!(opts[1].label, "Plains");
    assert_eq!(opts[1].color.as_deref(), Some("#5b8c3a"));
    r.fields.delete_option(b.id).unwrap();
    assert_eq!(r.fields.get(f.id).unwrap().unwrap().options.len(), 1);
}
