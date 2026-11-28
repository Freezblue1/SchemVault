mod common;

use common::{repos, sample};
use schematic_vault_lib::db::{CategoryRepository, SchematicEdit, SchematicRepository};

#[test]
fn lists_seeded_categories_with_counts() {
    let r = repos();
    let cats = r.categories.list().unwrap();
    assert_eq!(cats.len(), 6);
    assert_eq!(cats[0].name, "Farm");
    assert_eq!(cats[0].schematic_count, 0);
}

#[test]
fn create_appends_at_end() {
    let r = repos();
    let c = r.categories.create("Storage").unwrap();
    let cats = r.categories.list().unwrap();
    assert_eq!(cats.last().unwrap().id, c.id);
    assert_eq!(cats.last().unwrap().name, "Storage");
}

#[test]
fn rename_and_reorder() {
    let r = repos();
    let cats = r.categories.list().unwrap();
    r.categories.rename(cats[0].id, "Farms").unwrap();
    let mut ids: Vec<_> = cats.iter().map(|c| c.id).collect();
    ids.reverse();
    r.categories.reorder(&ids).unwrap();
    let names: Vec<_> = r.categories.list().unwrap().into_iter().map(|c| c.name).collect();
    assert_eq!(names, ["Other", "Decoration", "Redstone", "Tree", "Building", "Farms"]);
}

#[test]
fn delete_moves_schematics_to_no_category() {
    let r = repos();
    let c = r.categories.create("Temp").unwrap();
    let a = r.schematics.insert_imported(&sample("a")).unwrap();
    let b = r.schematics.insert_imported(&sample("b")).unwrap();
    for id in [a, b] {
        let d = r.schematics.get(id).unwrap().unwrap();
        let edit = SchematicEdit {
            name: d.name,
            category_id: Some(c.id),
            description: d.description,
            author: d.author,
            source_url: d.source_url,
            notes: d.notes,
            favorite: d.favorite,
        };
        r.schematics.update(id, &edit).unwrap();
    }
    assert_eq!(r.categories.list().unwrap().last().unwrap().schematic_count, 2);
    assert_eq!(r.categories.delete(c.id).unwrap(), 2);
    assert_eq!(r.schematics.get(a).unwrap().unwrap().category_id, None);
    assert_eq!(r.schematics.get(b).unwrap().unwrap().category_id, None);
}

#[test]
fn deleted_category_hidden_from_list() {
    let r = repos();
    let c = r.categories.create("Temp").unwrap();
    r.categories.delete(c.id).unwrap();
    assert!(r.categories.list().unwrap().iter().all(|x| x.id != c.id));
}
