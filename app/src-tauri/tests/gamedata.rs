use std::io::Write;
use std::path::{Path, PathBuf};

use schematic_vault_lib::gamedata::{find_client_jar, ItemCatalog};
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
