mod common;

use common::{count, file_repos, repos, sample};
use schematic_vault_lib::db::{DbError, ProtectedBlockRepository, SchematicRepository, SchemeRepository};
use schematic_vault_lib::recolor::SchemeLine;

fn line(source: &str, target: &str, fallback: Option<&str>) -> SchemeLine {
    SchemeLine { source: source.into(), target: target.into(), fallback: fallback.map(String::from) }
}

#[test]
fn scheme_crud_and_lines() {
    let r = repos();
    let s = r.schemes.create("  Mine ").unwrap();
    assert_eq!(s.name, "Mine");
    assert!(!s.builtin && s.lines.is_empty());
    let id = uuid::Uuid::parse_str(&s.key).unwrap();

    r.schemes
        .set_lines(id, &[line("Minecraft:GLASS", "red_stained_glass", None), line("smooth_stone_slab", "red_concrete_slab", Some("minecraft:red_nether_brick_slab"))])
        .unwrap();
    let got = r.schemes.get(id).unwrap();
    assert_eq!(
        got.lines,
        vec![line("glass", "red_stained_glass", None), line("smooth_stone_slab", "red_concrete_slab", Some("red_nether_brick_slab"))]
    );

    r.schemes.rename(id, "Red-ish").unwrap();
    assert_eq!(r.schemes.list().unwrap().iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Red-ish"]);
    r.schemes.delete(id).unwrap();
    assert!(r.schemes.list().unwrap().is_empty());
    assert!(matches!(r.schemes.get(id), Err(DbError::NotFound)));
}

#[test]
fn lines_replace_soft_deletes_old() {
    let (r, dir) = file_repos();
    let id = uuid::Uuid::parse_str(&r.schemes.create("Mine").unwrap().key).unwrap();
    r.schemes.set_lines(id, &[line("glass", "red_stained_glass", None), line("smooth_stone", "red_concrete", None)]).unwrap();
    r.schemes.set_lines(id, &[line("glass_pane", "red_stained_glass_pane", None)]).unwrap();
    assert_eq!(r.schemes.get(id).unwrap().lines, vec![line("glass_pane", "red_stained_glass_pane", None)]);
    assert_eq!(count(&dir, "SELECT COUNT(*) FROM color_scheme_lines WHERE deleted_at IS NOT NULL"), 2);
}

#[test]
fn invalid_block_id_rejected() {
    let r = repos();
    let id = uuid::Uuid::parse_str(&r.schemes.create("Mine").unwrap().key).unwrap();
    for bad in ["create:glass", "bad id!", "", "   "] {
        assert!(matches!(r.schemes.set_lines(id, &[line(bad, "glass", None)]), Err(DbError::Invalid(_))), "{bad}");
        assert!(matches!(r.schemes.set_lines(id, &[line("glass", bad, None)]), Err(DbError::Invalid(_))), "{bad}");
    }
    // An empty fallback means none.
    r.schemes.set_lines(id, &[line("glass", "red_stained_glass", Some(" "))]).unwrap();
    assert_eq!(r.schemes.get(id).unwrap().lines[0].fallback, None);
    assert!(matches!(r.schemes.set_lines(id, &[line("glass", "red_stained_glass", Some("x:y"))]), Err(DbError::Invalid(_))));
}

#[test]
fn protected_set_diffs() {
    let (r, dir) = file_repos();
    let s = r.schematics.insert_imported(&sample("Farm")).unwrap();
    assert!(r.protected.list(s).unwrap().is_empty());
    r.protected.set(s, &["glass".into(), "minecraft:smooth_stone".into()]).unwrap();
    r.protected.set(s, &["smooth_stone".into(), "stone_brick_wall".into(), "smooth_stone".into()]).unwrap();
    assert_eq!(r.protected.list(s).unwrap(), ["smooth_stone", "stone_brick_wall"]);
    assert_eq!(count(&dir, "SELECT COUNT(*) FROM protected_blocks WHERE deleted_at IS NULL"), 2);
    assert_eq!(count(&dir, "SELECT COUNT(*) FROM protected_blocks WHERE deleted_at IS NOT NULL"), 1);
    assert!(matches!(r.protected.set(s, &["create:glass".into()]), Err(DbError::Invalid(_))));
}

#[test]
fn deleted_schematic_keeps_nothing_visible() {
    let r = repos();
    let s = r.schematics.insert_imported(&sample("Farm")).unwrap();
    r.protected.set(s, &["glass".into()]).unwrap();
    r.schematics.soft_delete(s).unwrap();
    assert!(r.protected.list(s).unwrap().is_empty());
}

#[test]
fn stored_path_of_schematic() {
    let r = repos();
    let new = sample("Farm");
    let s = r.schematics.insert_imported(&new).unwrap();
    assert_eq!(r.schematics.stored_path(s).unwrap(), Some(new.stored_path));
    r.schematics.soft_delete(s).unwrap();
    assert_eq!(r.schematics.stored_path(s).unwrap(), None);
}

#[test]
fn scheme_by_key_kinds() {
    use schematic_vault_lib::recolor::{scheme_by_key, SchemeLookupError};
    let r = repos();
    assert_eq!(scheme_by_key("builtin:gray", &r.schemes).unwrap().name, "Gray");
    assert!(matches!(scheme_by_key("builtin:quartz", &r.schemes), Err(SchemeLookupError::NotFound)));
    assert!(matches!(scheme_by_key("nope", &r.schemes), Err(SchemeLookupError::Invalid(_))));
    assert!(matches!(scheme_by_key(&uuid::Uuid::new_v4().to_string(), &r.schemes), Err(SchemeLookupError::NotFound)));
    let mine = r.schemes.create("Mine").unwrap();
    assert_eq!(scheme_by_key(&mine.key, &r.schemes).unwrap().name, "Mine");
}
