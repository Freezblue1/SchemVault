mod common;

use schematic_vault_lib::db::{
    Db, FieldKind, FieldRepository, FieldValue, FilterDefinition, NewSchematic, ProtectedBlockRepository,
    SchematicRepository, SchematicSummary, Sort,
};
use uuid::Uuid;

fn all(r: &common::Repos) -> Vec<SchematicSummary> {
    r.schematics.query(&FilterDefinition::default(), &Sort::default(), &[]).unwrap().items
}

fn find(r: &common::Repos, name: &str) -> SchematicSummary {
    all(r).into_iter().find(|s| s.name == name).unwrap_or_else(|| panic!("{name} not listed"))
}

/// A second file: different hash, size, blocks and materials.
fn nether(name: &str) -> NewSchematic {
    let mut s = common::sample(name);
    s.size = [40, 12, 60];
    s.block_count = 100;
    s.region_count = 2;
    s.mc_version = "26.2".into();
    s.mc_data_version = 4903;
    s.materials = vec![("minecraft:hopper".into(), 6), ("minecraft:observer".into(), 2)];
    s.preview_png = None;
    s
}

#[test]
fn insert_creates_one_part() {
    let r = common::repos();
    let id = r.schematics.insert_imported(&common::sample("Gold Farm")).unwrap();
    let d = r.schematics.get(id).unwrap().unwrap();
    assert_eq!(d.parts.len(), 1);
    assert_eq!(d.parts[0].name, "Gold Farm");
    assert_ne!(d.parts[0].id, Uuid::nil());
    assert_eq!(d.parts[0].size, [10, 20, 30]);
    assert_eq!(find(&r, "Gold Farm").part_count, 1);
}

#[test]
fn migration_makes_one_part_each() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vault.db");
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        for sql in [
            include_str!("../migrations/0001_init.sql"),
            include_str!("../migrations/0002_fields.sql"),
            include_str!("../migrations/0003_value_lookup.sql"),
            include_str!("../migrations/0004_color_schemes.sql"),
        ] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 4).unwrap();
        for (id, name) in [("11111111-1111-4111-8111-111111111111", "Old A"), ("22222222-2222-4222-8222-222222222222", "Old B")] {
            conn.execute(
                "INSERT INTO schematics (id, name, mc_data_version, mc_version, litematic_version, size_x, size_y, size_z,
                    region_count, block_count, has_preview, original_filename, created_at, updated_at)
                 VALUES (?1, ?2, 3953, '1.21', 7, 5, 6, 7, 1, 50, 1, ?2 || '.litematic', '2026-11-27T00:00:00Z', '2026-11-27T00:00:00Z')",
                [id, name],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO schematic_files (id, schematic_id, kind, sha256, size_bytes, stored_path, created_at, updated_at)
                 VALUES (?1 || 'f', ?1, 'original', ?1, 10, 'library/' || ?2 || '.litematic', 'x', 'x')",
                [id, name],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO materials (id, schematic_id, item_id, count, created_at, updated_at)
                 VALUES (?1 || 'm', ?1, 'minecraft:hopper', 3, 'x', 'x')",
                [id],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO previews (id, schematic_id, png, created_at, updated_at) VALUES (?1 || 'p', ?1, x'89504e47', 'x', 'x')",
                [id],
            )
            .unwrap();
        }
    }
    let r = common::repos_on(Db::open(&path).unwrap());
    for (id, name) in [("11111111-1111-4111-8111-111111111111", "Old A"), ("22222222-2222-4222-8222-222222222222", "Old B")] {
        let id = Uuid::parse_str(id).unwrap();
        let d = r.schematics.get(id).unwrap().unwrap();
        assert_eq!(d.parts.len(), 1, "{name}");
        assert_eq!(d.parts[0].id, id);
        assert_eq!(d.parts[0].name, name);
        assert_eq!(d.parts[0].block_count, 50);
        assert_eq!(d.materials.len(), 1);
        assert!(d.preview_png_base64.is_some());
        let (part, path) = r.schematics.part_stored_path(id, None).unwrap().unwrap();
        assert_eq!((part.id, path), (id, format!("library/{name}.litematic")));
    }
}

#[test]
fn add_part_appends_and_updates_summary() {
    let r = common::repos();
    let id = r.schematics.insert_imported(&common::sample("Gold Farm")).unwrap();
    let part = r.schematics.add_part(id, &nether("Nether side")).unwrap();

    let d = r.schematics.get(id).unwrap().unwrap();
    assert_eq!(d.parts.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Gold Farm", "Nether side"]);
    assert_eq!(d.parts[1].id, part);
    assert_eq!(d.parts[1].mc_version, "26.2");
    // Size and version from the first part; blocks and regions are totals.
    assert_eq!((d.size, d.mc_version.as_str(), d.block_count, d.region_count), ([10, 20, 30], "1.21", 1334, 3));
    let mats: Vec<(String, u64)> = d.materials.iter().map(|m| (m.item_id.clone(), m.count)).collect();
    assert_eq!(mats, [("minecraft:hopper".to_string(), 10), ("minecraft:observer".to_string(), 2)]);
    let s = find(&r, "Gold Farm");
    assert_eq!((s.part_count, s.block_count), (2, 1334));
    // Part names are searchable.
    let f = FilterDefinition { search: "nether".into(), ..Default::default() };
    assert_eq!(r.schematics.query(&f, &Sort::default(), &[]).unwrap().items.len(), 1);
}

#[test]
fn rename_and_remove_part() {
    let r = common::repos();
    let id = r.schematics.insert_imported(&common::sample("Gold Farm")).unwrap();
    let first = r.schematics.parts(id).unwrap()[0].id;
    let second = r.schematics.add_part(id, &nether("Nether side")).unwrap();

    r.schematics.rename_part(second, "  Nether  ").unwrap();
    assert_eq!(r.schematics.parts(id).unwrap()[1].name, "Nether");
    assert!(r.schematics.rename_part(second, "   ").is_err());

    r.schematics.remove_part(second).unwrap();
    let d = r.schematics.get(id).unwrap().unwrap();
    assert_eq!((d.parts.len(), d.block_count, d.region_count), (1, 1234, 1));
    let err = r.schematics.remove_part(first).unwrap_err().to_string();
    assert_eq!(err, "A farm needs at least one part. Delete the schematic instead.");
}

#[test]
fn split_part_makes_its_own_entry() {
    let r = common::repos();
    let id = r.schematics.insert_imported(&common::sample("Gold Farm")).unwrap();
    let second = r.schematics.add_part(id, &nether("Nether side")).unwrap();
    let new_id = r.schematics.split_part(second).unwrap();

    let split = r.schematics.get(new_id).unwrap().unwrap();
    assert_eq!(split.name, "Nether side");
    assert_eq!((split.size, split.block_count, split.category_id), ([40, 12, 60], 100, None));
    assert_eq!(split.parts.iter().map(|p| p.id).collect::<Vec<_>>(), [second]);
    assert_eq!(r.schematics.part_stored_path(new_id, None).unwrap().unwrap().0.id, second);
    let left = r.schematics.get(id).unwrap().unwrap();
    assert_eq!((left.parts.len(), left.block_count), (1, 1234));
    // The only part can't be split off.
    assert!(r.schematics.split_part(left.parts[0].id).is_err());
}

#[test]
fn join_moves_parts_and_drops_the_other() {
    let r = common::repos();
    let target = r.schematics.insert_imported(&common::sample("Gold Farm")).unwrap();
    let other = r.schematics.insert_imported(&nether("Gold Farm Nether")).unwrap();
    let extra = r.schematics.add_part(other, &nether("Nether top")).unwrap();
    let field = r.fields.list_all().unwrap().into_iter().find(|f| f.kind == FieldKind::Text).unwrap();
    r.schematics.set_field_value(other, field.id, Some(&FieldValue::Text("from the other".into()))).unwrap();
    r.protected.set(other, &["glass".into()]).unwrap();
    r.protected.set(target, &["smooth_stone".into()]).unwrap();

    r.schematics.join(target, other).unwrap();

    let d = r.schematics.get(target).unwrap().unwrap();
    assert_eq!(
        d.parts.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["Gold Farm", "Gold Farm Nether", "Nether top"]
    );
    assert_eq!(d.parts[2].id, extra);
    assert!(r.schematics.get(other).unwrap().is_none());
    assert_eq!(all(&r).len(), 1);
    assert_eq!(r.protected.list(target).unwrap(), ["smooth_stone"]);
    assert_eq!(r.schematics.part_stored_path(target, Some(extra)).unwrap().unwrap().0.name, "Nether top");
}

#[test]
fn join_refuses_self_and_deleted() {
    let r = common::repos();
    let a = r.schematics.insert_imported(&common::sample("A")).unwrap();
    let b = r.schematics.insert_imported(&common::sample("B")).unwrap();
    assert!(r.schematics.join(a, a).is_err());
    r.schematics.soft_delete(b).unwrap();
    assert!(r.schematics.join(a, b).is_err());
    assert!(r.schematics.join(a, Uuid::new_v4()).is_err());
    assert_eq!(r.schematics.parts(a).unwrap().len(), 1);
}

#[test]
fn part_stored_path_picks_part_or_first() {
    let r = common::repos();
    let id = r.schematics.insert_imported(&common::sample("Gold Farm")).unwrap();
    let second = r.schematics.add_part(id, &nether("Nether side")).unwrap();
    let first = r.schematics.part_stored_path(id, None).unwrap().unwrap();
    assert_eq!(first.0.name, "Gold Farm");
    assert_eq!(first.1, common::sample("Gold Farm").stored_path);
    let (p, path) = r.schematics.part_stored_path(id, Some(second)).unwrap().unwrap();
    assert_eq!((p.id, path), (second, nether("Nether side").stored_path));
    // A part of another farm isn't found through this one.
    let other = r.schematics.insert_imported(&common::sample("Other")).unwrap();
    assert!(r.schematics.part_stored_path(other, Some(second)).unwrap().is_none());
    // Deleting the farm hides its parts.
    r.schematics.soft_delete(id).unwrap();
    assert!(r.schematics.part_stored_path(id, Some(second)).unwrap().is_none());
}
