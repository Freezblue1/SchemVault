use std::io::Write;
use std::path::{Path, PathBuf};

use schematic_vault_lib::gamedata::{find_client_jar, ItemCatalog, SharedCatalog};
use zip::write::SimpleFileOptions;

/// A tiny stand-in for a client jar: three item definitions and an English lang file.
fn fake_jar(path: &Path) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let opts = SimpleFileOptions::default();
    for item in ["iron_ingot", "stone", "mystery_thing"] {
        zip.start_file(format!("assets/minecraft/items/{item}.json"), opts).unwrap();
        zip.write_all(b"{}").unwrap();
    }
    zip.start_file("assets/minecraft/textures/item/iron_ingot.png", opts).unwrap();
    zip.write_all(b"png").unwrap();
    zip.start_file("assets/minecraft/lang/en_us.json", opts).unwrap();
    zip.write_all(r#"{"item.minecraft.iron_ingot": "Iron Ingot", "block.minecraft.stone": "Stone"}"#.as_bytes())
        .unwrap();
    zip.finish().unwrap();
}

fn catalog() -> ItemCatalog {
    let dir = tempfile::tempdir().unwrap();
    let jar = dir.path().join("26.2.jar");
    fake_jar(&jar);
    ItemCatalog::from_jar(&jar).unwrap()
}

#[test]
fn reads_items_and_names() {
    let c = catalog();
    let all = c.search("", 10);
    assert_eq!(all.len(), 3);
    let iron = all.iter().find(|i| i.id == "minecraft:iron_ingot").unwrap();
    assert_eq!(iron.name, "Iron Ingot");
    let stone = all.iter().find(|i| i.id == "minecraft:stone").unwrap();
    assert_eq!(stone.name, "Stone");
}

#[test]
fn falls_back_to_id_label() {
    let c = catalog();
    let m = c.search("mystery", 10);
    assert_eq!(m[0].name, "Mystery thing");
}

#[test]
fn search_ranks_exact_first_and_limits() {
    let c = catalog();
    let hits = c.search("stone", 10);
    assert_eq!(hits[0].id, "minecraft:stone");
    let hits = c.search("IRON", 10);
    assert_eq!(hits[0].id, "minecraft:iron_ingot");
    assert_eq!(c.search("", 2).len(), 2);
}

#[test]
fn empty_catalog_finds_nothing() {
    assert!(ItemCatalog::empty().search("iron", 10).is_empty());
}

/// A jar laid out like the real one for icon lookups. Every texture holds a distinct byte string
/// so tests can tell which file was chosen.
fn icon_jar(path: &Path) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let opts = SimpleFileOptions::default();
    let files: &[(&str, &str)] = &[
        // A flat item: item model → generated parent → layer0.
        ("items/iron_ingot.json", r#"{"model":{"type":"minecraft:model","model":"minecraft:item/iron_ingot"}}"#),
        ("models/item/iron_ingot.json", r#"{"parent":"minecraft:item/generated","textures":{"layer0":"minecraft:item/iron_ingot"}}"#),
        ("models/item/generated.json", r#"{"parent":"builtin/generated"}"#),
        ("textures/item/iron_ingot.png", "IRON"),
        // A block item: textures come from the parent chain through #references.
        ("items/oak_stairs.json", r#"{"model":{"type":"minecraft:model","model":"minecraft:block/oak_stairs"}}"#),
        ("models/block/oak_stairs.json", r#"{"parent":"minecraft:block/stairs","textures":{"bottom":"minecraft:block/oak_planks"}}"#),
        ("models/block/stairs.json", r##"{"parent":"block/block","textures":{"side":"#bottom","particle":"#side"}}"##),
        ("models/block/block.json", r#"{"display":{}}"#),
        ("textures/block/oak_planks.png", "PLANKS"),
        ("textures/item/oak_stairs.png", "WRONG"),
        // A model chosen by game state: the first plain model inside wins.
        (
            "items/clock.json",
            r#"{"model":{"type":"minecraft:select","property":"minecraft:context_dimension","cases":[{"when":"minecraft:overworld","model":{"type":"minecraft:range_dispatch","property":"minecraft:time","entries":[{"threshold":0.0,"model":{"type":"minecraft:model","model":"minecraft:item/clock_00"}}]}}],"fallback":{"type":"minecraft:model","model":"minecraft:item/clock_01"}}}"#,
        ),
        ("models/item/clock_00.json", r#"{"parent":"item/generated","textures":{"layer0":"item/clock_00"}}"#),
        ("textures/item/clock_00.png", "CLOCK00"),
        ("textures/item/clock_01.png", "CLOCK01"),
        // Drawn by special code, with no texture to point at.
        (
            "items/chest.json",
            r#"{"model":{"type":"minecraft:special","base":"minecraft:item/chest","model":{"type":"minecraft:chest","texture":"minecraft:normal"}}}"#,
        ),
        // No item definition at all: found by texture name.
        ("textures/block/melon_top.png", "MELON_TOP"),
        ("textures/block/melon_side.png", "MELON_SIDE"),
    ];
    for (name, body) in files {
        zip.start_file(format!("assets/minecraft/{name}"), opts).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

fn icon_catalog() -> (tempfile::TempDir, ItemCatalog) {
    let dir = tempfile::tempdir().unwrap();
    let jar = dir.path().join("26.2.jar");
    icon_jar(&jar);
    let c = ItemCatalog::from_jar(&jar).unwrap();
    (dir, c)
}

#[test]
fn icon_from_generated_item_model() {
    let (_d, c) = icon_catalog();
    assert_eq!(c.icon_png("minecraft:iron_ingot").as_deref(), Some(&b"IRON"[..]));
}

#[test]
fn icon_from_block_model_parent_chain() {
    let (_d, c) = icon_catalog();
    assert_eq!(c.icon_png("minecraft:oak_stairs").as_deref(), Some(&b"PLANKS"[..]));
}

#[test]
fn icon_from_select_model() {
    let (_d, c) = icon_catalog();
    assert_eq!(c.icon_png("minecraft:clock").as_deref(), Some(&b"CLOCK00"[..]));
}

#[test]
fn icon_falls_back_to_texture_names() {
    let (_d, c) = icon_catalog();
    assert_eq!(c.icon_png("minecraft:melon").as_deref(), Some(&b"MELON_SIDE"[..]));
}

#[test]
fn special_renderer_without_texture_is_none() {
    let (_d, c) = icon_catalog();
    assert_eq!(c.icon_png("minecraft:chest"), None);
}

#[test]
fn unknown_icon_is_none() {
    let (_d, c) = icon_catalog();
    assert_eq!(c.icon_png("minecraft:no_such_item"), None);
    assert_eq!(c.icon_png("../../etc/passwd"), None);
    assert_eq!(c.icon_png(""), None);
    assert_eq!(ItemCatalog::empty().icon_png("minecraft:iron_ingot"), None);
}

#[test]
fn namespace_prefix_is_optional() {
    let (_d, c) = icon_catalog();
    assert_eq!(c.icon_png("iron_ingot").as_deref(), Some(&b"IRON"[..]));
    // A second lookup is served from the cache and gives the same bytes.
    assert_eq!(c.icon_png("iron_ingot").as_deref(), Some(&b"IRON"[..]));
}

fn version_dir(root: &Path, name: &str) {
    let d = root.join(name);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join(format!("{name}.jar")), b"jar").unwrap();
}

#[test]
fn find_client_jar_picks_highest_release() {
    let root = tempfile::tempdir().unwrap();
    for v in ["1.21.4", "26.2", "26.2-fabric", "25w10a", "1.9"] {
        version_dir(root.path(), v);
    }
    let found = find_client_jar(&[PathBuf::from("does/not/exist"), root.path().to_path_buf()]).unwrap();
    assert_eq!(found, root.path().join("26.2").join("26.2.jar"));
}

#[test]
fn missing_jar_is_none() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("1.21")).unwrap(); // folder without a jar
    assert_eq!(find_client_jar(&[root.path().to_path_buf()]), None);
}

/// Opt-in check against the installed game: `cargo test --test gamedata -- --ignored --nocapture`.
#[test]
#[ignore]
fn real_jar_icon_coverage() {
    let Some(jar) = find_client_jar(&schematic_vault_lib::gamedata::default_roots()) else { return };
    let c = ItemCatalog::from_jar(&jar).unwrap();
    let all = c.search("", 100_000);
    let missing: Vec<_> = all.iter().filter(|i| c.icon_png(&i.id).is_none()).map(|i| i.id.as_str()).collect();
    println!("{} of {} items have an icon; missing: {:?}", all.len() - missing.len(), all.len(), missing);
    assert!(missing.len() * 10 < all.len(), "more than 10% of items have no icon");
}

#[test]
fn shared_catalog_waits_for_loading() {
    use std::sync::Arc;
    use std::time::Duration;
    let shared = Arc::new(SharedCatalog::new());
    assert!(shared.read().icon_png("iron_ingot").is_none());
    let loader = shared.clone();
    let t = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        let (dir, c) = icon_catalog();
        loader.finish(Some(c));
        dir
    });
    assert!(shared.wait_ready(Duration::from_secs(5)));
    assert_eq!(shared.read().icon_png("iron_ingot").as_deref(), Some(&b"IRON"[..]));
    drop(t.join().unwrap());
}

#[test]
fn shared_catalog_wait_times_out() {
    let shared = SharedCatalog::new();
    assert!(!shared.wait_ready(std::time::Duration::from_millis(20)));
}

#[test]
fn shared_catalog_ready_without_a_jar() {
    let shared = SharedCatalog::new();
    shared.finish(None);
    assert!(shared.wait_ready(std::time::Duration::ZERO));
    assert!(shared.read().search("iron", 10).is_empty());
}
