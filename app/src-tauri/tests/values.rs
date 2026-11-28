mod common;

use common::{count, file_repos, repos, sample, Repos};
use schematic_vault_lib::db::{
    CategoryRepository, Field, FieldKind, FieldRepository, FieldValue, ItemRate, NewField, SchematicEdit,
    SchematicRepository,
};
use serde_json::json;
use uuid::Uuid;

fn category_id(r: &Repos, name: &str) -> Uuid {
    r.categories.list().unwrap().into_iter().find(|c| c.name == name).unwrap().id
}

fn field(r: &Repos, category: &str, name: &str) -> Field {
    r.fields
        .list_for(Some(category_id(r, category)))
        .unwrap()
        .into_iter()
        .find(|f| f.name == name)
        .unwrap()
}

fn edit_for(r: &Repos, id: Uuid) -> SchematicEdit {
    let d = r.schematics.get(id).unwrap().unwrap();
    SchematicEdit {
        name: d.name,
        category_id: d.category_id,
        description: d.description,
        author: d.author,
        source_url: d.source_url,
        notes: d.notes,
        favorite: d.favorite,
    }
}

fn in_category(r: &Repos, name: &str, category: &str) -> Uuid {
    let id = r.schematics.insert_imported(&sample(name)).unwrap();
    let mut e = edit_for(r, id);
    e.category_id = Some(category_id(r, category));
    r.schematics.update(id, &e).unwrap();
    id
}

fn value_of(r: &Repos, id: Uuid, field: Uuid) -> Option<FieldValue> {
    r.schematics
        .get(id)
        .unwrap()
        .unwrap()
        .field_values
        .into_iter()
        .find(|v| v.field_id == field)
        .map(|v| v.value)
}

fn round_trip(r: &Repos, id: Uuid, field: Uuid, v: FieldValue) {
    r.schematics.set_field_value(id, field, Some(&v)).unwrap();
    assert_eq!(value_of(r, id, field), Some(v));
}

#[test]
fn update_edits_builtins() {
    let r = repos();
    let id = r.schematics.insert_imported(&sample("a")).unwrap();
    let e = SchematicEdit {
        name: "Gold farm".into(),
        category_id: Some(category_id(&r, "Farm")),
        description: "piglins".into(),
        author: "me".into(),
        source_url: "https://example.org".into(),
        notes: "needs looting".into(),
        favorite: true,
    };
    r.schematics.update(id, &e).unwrap();
    let d = r.schematics.get(id).unwrap().unwrap();
    assert_eq!(d.name, "Gold farm");
    assert_eq!(d.category_name.as_deref(), Some("Farm"));
    assert_eq!((d.description.as_str(), d.author.as_str(), d.notes.as_str()), ("piglins", "me", "needs looting"));
    assert_eq!(d.source_url, "https://example.org");
    assert!(d.favorite);
}

#[test]
fn blank_name_is_rejected() {
    let r = repos();
    let id = r.schematics.insert_imported(&sample("a")).unwrap();
    let mut e = edit_for(&r, id);
    e.name = "  ".into();
    assert!(r.schematics.update(id, &e).is_err());
}

#[test]
fn set_favorite_toggles() {
    let r = repos();
    let id = r.schematics.insert_imported(&sample("a")).unwrap();
    r.schematics.set_favorite(id, true).unwrap();
    assert!(r.schematics.get(id).unwrap().unwrap().favorite);
}

#[test]
fn text_number_boolean_round_trip() {
    let r = repos();
    let id = in_category(&r, "a", "Farm");
    round_trip(&r, id, field(&r, "Farm", "AFK requirements").id, FieldValue::Text("stand at the platform".into()));
    round_trip(&r, id, field(&r, "Farm", "Difficulty").id, FieldValue::Number(3.0));
    round_trip(&r, id, field(&r, "Farm", "Carpet required").id, FieldValue::Boolean(false));
}

#[test]
fn number_range_round_trip() {
    let r = repos();
    let id = in_category(&r, "a", "Farm");
    let f = r
        .fields
        .create(&NewField { category_id: None, name: "Layers".into(), kind: FieldKind::NumberRange, config: json!({}) })
        .unwrap();
    round_trip(&r, id, f.id, FieldValue::NumberRange { min: 2.0, max: 6.5 });
}

#[test]
fn single_choice_and_tags_round_trip() {
    let r = repos();
    let id = in_category(&r, "a", "Building");
    let size = field(&r, "Building", "Size");
    let style = field(&r, "Building", "Style");
    round_trip(&r, id, size.id, FieldValue::SingleChoice(size.options[1].id));
    round_trip(&r, id, style.id, FieldValue::Tags(vec![style.options[0].id, style.options[2].id]));
}

#[test]
fn items_with_rates_round_trip() {
    let r = repos();
    let id = in_category(&r, "a", "Farm");
    let f = field(&r, "Farm", "Output items");
    round_trip(
        &r,
        id,
        f.id,
        FieldValue::ItemsWithRates(vec![
            ItemRate { item_id: "minecraft:iron_ingot".into(), rate: Some(12000.0) },
            ItemRate { item_id: "minecraft:poppy".into(), rate: None },
        ]),
    );
    // Changing a rate keeps the item; dropping an item removes it.
    round_trip(
        &r,
        id,
        f.id,
        FieldValue::ItemsWithRates(vec![ItemRate { item_id: "minecraft:iron_ingot".into(), rate: Some(9000.0) }]),
    );
}

#[test]
fn version_range_round_trip() {
    let r = repos();
    let id = in_category(&r, "a", "Farm");
    let f = field(&r, "Farm", "Supported versions");
    round_trip(&r, id, f.id, FieldValue::VersionRange { from: "1.20".into(), to: Some("1.21.x".into()) });
    round_trip(&r, id, f.id, FieldValue::VersionRange { from: "1.17".into(), to: None });
}

#[test]
fn invalid_version_range_rejected() {
    let r = repos();
    let id = in_category(&r, "a", "Farm");
    let f = field(&r, "Farm", "Supported versions");
    let bad = FieldValue::VersionRange { from: "1.21".into(), to: Some("1.20".into()) };
    assert!(r.schematics.set_field_value(id, f.id, Some(&bad)).is_err());
}

#[test]
fn tags_removed_are_soft_deleted() {
    let (r, dir) = file_repos();
    let id = in_category(&r, "a", "Building");
    let style = field(&r, "Building", "Style");
    let (a, b) = (style.options[0].id, style.options[1].id);
    r.schematics.set_field_value(id, style.id, Some(&FieldValue::Tags(vec![a, b]))).unwrap();
    r.schematics.set_field_value(id, style.id, Some(&FieldValue::Tags(vec![b]))).unwrap();
    assert_eq!(value_of(&r, id, style.id), Some(FieldValue::Tags(vec![b])));
    assert_eq!(count(&dir, "SELECT COUNT(*) FROM field_values WHERE deleted_at IS NOT NULL"), 1);
}


#[test]
fn empty_text_and_none_clear() {
    let r = repos();
    let id = in_category(&r, "a", "Farm");
    let afk = field(&r, "Farm", "AFK requirements").id;
    let diff = field(&r, "Farm", "Difficulty").id;
    r.schematics.set_field_value(id, afk, Some(&FieldValue::Text("x".into()))).unwrap();
    r.schematics.set_field_value(id, afk, Some(&FieldValue::Text("   ".into()))).unwrap();
    r.schematics.set_field_value(id, diff, Some(&FieldValue::Number(2.0))).unwrap();
    r.schematics.set_field_value(id, diff, None).unwrap();
    assert_eq!(value_of(&r, id, afk), None);
    assert_eq!(value_of(&r, id, diff), None);
}

#[test]
fn kind_mismatch_is_rejected() {
    let r = repos();
    let id = in_category(&r, "a", "Farm");
    let diff = field(&r, "Farm", "Difficulty").id;
    assert!(r.schematics.set_field_value(id, diff, Some(&FieldValue::Text("hard".into()))).is_err());
}

#[test]
fn option_from_other_field_rejected() {
    let r = repos();
    let id = in_category(&r, "a", "Building");
    let size = field(&r, "Building", "Size");
    let style = field(&r, "Building", "Style");
    let wrong = FieldValue::SingleChoice(style.options[0].id);
    assert!(r.schematics.set_field_value(id, size.id, Some(&wrong)).is_err());
}

#[test]
fn category_change_hides_then_restores_values() {
    let r = repos();
    let id = in_category(&r, "a", "Farm");
    let diff = field(&r, "Farm", "Difficulty").id;
    r.schematics.set_field_value(id, diff, Some(&FieldValue::Number(3.0))).unwrap();
    let mut e = edit_for(&r, id);
    e.category_id = Some(category_id(&r, "Building"));
    r.schematics.update(id, &e).unwrap();
    assert_eq!(value_of(&r, id, diff), None);
    e.category_id = Some(category_id(&r, "Farm"));
    r.schematics.update(id, &e).unwrap();
    assert_eq!(value_of(&r, id, diff), Some(FieldValue::Number(3.0)));
}

#[test]
fn soft_delete_hides_values() {
    let (r, dir) = file_repos();
    let id = in_category(&r, "a", "Farm");
    let diff = field(&r, "Farm", "Difficulty").id;
    r.schematics.set_field_value(id, diff, Some(&FieldValue::Number(3.0))).unwrap();
    r.schematics.soft_delete(id).unwrap();
    assert!(r.schematics.get(id).unwrap().is_none());
    assert_eq!(count(&dir, "SELECT COUNT(*) FROM field_values WHERE deleted_at IS NULL"), 0);
}

#[test]
fn field_value_json_shape() {
    let v = FieldValue::NumberRange { min: 1.0, max: 2.0 };
    assert_eq!(serde_json::to_value(&v).unwrap(), json!({"kind": "number_range", "value": {"min": 1.0, "max": 2.0}}));
    let t: FieldValue = serde_json::from_value(json!({"kind": "text", "value": "hi"})).unwrap();
    assert_eq!(t, FieldValue::Text("hi".into()));
}
