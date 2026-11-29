mod common;

use std::path::PathBuf;
use std::time::Instant;

use common::{repos, sample, Repos};
use schematic_vault_lib::db::{
    Builtins, CategoryFilter, CategoryRepository, Condition, Field, FieldKind, FieldRepository, FieldValue,
    FieldValueEntry,
    FilterDefinition, ItemRate, NewField, Range, SchematicEdit, SchematicRepository, Sort, SortKey,
};
use schematic_vault_lib::import::import_paths;
use schematic_vault_lib::library::FileStore;
use serde_json::json;
use uuid::Uuid;

fn category_id(r: &Repos, name: &str) -> Uuid {
    r.categories.list().unwrap().into_iter().find(|c| c.name == name).unwrap().id
}

fn field(r: &Repos, category: &str, name: &str) -> Field {
    r.fields.list_for(Some(category_id(r, category))).unwrap().into_iter().find(|f| f.name == name).unwrap()
}

fn new_field(r: &Repos, category: Option<&str>, name: &str, kind: FieldKind) -> Field {
    let category_id = category.map(|c| category_id(r, c));
    r.fields.create(&NewField { category_id, name: name.into(), kind, config: json!({}) }).unwrap()
}

/// Inserts a schematic in `category` (or none) and returns its id.
fn add(r: &Repos, name: &str, category: Option<&str>) -> Uuid {
    let id = r.schematics.insert_imported(&sample(name)).unwrap();
    if let Some(c) = category {
        set_category(r, id, Some(category_id(r, c)));
    }
    id
}

fn set_category(r: &Repos, id: Uuid, category: Option<Uuid>) {
    let d = r.schematics.get(id).unwrap().unwrap();
    let e = SchematicEdit {
        name: d.name,
        category_id: category,
        description: d.description,
        author: d.author,
        source_url: d.source_url,
        notes: d.notes,
        favorite: d.favorite,
    };
    r.schematics.update(id, &e).unwrap();
}

fn set(r: &Repos, id: Uuid, field: Uuid, v: FieldValue) {
    r.schematics.set_field_value(id, field, Some(&v)).unwrap();
}

fn names(r: &Repos, f: &FilterDefinition) -> Vec<String> {
    let mut n: Vec<String> = r.schematics.query(f, &Sort::default(), &[]).unwrap().items.into_iter().map(|s| s.name).collect();
    n.sort();
    n
}

fn sorted_names(r: &Repos, f: &FilterDefinition, sort: Sort) -> Vec<String> {
    r.schematics.query(f, &sort, &[]).unwrap().items.into_iter().map(|s| s.name).collect()
}

fn with(conditions: Vec<Condition>) -> FilterDefinition {
    FilterDefinition { conditions, ..FilterDefinition::default() }
}

fn cond(field: Uuid) -> Condition {
    Condition { field_id: field, ..Condition::default() }
}

fn range(min: Option<f64>, max: Option<f64>) -> Range {
    Range { min, max }
}

#[test]
fn default_filter_returns_everything_with_category_names() {
    let r = repos();
    add(&r, "A", Some("Farm"));
    add(&r, "B", None);
    let items = r.schematics.query(&FilterDefinition::default(), &Sort::default(), &[]).unwrap().items;
    assert_eq!(items.len(), 2);
    let a = items.iter().find(|s| s.name == "A").unwrap();
    assert_eq!(a.category_name.as_deref(), Some("Farm"));
    assert_eq!(a.category_id, Some(category_id(&r, "Farm")));
}

#[test]
fn category_filter_all_none_id() {
    let r = repos();
    add(&r, "A", Some("Farm"));
    add(&r, "B", Some("Building"));
    add(&r, "C", None);
    let mut f = FilterDefinition::default();
    assert_eq!(names(&r, &f), ["A", "B", "C"]);
    f.category = CategoryFilter::None;
    assert_eq!(names(&r, &f), ["C"]);
    f.category = CategoryFilter::Id(category_id(&r, "Farm"));
    assert_eq!(names(&r, &f), ["A"]);
}

#[test]
fn category_filter_json_shapes() {
    let all: FilterDefinition = serde_json::from_value(json!({"category": null})).unwrap();
    assert_eq!(all.category, CategoryFilter::All);
    let none: FilterDefinition = serde_json::from_value(json!({"category": "none"})).unwrap();
    assert_eq!(none.category, CategoryFilter::None);
    let id = Uuid::new_v4();
    let one: FilterDefinition = serde_json::from_value(json!({"category": id.to_string()})).unwrap();
    assert_eq!(one.category, CategoryFilter::Id(id));
    assert_eq!(serde_json::to_value(&one).unwrap()["category"], json!(id.to_string()));
    let empty: FilterDefinition = serde_json::from_value(json!({})).unwrap();
    assert_eq!(empty, FilterDefinition::default());
}

#[test]
fn search_is_part_of_the_filter() {
    let r = repos();
    add(&r, "Iron farm", Some("Farm"));
    add(&r, "Iron golem", Some("Building"));
    let f = FilterDefinition {
        search: "iron".into(),
        category: CategoryFilter::Id(category_id(&r, "Farm")),
        ..FilterDefinition::default()
    };
    assert_eq!(names(&r, &f), ["Iron farm"]);
}

#[test]
fn text_contains() {
    let r = repos();
    let afk = field(&r, "Farm", "AFK requirements").id;
    let a = add(&r, "A", Some("Farm"));
    let b = add(&r, "B", Some("Farm"));
    set(&r, a, afk, FieldValue::Text("Stand on the 50% ledge".into()));
    set(&r, b, afk, FieldValue::Text("anywhere".into()));
    let mut c = cond(afk);
    c.text = Some("LEDGE".into());
    assert_eq!(names(&r, &with(vec![c.clone()])), ["A"]);
    c.text = Some("50%".into());
    assert_eq!(names(&r, &with(vec![c])), ["A"]);
}

#[test]
fn number_range_inclusive() {
    let r = repos();
    let diff = field(&r, "Farm", "Difficulty").id;
    for (name, d) in [("A", 1.0), ("B", 3.0), ("C", 5.0)] {
        let id = add(&r, name, Some("Farm"));
        set(&r, id, diff, FieldValue::Number(d));
    }
    add(&r, "Empty", Some("Farm"));
    let mut c = cond(diff);
    c.range = Some(range(Some(3.0), Some(5.0)));
    assert_eq!(names(&r, &with(vec![c.clone()])), ["B", "C"]);
    c.range = Some(range(None, Some(1.0)));
    assert_eq!(names(&r, &with(vec![c])), ["A"]);
}

#[test]
fn number_min_gt_max_is_swapped() {
    let r = repos();
    let diff = field(&r, "Farm", "Difficulty").id;
    let id = add(&r, "A", Some("Farm"));
    set(&r, id, diff, FieldValue::Number(3.0));
    let mut c = cond(diff);
    c.range = Some(range(Some(5.0), Some(2.0)));
    assert_eq!(names(&r, &with(vec![c])), ["A"]);
}

#[test]
fn number_range_field_overlaps() {
    let r = repos();
    let layers = new_field(&r, Some("Farm"), "Layers", FieldKind::NumberRange).id;
    let a = add(&r, "A", Some("Farm"));
    let b = add(&r, "B", Some("Farm"));
    set(&r, a, layers, FieldValue::NumberRange { min: 1.0, max: 4.0 });
    set(&r, b, layers, FieldValue::NumberRange { min: 6.0, max: 9.0 });
    let mut c = cond(layers);
    c.range = Some(range(Some(3.0), Some(5.0)));
    assert_eq!(names(&r, &with(vec![c.clone()])), ["A"]);
    c.range = Some(range(Some(4.0), Some(6.0)));
    assert_eq!(names(&r, &with(vec![c])), ["A", "B"]);
}

#[test]
fn boolean_yes_no() {
    let r = repos();
    let carpet = field(&r, "Farm", "Carpet required").id;
    let a = add(&r, "A", Some("Farm"));
    let b = add(&r, "B", Some("Farm"));
    add(&r, "Unset", Some("Farm"));
    set(&r, a, carpet, FieldValue::Boolean(true));
    set(&r, b, carpet, FieldValue::Boolean(false));
    let mut c = cond(carpet);
    c.boolean = Some(true);
    assert_eq!(names(&r, &with(vec![c.clone()])), ["A"]);
    c.boolean = Some(false);
    assert_eq!(names(&r, &with(vec![c])), ["B"]);
}

#[test]
fn single_choice_any_of() {
    let r = repos();
    let size = field(&r, "Building", "Size");
    let (small, medium, large) = (size.options[0].id, size.options[1].id, size.options[2].id);
    for (name, o) in [("S", small), ("M", medium), ("L", large)] {
        let id = add(&r, name, Some("Building"));
        set(&r, id, size.id, FieldValue::SingleChoice(o));
    }
    let mut c = cond(size.id);
    c.options = vec![small, large];
    assert_eq!(names(&r, &with(vec![c])), ["L", "S"]);
}

#[test]
fn tags_or_within_and_across() {
    let r = repos();
    let biome = new_field(&r, Some("Farm"), "Biome", FieldKind::Tags);
    let plains = r.fields.add_option(biome.id, "plains", None, None).unwrap().id;
    let forest = r.fields.add_option(biome.id, "forest", None, None).unwrap().id;
    let desert = r.fields.add_option(biome.id, "desert", None, None).unwrap().id;
    let carpet = field(&r, "Farm", "Carpet required").id;
    for (name, tags, needs_carpet) in [
        ("A", vec![plains], false),
        ("B", vec![forest, desert], false),
        ("C", vec![plains], true),
        ("D", vec![desert], false),
    ] {
        let id = add(&r, name, Some("Farm"));
        set(&r, id, biome.id, FieldValue::Tags(tags));
        set(&r, id, carpet, FieldValue::Boolean(needs_carpet));
    }
    let mut tags = cond(biome.id);
    tags.options = vec![plains, forest];
    assert_eq!(names(&r, &with(vec![tags.clone()])), ["A", "B", "C"]);
    let mut no_carpet = cond(carpet);
    no_carpet.boolean = Some(false);
    assert_eq!(names(&r, &with(vec![tags, no_carpet])), ["A", "B"]);
}

#[test]
fn items_any_with_min_rate() {
    let r = repos();
    let outputs = field(&r, "Farm", "Output items").id;
    let item = |id: &str, rate: Option<f64>| ItemRate { item_id: id.into(), rate };
    let a = add(&r, "Iron", Some("Farm"));
    let b = add(&r, "Slow iron", Some("Farm"));
    let c = add(&r, "Gold", Some("Farm"));
    set(&r, a, outputs, FieldValue::ItemsWithRates(vec![item("minecraft:iron_ingot", Some(12000.0)), item("minecraft:poppy", Some(800.0))]));
    set(&r, b, outputs, FieldValue::ItemsWithRates(vec![item("minecraft:iron_ingot", Some(900.0))]));
    set(&r, c, outputs, FieldValue::ItemsWithRates(vec![item("minecraft:gold_ingot", None)]));
    let mut cnd = cond(outputs);
    cnd.items = vec!["minecraft:iron_ingot".into()];
    assert_eq!(names(&r, &with(vec![cnd.clone()])), ["Iron", "Slow iron"]);
    cnd.min_rate = Some(1000.0);
    assert_eq!(names(&r, &with(vec![cnd.clone()])), ["Iron"]);
    // The rate applies to the picked item, not to any output.
    cnd.items = vec!["minecraft:poppy".into()];
    assert!(names(&r, &with(vec![cnd])).is_empty());
}

#[test]
fn builtin_size_and_block_count_ranges() {
    let r = repos();
    let mut small = sample("Small");
    small.size = [5, 5, 5];
    small.block_count = 50;
    let mut big = sample("Big");
    big.size = [100, 60, 100];
    big.block_count = 90000;
    r.schematics.insert_imported(&small).unwrap();
    r.schematics.insert_imported(&big).unwrap();
    let mut f = FilterDefinition::default();
    f.builtins.size_x = range(Some(50.0), None);
    assert_eq!(names(&r, &f), ["Big"]);
    f.builtins = Builtins { block_count: range(None, Some(100.0)), ..Builtins::default() };
    assert_eq!(names(&r, &f), ["Small"]);
}

#[test]
fn favorite_only() {
    let r = repos();
    let a = add(&r, "A", None);
    add(&r, "B", None);
    r.schematics.set_favorite(a, true).unwrap();
    let mut f = FilterDefinition::default();
    f.builtins.favorite = Some(true);
    assert_eq!(names(&r, &f), ["A"]);
}

#[test]
fn compatible_inside_outside_open_end_line_end() {
    let r = repos();
    let versions = field(&r, "Farm", "Supported versions").id;
    let range_value = |from: &str, to: Option<&str>| FieldValue::VersionRange { from: from.into(), to: to.map(String::from) };
    let a = add(&r, "1.17 to 1.20.4", Some("Farm"));
    let b = add(&r, "1.20 and newer", Some("Farm"));
    let c = add(&r, "1.18 to 1.21.x", Some("Farm"));
    set(&r, a, versions, range_value("1.17", Some("1.20.4")));
    set(&r, b, versions, range_value("1.20", None));
    set(&r, c, versions, range_value("1.18", Some("1.21.x")));
    let at = |v: &str| FilterDefinition { compatible_with: Some(v.into()), ..FilterDefinition::default() };
    assert_eq!(names(&r, &at("1.19.2")), ["1.17 to 1.20.4", "1.18 to 1.21.x"]);
    assert_eq!(names(&r, &at("1.21.11")), ["1.18 to 1.21.x", "1.20 and newer"]);
    assert_eq!(names(&r, &at("26.2")), ["1.20 and newer"]);
    assert_eq!(names(&r, &at("1.16.5")), Vec::<String>::new());
}

#[test]
fn compatible_falls_back_to_made_in() {
    let r = repos();
    let mut old = sample("Made in 1.17");
    old.mc_data_version = 2724;
    let mut unknown = sample("Unknown version");
    unknown.mc_data_version = 0;
    let old = r.schematics.insert_imported(&old).unwrap();
    r.schematics.insert_imported(&unknown).unwrap();
    // A farm with the version field left empty also falls back.
    set_category(&r, old, Some(category_id(&r, "Farm")));
    let at = |v: &str| FilterDefinition { compatible_with: Some(v.into()), ..FilterDefinition::default() };
    assert_eq!(names(&r, &at("1.20")), ["Made in 1.17", "Unknown version"]);
    assert_eq!(names(&r, &at("1.16")), ["Unknown version"]);
}

#[test]
fn deleted_field_condition_dropped_and_reported() {
    let r = repos();
    let diff = field(&r, "Farm", "Difficulty").id;
    add(&r, "A", Some("Farm"));
    r.fields.delete(diff).unwrap();
    let mut c = cond(diff);
    c.range = Some(range(Some(4.0), None));
    let result = r.schematics.query(&with(vec![c]), &Sort::default(), &[]).unwrap();
    assert_eq!(result.items.len(), 1);
    assert_eq!(result.dropped_conditions, vec![diff]);
}

#[test]
fn deleted_option_dropped() {
    let r = repos();
    let size = field(&r, "Building", "Size");
    let id = add(&r, "A", Some("Building"));
    set(&r, id, size.id, FieldValue::SingleChoice(size.options[0].id));
    add(&r, "B", Some("Building"));
    r.fields.delete_option(size.options[1].id).unwrap();
    let mut c = cond(size.id);
    c.options = vec![size.options[1].id];
    let result = r.schematics.query(&with(vec![c.clone()]), &Sort::default(), &[]).unwrap();
    assert_eq!(result.items.len(), 2);
    assert_eq!(result.dropped_conditions, vec![size.id]);
    // A mix of live and deleted options keeps the live ones.
    c.options = vec![size.options[0].id, size.options[1].id];
    let result = r.schematics.query(&with(vec![c]), &Sort::default(), &[]).unwrap();
    assert_eq!(result.items.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["A"]);
    assert!(result.dropped_conditions.is_empty());
}

#[test]
fn all_category_field_condition_with_all_selected() {
    let r = repos();
    let tested = new_field(&r, None, "Tested", FieldKind::Boolean).id;
    let a = add(&r, "Farm A", Some("Farm"));
    let b = add(&r, "Build B", Some("Building"));
    add(&r, "Loose C", None);
    add(&r, "Farm D", Some("Farm"));
    set(&r, a, tested, FieldValue::Boolean(true));
    set(&r, b, tested, FieldValue::Boolean(true));
    let mut c = cond(tested);
    c.boolean = Some(true);
    assert_eq!(names(&r, &with(vec![c])), ["Build B", "Farm A"]);
}

#[test]
fn empty_condition_is_ignored() {
    let r = repos();
    add(&r, "A", Some("Farm"));
    let diff = field(&r, "Farm", "Difficulty").id;
    let result = r.schematics.query(&with(vec![cond(diff)]), &Sort::default(), &[]).unwrap();
    assert_eq!(result.items.len(), 1);
    assert!(result.dropped_conditions.is_empty());
}

#[test]
fn ids_restricts_results() {
    let r = repos();
    let a = add(&r, "A", None);
    add(&r, "B", None);
    let f = FilterDefinition { ids: Some(vec![a]), ..FilterDefinition::default() };
    assert_eq!(names(&r, &f), ["A"]);
    let none = FilterDefinition { ids: Some(vec![]), ..FilterDefinition::default() };
    assert!(names(&r, &none).is_empty());
}

#[test]
fn sort_by_builtins() {
    let r = repos();
    let mut a = sample("b-small");
    a.block_count = 10;
    let mut b = sample("A-big");
    b.block_count = 1000;
    r.schematics.insert_imported(&a).unwrap();
    r.schematics.insert_imported(&b).unwrap();
    let f = FilterDefinition::default();
    assert_eq!(sorted_names(&r, &f, Sort { key: SortKey::Name, desc: false }), ["A-big", "b-small"]);
    assert_eq!(sorted_names(&r, &f, Sort { key: SortKey::BlockCount, desc: true }), ["A-big", "b-small"]);
    assert_eq!(sorted_names(&r, &f, Sort { key: SortKey::BlockCount, desc: false }), ["b-small", "A-big"]);
}

#[test]
fn sort_by_field_number_empty_last_both_directions() {
    let r = repos();
    let diff = field(&r, "Farm", "Difficulty").id;
    for (name, d) in [("Two", Some(2.0)), ("None", None), ("Five", Some(5.0))] {
        let id = add(&r, name, Some("Farm"));
        if let Some(d) = d {
            set(&r, id, diff, FieldValue::Number(d));
        }
    }
    let f = FilterDefinition::default();
    assert_eq!(sorted_names(&r, &f, Sort { key: SortKey::Field(diff), desc: false }), ["Two", "Five", "None"]);
    assert_eq!(sorted_names(&r, &f, Sort { key: SortKey::Field(diff), desc: true }), ["Five", "Two", "None"]);
}

#[test]
fn sort_items_by_highest_rate() {
    let r = repos();
    let outputs = field(&r, "Farm", "Output items").id;
    let item = |id: &str, rate: f64| ItemRate { item_id: id.into(), rate: Some(rate) };
    let a = add(&r, "Low", Some("Farm"));
    let b = add(&r, "High", Some("Farm"));
    set(&r, a, outputs, FieldValue::ItemsWithRates(vec![item("minecraft:a", 10.0), item("minecraft:b", 20.0)]));
    set(&r, b, outputs, FieldValue::ItemsWithRates(vec![item("minecraft:c", 15.0), item("minecraft:d", 500.0)]));
    let f = FilterDefinition::default();
    assert_eq!(sorted_names(&r, &f, Sort { key: SortKey::Field(outputs), desc: true }), ["High", "Low"]);
}

#[test]
fn sort_tags_by_first_label() {
    let r = repos();
    let style = field(&r, "Building", "Style");
    let label = |l: &str| style.options.iter().find(|o| o.label == l).unwrap().id;
    let a = add(&r, "Modern only", Some("Building"));
    let b = add(&r, "Fantasy and rustic", Some("Building"));
    set(&r, a, style.id, FieldValue::Tags(vec![label("modern")]));
    set(&r, b, style.id, FieldValue::Tags(vec![label("rustic"), label("fantasy")]));
    let f = FilterDefinition::default();
    assert_eq!(sorted_names(&r, &f, Sort { key: SortKey::Field(style.id), desc: false }), ["Fantasy and rustic", "Modern only"]);
}

#[test]
fn sort_json_shapes() {
    let s: Sort = serde_json::from_value(json!({"key": "blockCount", "desc": true})).unwrap();
    assert_eq!(s, Sort { key: SortKey::BlockCount, desc: true });
    let id = Uuid::new_v4();
    let f: Sort = serde_json::from_value(json!({"key": {"field": id.to_string()}, "desc": false})).unwrap();
    assert_eq!(f.key, SortKey::Field(id));
}

#[test]
fn done_line_tag_group_filter() {
    let r = repos();
    let data = tempfile::tempdir().unwrap();
    let store = FileStore::new(data.path().to_path_buf());
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
    let report = import_paths(&[fixtures], &r.schematics, &store, &mut |_| {});
    assert_eq!(report.imported.len(), 8);

    let biome = new_field(&r, Some("Farm"), "Biome", FieldKind::Tags);
    let plains = r.fields.add_option(biome.id, "plains", None, None).unwrap().id;
    let desert = r.fields.add_option(biome.id, "desert", None, None).unwrap().id;
    let farm = category_id(&r, "Farm");
    let all = r.schematics.query(&FilterDefinition::default(), &Sort { key: SortKey::Name, desc: false }, &[]).unwrap().items;
    for s in &all {
        set_category(&r, s.id, Some(farm));
    }
    set(&r, all[0].id, biome.id, FieldValue::Tags(vec![plains]));
    set(&r, all[3].id, biome.id, FieldValue::Tags(vec![plains, desert]));
    set(&r, all[5].id, biome.id, FieldValue::Tags(vec![desert]));

    let mut c = cond(biome.id);
    c.options = vec![plains];
    let f = FilterDefinition { category: CategoryFilter::Id(farm), conditions: vec![c], ..FilterDefinition::default() };
    let mut got: Vec<Uuid> = r.schematics.query(&f, &Sort::default(), &[]).unwrap().items.into_iter().map(|s| s.id).collect();
    got.sort();
    let mut want = vec![all[0].id, all[3].id];
    want.sort();
    assert_eq!(got, want);
}

/// 5,000 schematics; every tenth is a farm with a difficulty and a carpet value.
fn five_thousand(r: &Repos) -> (Uuid, Uuid) {
    let diff = field(r, "Farm", "Difficulty").id;
    let carpet = field(r, "Farm", "Carpet required").id;
    let farm = category_id(r, "Farm");
    for i in 0..5000 {
        let id = r.schematics.insert_imported(&sample(&format!("Farm number {i}"))).unwrap();
        if i % 10 == 0 {
            set_category(r, id, Some(farm));
            set(r, id, diff, FieldValue::Number((i / 10 % 5 + 1) as f64));
            set(r, id, carpet, FieldValue::Boolean(i % 20 == 0));
        }
    }
    (diff, carpet)
}

#[test]
fn five_thousand_rows_query_under_one_second() {
    let r = repos();
    let (diff, carpet) = five_thousand(&r);
    let mut d = cond(diff);
    d.range = Some(range(Some(2.0), Some(4.0)));
    let mut c = cond(carpet);
    c.boolean = Some(false);
    let f = FilterDefinition { search: "number".into(), conditions: vec![d, c], ..FilterDefinition::default() };
    let start = Instant::now();
    let result = r.schematics.query(&f, &Sort { key: SortKey::Field(diff), desc: false }, &[]).unwrap();
    let elapsed = start.elapsed();
    assert!(!result.items.is_empty());
    eprintln!("query took {elapsed:?}"); assert!(elapsed.as_secs_f64() < 1.0, "query took {elapsed:?}");
}

#[test]
fn five_thousand_rows_with_two_included_fields_under_one_second() {
    let r = repos();
    let (diff, carpet) = five_thousand(&r);
    let start = Instant::now();
    let result = r.schematics.query(&FilterDefinition::default(), &Sort::default(), &[diff, carpet]).unwrap();
    let elapsed = start.elapsed();
    eprintln!("query took {elapsed:?}");
    assert_eq!(result.items.len(), 5000);
    assert_eq!(result.items.iter().filter(|s| s.field_values.len() == 2).count(), 500);
    assert!(elapsed.as_secs_f64() < 1.0, "query took {elapsed:?}");
}

#[test]
fn query_includes_requested_field_values() {
    let r = repos();
    let diff = field(&r, "Farm", "Difficulty").id;
    let carpet = field(&r, "Farm", "Carpet required").id;
    let a = add(&r, "A", Some("Farm"));
    add(&r, "B", Some("Farm"));
    set(&r, a, diff, FieldValue::Number(3.0));
    set(&r, a, carpet, FieldValue::Boolean(true));
    let by_name = Sort { key: SortKey::Name, desc: false };
    let items = r.schematics.query(&FilterDefinition::default(), &by_name, &[carpet, diff]).unwrap().items;
    // In the fields' own order, whatever order they were asked for in.
    assert_eq!(
        items[0].field_values,
        vec![
            FieldValueEntry { field_id: diff, value: FieldValue::Number(3.0) },
            FieldValueEntry { field_id: carpet, value: FieldValue::Boolean(true) },
        ]
    );
    assert!(items[1].field_values.is_empty());
    // Only the requested fields come back.
    let items = r.schematics.query(&FilterDefinition::default(), &by_name, &[diff]).unwrap().items;
    assert_eq!(items[0].field_values, vec![FieldValueEntry { field_id: diff, value: FieldValue::Number(3.0) }]);
}

#[test]
fn query_skips_deleted_included_field() {
    let r = repos();
    let diff = field(&r, "Farm", "Difficulty").id;
    let a = add(&r, "A", Some("Farm"));
    set(&r, a, diff, FieldValue::Number(3.0));
    r.fields.delete(diff).unwrap();
    let items = r.schematics.query(&FilterDefinition::default(), &Sort::default(), &[diff, Uuid::new_v4()]).unwrap().items;
    assert_eq!(items.len(), 1);
    assert!(items[0].field_values.is_empty());
}

#[test]
fn query_without_include_has_no_values() {
    let r = repos();
    let diff = field(&r, "Farm", "Difficulty").id;
    let a = add(&r, "A", Some("Farm"));
    set(&r, a, diff, FieldValue::Number(3.0));
    let items = r.schematics.query(&FilterDefinition::default(), &Sort::default(), &[]).unwrap().items;
    assert!(items[0].field_values.is_empty());
}
