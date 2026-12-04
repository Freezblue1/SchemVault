use std::collections::HashMap;
use std::path::PathBuf;

use fastnbt::{LongArray, Value};
use schematic_vault_lib::blocks::search;
use schematic_vault_lib::litematic::{codec, BlockState, Litematic};
use schematic_vault_lib::recolor::{builtin, save_parts_to, save_to, SaveError};

fn st(name: &str) -> BlockState {
    BlockState { name: format!("minecraft:{name}"), properties: Default::default() }
}

/// A real fixture with one region of glass, smooth stone and an observer-less stone block.
fn farm_bytes() -> Vec<u8> {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
    let mut lit = Litematic::from_bytes(&std::fs::read(fixtures.join("Iron Farm 256 Pod OW.litematic")).unwrap()).unwrap();
    let palette = [st("air"), st("glass"), st("smooth_stone"), st("stone")];
    let indices = [1u32, 2, 3, 0, 2];
    let Value::Compound(root) = &mut lit.root else { panic!() };
    root.insert("MinecraftDataVersion".into(), Value::Int(3953));
    let vec3 = |x: i32| Value::Compound(HashMap::from([("x".into(), Value::Int(x)), ("y".into(), Value::Int(1)), ("z".into(), Value::Int(1))]));
    let pal = Value::List(palette.iter().map(|s| Value::Compound(HashMap::from([("Name".into(), Value::String(s.name.clone()))]))).collect());
    let region = Value::Compound(HashMap::from([
        ("Position".to_string(), vec3(0)),
        ("Size".to_string(), vec3(indices.len() as i32)),
        ("BlockStatePalette".to_string(), pal),
        ("BlockStates".to_string(), Value::LongArray(LongArray::new(codec::encode(&indices, codec::bits_for(palette.len()))))),
    ]));
    root.insert("Regions".into(), Value::Compound(HashMap::from([("main".to_string(), region)])));
    lit.to_bytes().unwrap()
}

#[test]
fn save_writes_recolored_file() {
    let data = tempfile::tempdir().unwrap();
    let library = data.path().join("library");
    std::fs::create_dir_all(library.join("ab")).unwrap();
    let original_path = library.join("ab").join("abc.litematic");
    let original = farm_bytes();
    std::fs::write(&original_path, &original).unwrap();

    let out_dir = tempfile::tempdir().unwrap();
    let dest = out_dir.path().join("Farm (Gray).litematic");
    let plan = save_to(&std::fs::read(&original_path).unwrap(), &builtin("builtin:gray").unwrap(), &[], &dest, &library).unwrap();
    assert_eq!(plan.after.get("minecraft:gray_concrete"), Some(&2));

    let back = Litematic::from_bytes(&std::fs::read(&dest).unwrap()).unwrap();
    let names: Vec<String> = back.regions().unwrap()[0].palette.iter().map(|s| s.name.clone()).collect();
    assert_eq!(names, ["minecraft:air", "minecraft:gray_stained_glass", "minecraft:gray_concrete", "minecraft:stone"]);
    assert_eq!(std::fs::read(&original_path).unwrap(), original, "the library file is never changed");
    // No temp file left next to the result.
    assert_eq!(std::fs::read_dir(out_dir.path()).unwrap().count(), 1);
}

#[test]
fn save_refuses_library_paths() {
    let data = tempfile::tempdir().unwrap();
    let library = data.path().join("library");
    std::fs::create_dir_all(library.join("ab")).unwrap();
    let bytes = farm_bytes();
    let gray = builtin("builtin:gray").unwrap();
    for dest in [library.join("ab").join("x.litematic"), library.join("x.litematic")] {
        assert!(matches!(save_to(&bytes, &gray, &[], &dest, &library), Err(SaveError::InsideLibrary)), "{dest:?}");
        assert!(!dest.exists());
    }
}

#[test]
fn search_blocks_ranks_exact_first() {
    let names = |id: &str| (id == "smooth_stone").then(|| "Smooth Stone".to_string());
    let hits = search("smooth stone", 5, names);
    assert_eq!(hits[0].id, "smooth_stone");
    assert_eq!(hits[0].name, "Smooth Stone");
    assert!(hits.iter().any(|h| h.id == "smooth_stone_slab"));
    assert!(hits.len() <= 5);
    let hits = search("gray_concrete_sl", 5, |_| None);
    assert_eq!(hits[0].id, "gray_concrete_slab");
    assert_eq!(hits[0].name, "Gray concrete slab");
    assert!(search("zzzz_not_a_block", 5, |_| None).is_empty());
}

#[test]
fn download_name_matches_ui_rules() {
    use schematic_vault_lib::recolor::download_name;
    // The same cases as the UI's defaultRecolorName test.
    assert_eq!(download_name("Iron Farm", "Gray"), "Iron Farm (Gray).litematic");
    assert_eq!(download_name("a<b>c:d\"e/f\\g|h?i*j", "Red"), "a_b_c_d_e_f_g_h_i_j (Red).litematic");
    assert_eq!(download_name("72k岩浆机v2", "Light blue"), "72k岩浆机v2 (Light blue).litematic");
    assert_eq!(download_name("Farm.  ", "My/scheme"), "Farm (My_scheme).litematic");
    assert_eq!(download_name("", "Gray"), "Schematic (Gray).litematic");
}

fn library_dir() -> (tempfile::TempDir, PathBuf) {
    let data = tempfile::tempdir().unwrap();
    let library = data.path().join("library");
    std::fs::create_dir_all(&library).unwrap();
    (data, library)
}

#[test]
fn save_parts_writes_one_file_per_part() {
    let (_data, library) = library_dir();
    let out = tempfile::tempdir().unwrap();
    let parts = vec![("Overworld".to_string(), farm_bytes()), ("Nether: top".to_string(), farm_bytes())];
    let (plan, files) = save_parts_to(&parts, "Gold Farm", &builtin("builtin:gray").unwrap(), &[], out.path(), &library).unwrap();
    let names: Vec<String> = files.iter().map(|f| f.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["Gold Farm - Overworld (Gray).litematic", "Gold Farm - Nether_ top (Gray).litematic"]);
    // Paths are inside the folder as given (no Windows long-path prefix).
    assert!(files.iter().all(|f| f.parent() == Some(out.path())), "{files:?}");
    assert_eq!(plan.after.get("minecraft:gray_concrete"), Some(&4));
    for f in &files {
        let back = Litematic::from_bytes(&std::fs::read(f).unwrap()).unwrap();
        assert!(back.regions().unwrap()[0].palette.iter().any(|s| s.name == "minecraft:gray_concrete"));
    }
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 2);
}

#[test]
fn save_parts_refuses_the_library() {
    let (_data, library) = library_dir();
    let parts = vec![("Overworld".to_string(), farm_bytes()), ("Nether".to_string(), farm_bytes())];
    let gray = builtin("builtin:gray").unwrap();
    assert!(matches!(save_parts_to(&parts, "Gold Farm", &gray, &[], &library, &library), Err(SaveError::InsideLibrary)));
    assert_eq!(std::fs::read_dir(&library).unwrap().count(), 0);
}

#[test]
fn save_parts_names_the_part_that_failed() {
    let (_data, library) = library_dir();
    let out = tempfile::tempdir().unwrap();
    let parts = vec![("Overworld".to_string(), farm_bytes()), ("Nether".to_string(), b"broken".to_vec())];
    match save_parts_to(&parts, "Gold Farm", &builtin("builtin:gray").unwrap(), &[], out.path(), &library) {
        Err(SaveError::Part { part, .. }) => assert_eq!(part, "Nether"),
        other => panic!("expected a part error, got {:?}", other.map(|(_, f)| f)),
    }
    // The part already written stays.
    assert!(out.path().join("Gold Farm - Overworld (Gray).litematic").exists());
}
