use std::collections::BTreeMap;
use std::path::PathBuf;

use fastnbt::Value;
use schematic_vault_lib::litematic::{
    block_count, codec, material_list, preview_png, BlockState, Litematic, Region,
};
use schematic_vault_lib::mcversion::mc_version_label;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

fn fixture_paths() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(fixtures_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "litematic"))
        .collect();
    paths.sort();
    assert_eq!(paths.len(), 8, "expected the 8 sample fixtures");
    paths
}

fn load(name: &str) -> Litematic {
    Litematic::from_bytes(&std::fs::read(fixtures_dir().join(name)).unwrap()).unwrap()
}

#[test]
fn roundtrip_all_fixtures() {
    for path in fixture_paths() {
        let first = Litematic::from_bytes(&std::fs::read(&path).unwrap()).unwrap();
        let bytes = first.to_bytes().unwrap();
        let second = Litematic::from_bytes(&bytes).unwrap();
        assert!(first.root == second.root, "round-trip changed {}", path.display());
    }
}

#[test]
fn fixture_headers() {
    let cases: &[(&str, &str, &str, i32, [i32; 3])] = &[
        ("72k岩浆机v2.litematic", "72k岩浆机v2", "acaciachan", 3700, [77, 121, 77]),
        ("DynastIce Jr.litematic", "DynastIce Jr", "Workete", 2724, [106, 62, 137]),
        (
            "Lag_Friendly_Cobblestone_Farm_v5.0.litematic",
            "Lag Friendly Cobblestone Farm v5.0",
            "justlukie",
            2730,
            [21, 25, 21],
        ),
        ("The S.S.S v1.1.2.litematic", "Unnamed", "ncolyer", 3953, [70, 49, 107]),
    ];
    for (file, name, author, dv, size) in cases {
        let h = load(file).header().unwrap();
        assert_eq!(h.name, *name, "{file}");
        assert_eq!(h.author, *author, "{file}");
        assert_eq!(h.data_version, *dv, "{file}");
        assert_eq!(h.enclosing_size, *size, "{file}");
    }
}

#[test]
fn block_count_matches_total_blocks() {
    for path in fixture_paths() {
        let lit = Litematic::from_bytes(&std::fs::read(&path).unwrap()).unwrap();
        let header = lit.header().unwrap();
        let regions = lit.regions().unwrap();
        assert_eq!(
            Some(block_count(&regions) as i64),
            header.total_blocks,
            "{}",
            path.display()
        );
    }
}

#[test]
fn region_volume_uses_absolute_sizes() {
    // DynastIce Jr stores a negative region size.
    let regions = load("DynastIce Jr.litematic").regions().unwrap();
    assert_eq!(regions[0].size, [-106, -62, -137]);
    assert_eq!(regions[0].volume(), 106 * 62 * 137);
    assert_eq!(regions[0].indices().len(), regions[0].volume());
}

#[test]
fn version_labels() {
    assert_eq!(mc_version_label(2724), "1.17");
    assert_eq!(mc_version_label(2730), "1.17.1");
    assert_eq!(mc_version_label(3700), "1.20.4");
    assert_eq!(mc_version_label(3953), "1.21");
    assert_eq!(mc_version_label(3955), "1.21.1");
    assert_eq!(mc_version_label(4556), "1.21.10");
    assert_eq!(mc_version_label(4557), "~1.21.10");
    assert_eq!(mc_version_label(4800), "26.1.x");
    assert_eq!(mc_version_label(4903), "26.2");
    assert_eq!(mc_version_label(5000), "~26.2");
    assert_eq!(mc_version_label(100), "pre-1.12");
}

fn state(name: &str, props: &[(&str, &str)]) -> BlockState {
    BlockState {
        name: format!("minecraft:{name}"),
        properties: props
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<BTreeMap<_, _>>(),
    }
}

/// A 1×1×N region holding one of each given state, plus air at index 0.
fn region_of(states: Vec<BlockState>) -> Region {
    let mut palette = vec![state("air", &[])];
    palette.extend(states);
    let indices: Vec<u32> = (1..palette.len() as u32).collect();
    let bits = codec::bits_for(palette.len());
    Region {
        name: "test".into(),
        position: [0, 0, 0],
        size: [indices.len() as i32, 1, 1],
        block_states: codec::encode(&indices, bits),
        palette,
    }
}

#[test]
fn materials_double_slab_counts_two() {
    let r = region_of(vec![state("smooth_stone_slab", &[("type", "double")])]);
    assert_eq!(material_list(&[r])["minecraft:smooth_stone_slab"], 2);
}

#[test]
fn materials_door_counts_once() {
    let r = region_of(vec![
        state("oak_door", &[("half", "lower")]),
        state("oak_door", &[("half", "upper")]),
    ]);
    assert_eq!(material_list(&[r])["minecraft:oak_door"], 1);
}

#[test]
fn materials_wall_torch_is_torch_and_water_is_excluded() {
    let r = region_of(vec![state("wall_torch", &[("facing", "north")]), state("water", &[])]);
    let m = material_list(&[r]);
    assert_eq!(m["minecraft:torch"], 1);
    assert!(!m.contains_key("minecraft:wall_torch"));
    assert!(!m.contains_key("minecraft:water"));
    assert!(!m.contains_key("minecraft:air"));
}

#[test]
fn multi_region_counts_sum() {
    let mut lit = load("Lag_Friendly_Cobblestone_Farm_v5.0.litematic");
    let single = block_count(&lit.regions().unwrap());
    let Value::Compound(root) = &mut lit.root else { panic!("root") };
    let Some(Value::Compound(regions)) = root.get_mut("Regions") else { panic!("regions") };
    let copy = regions.values().next().unwrap().clone();
    regions.insert("Second".into(), copy);
    let reread = Litematic::from_bytes(&lit.to_bytes().unwrap()).unwrap();
    let regs = reread.regions().unwrap();
    assert_eq!(regs.len(), 2);
    assert_eq!(block_count(&regs), single * 2);
}

#[test]
fn preview_png_roundtrip() {
    let argb: Vec<i32> = (0..16).map(|i| 0xFF00_0000u32 as i32 | (i * 0x10_1010)).collect();
    let png = preview_png(&argb).unwrap();
    let img = image::load_from_memory(&png).unwrap();
    assert_eq!((img.width(), img.height()), (4, 4));
    assert!(preview_png(&argb[..15]).is_err());
}

#[test]
fn rejects_non_litematic_bytes() {
    assert!(Litematic::from_bytes(b"definitely not gzip").is_err());
}
