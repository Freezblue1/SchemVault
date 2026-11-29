use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use fastnbt::{LongArray, Value};
use schematic_vault_lib::blocks::{tables, BlockTable};
use schematic_vault_lib::litematic::codec;
use schematic_vault_lib::litematic::{BlockState, Litematic};
use schematic_vault_lib::recolor::{apply, map_state, plan, LineOutcome, Scheme, SchemeLine};

// ---- helpers ----

fn st(name: &str, props: &[(&str, &str)]) -> BlockState {
    let name = if name.contains(':') { name.to_string() } else { format!("minecraft:{name}") };
    BlockState { name, properties: props.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() }
}

fn table(version: &str) -> &'static BlockTable {
    tables().iter().find(|t| t.version == version).unwrap()
}

fn vec3(v: [i32; 3]) -> Value {
    Value::Compound(HashMap::from([("x".into(), Value::Int(v[0])), ("y".into(), Value::Int(v[1])), ("z".into(), Value::Int(v[2]))]))
}

fn palette_nbt(p: &[BlockState]) -> Value {
    Value::List(
        p.iter()
            .map(|s| {
                let mut c = HashMap::from([("Name".to_string(), Value::String(s.name.clone()))]);
                if !s.properties.is_empty() {
                    c.insert(
                        "Properties".into(),
                        Value::Compound(s.properties.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect()),
                    );
                }
                Value::Compound(c)
            })
            .collect(),
    )
}

/// A file made from a real fixture with its regions replaced. Each region is 1×1×N with the given
/// palette and the given palette index per position.
fn farm(data_version: i32, regions: &[(&str, Vec<BlockState>, Vec<u32>)]) -> Litematic {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
    let bytes = std::fs::read(fixtures.join("Iron Farm 256 Pod OW.litematic")).unwrap();
    let mut lit = Litematic::from_bytes(&bytes).unwrap();
    let Value::Compound(root) = &mut lit.root else { panic!() };
    root.insert("MinecraftDataVersion".into(), Value::Int(data_version));
    let mut out = HashMap::new();
    for (name, palette, indices) in regions {
        let bits = codec::bits_for(palette.len());
        out.insert(
            name.to_string(),
            Value::Compound(HashMap::from([
                ("Position".to_string(), vec3([0, 0, 0])),
                ("Size".to_string(), vec3([indices.len() as i32, 1, 1])),
                ("BlockStatePalette".to_string(), palette_nbt(palette)),
                ("BlockStates".to_string(), Value::LongArray(LongArray::new(codec::encode(indices, bits)))),
                ("Entities".to_string(), Value::List(vec![])),
                ("TileEntities".to_string(), Value::List(vec![])),
            ])),
        );
    }
    root.insert("Regions".into(), Value::Compound(out));
    lit
}

/// The block state at every position of every region, by region name.
fn states(lit: &Litematic) -> BTreeMap<String, Vec<BlockState>> {
    lit.regions()
        .unwrap()
        .into_iter()
        .map(|r| (r.name.clone(), r.indices().iter().map(|&i| r.palette[i as usize].clone()).collect()))
        .collect()
}

fn line(source: &str, target: &str, fallback: Option<&str>) -> SchemeLine {
    SchemeLine { source: source.into(), target: target.into(), fallback: fallback.map(String::from) }
}

fn scheme(lines: Vec<SchemeLine>) -> Scheme {
    Scheme { key: "test".into(), name: "Test".into(), builtin: false, lines }
}

const V1_21: i32 = 3953;

// ---- property rules ----

#[test]
fn map_state_copies_drops_and_defaults() {
    let t = table("1.17");
    let slab = st("smooth_stone_slab", &[("type", "top"), ("waterlogged", "true")]);
    assert_eq!(map_state(&slab, "deepslate_brick_slab", t), st("deepslate_brick_slab", &[("type", "top"), ("waterlogged", "true")]));

    let stairs_props = [("facing", "east"), ("half", "top"), ("shape", "inner_left"), ("waterlogged", "false")];
    let stairs = st("stone_brick_stairs", &stairs_props);
    assert_eq!(map_state(&stairs, "deepslate_brick_stairs", t), st("deepslate_brick_stairs", &stairs_props));

    // A slab turned into a full block loses its slab properties.
    assert_eq!(map_state(&slab, "gray_concrete", t), st("gray_concrete", &[]));

    let pane_props = [("east", "true"), ("north", "false"), ("south", "true"), ("waterlogged", "false"), ("west", "false")];
    assert_eq!(map_state(&st("glass_pane", &pane_props), "minecraft:gray_stained_glass_pane", t), st("gray_stained_glass_pane", &pane_props));

    // A value the target doesn't allow becomes the target's default; missing ones are filled in.
    let wall = st("stone_brick_wall", &[("east", "true"), ("north", "low"), ("up", "true")]);
    let got = map_state(&wall, "deepslate_brick_wall", t);
    assert_eq!(got.prop("east"), Some("none"));
    assert_eq!(got.prop("north"), Some("low"));
    assert_eq!(got.prop("up"), Some("true"));
    assert_eq!(got.prop("waterlogged"), Some("false"));
    assert_eq!(got.properties.len(), 6);
}

// ---- engine ----

#[test]
fn apply_replaces_only_sources() {
    let palette = vec![
        st("air", &[]),
        st("smooth_stone", &[]),
        st("observer", &[("facing", "up"), ("powered", "false")]),
        st("smooth_stone_slab", &[("type", "bottom"), ("waterlogged", "false")]),
        st("redstone_wire", &[("east", "side"), ("north", "none"), ("power", "0"), ("south", "none"), ("west", "side")]),
    ];
    let indices = vec![0, 1, 2, 3, 4, 1, 1, 3, 2, 0, 4, 3];
    let lit = farm(V1_21, &[("main", palette.clone(), indices.clone())]);
    let s = scheme(vec![line("smooth_stone", "gray_concrete", None), line("smooth_stone_slab", "deepslate_brick_slab", None)]);
    let (out, _) = apply(&lit, &s, &[]).unwrap();
    let got = &states(&out)["main"];
    for (pos, &i) in indices.iter().enumerate() {
        let expected = match i {
            1 => st("gray_concrete", &[]),
            3 => st("deepslate_brick_slab", &[("type", "bottom"), ("waterlogged", "false")]),
            _ => palette[i as usize].clone(),
        };
        assert_eq!(got[pos], expected, "position {pos}");
    }
}

#[test]
fn merge_repacks_at_new_width() {
    let palette = vec![st("air", &[]), st("smooth_stone", &[]), st("gray_concrete", &[]), st("glass", &[]), st("gray_stained_glass", &[])];
    let indices = vec![1, 2, 3, 4, 0, 4, 3, 2, 1, 1, 1, 3];
    let lit = farm(V1_21, &[("main", palette, indices.clone())]);
    let s = scheme(vec![line("smooth_stone", "gray_concrete", None), line("glass", "gray_stained_glass", None)]);
    let (out, _) = apply(&lit, &s, &[]).unwrap();
    let bytes = out.to_bytes().unwrap();
    let back = Litematic::from_bytes(&bytes).unwrap();
    let region = &back.regions().unwrap()[0];
    assert_eq!(region.palette, vec![st("air", &[]), st("gray_concrete", &[]), st("gray_stained_glass", &[])]);
    assert_eq!(codec::bits_for(region.palette.len()), 2);
    assert_eq!(region.block_states, codec::encode(&region.indices(), 2));
    let expected: Vec<BlockState> = indices
        .iter()
        .map(|i| match i {
            0 => st("air", &[]),
            1 | 2 => st("gray_concrete", &[]),
            _ => st("gray_stained_glass", &[]),
        })
        .collect();
    assert_eq!(states(&back)["main"], expected);
}

#[test]
fn untouched_region_is_identical() {
    let a = (vec![st("air", &[]), st("smooth_stone", &[])], vec![0, 1, 1]);
    let b = (vec![st("air", &[]), st("observer", &[("facing", "up"), ("powered", "false")]), st("stone", &[])], vec![1, 2, 0, 2]);
    let lit = farm(V1_21, &[("a", a.0, a.1), ("b", b.0, b.1)]);
    let region_b = |l: &Litematic| match &l.root {
        Value::Compound(r) => match &r["Regions"] {
            Value::Compound(regions) => regions["b"].clone(),
            _ => panic!(),
        },
        _ => panic!(),
    };
    let (out, _) = apply(&lit, &scheme(vec![line("smooth_stone", "gray_concrete", None)]), &[]).unwrap();
    assert_eq!(region_b(&out), region_b(&lit));
    assert_eq!(states(&out)["a"][1], st("gray_concrete", &[]));
}

#[test]
fn unknown_and_modded_sources_untouched() {
    let palette = vec![st("air", &[]), st("create:smooth_stone", &[]), st("smooth_stone", &[])];
    let lit = farm(V1_21, &[("main", palette.clone(), vec![1, 2, 1])]);
    let s = scheme(vec![line("smooth_stone", "not_a_block", None), line("not_a_block_either", "gray_concrete", None)]);
    let (out, p) = apply(&lit, &s, &[]).unwrap();
    assert_eq!(states(&out), states(&lit));
    assert_eq!(p.changes[0].outcome, LineOutcome::KeptMissing { target: "not_a_block".into() });
    assert_eq!(p.changes[0].count, 1); // the modded block is not counted
    assert_eq!(p.changes[1].outcome, LineOutcome::NotPresent);
}

#[test]
fn missing_target_is_kept() {
    let slab = st("smooth_stone_slab", &[("type", "double"), ("waterlogged", "false")]);
    let lit = farm(V1_21, &[("main", vec![st("air", &[]), slab.clone()], vec![1, 1, 0])]);
    let (out, p) = apply(&lit, &scheme(vec![line("smooth_stone_slab", "red_concrete_slab", None)]), &[]).unwrap();
    assert_eq!(states(&out)["main"][0], slab);
    assert_eq!(p.changes[0].outcome, LineOutcome::KeptMissing { target: "red_concrete_slab".into() });
    assert_eq!(p.table_version, "1.21");
}

#[test]
fn fallback_used_when_target_missing() {
    let slab = st("smooth_stone_slab", &[("type", "top"), ("waterlogged", "false")]);
    let lit = farm(V1_21, &[("main", vec![st("air", &[]), slab], vec![1, 0])]);
    let s = scheme(vec![line("smooth_stone_slab", "gray_concrete_slab", Some("deepslate_brick_slab"))]);
    let (out, p) = apply(&lit, &s, &[]).unwrap();
    assert_eq!(states(&out)["main"][0], st("deepslate_brick_slab", &[("type", "top"), ("waterlogged", "false")]));
    assert_eq!(p.changes[0].outcome, LineOutcome::Fallback { target: "deepslate_brick_slab".into() });
    // In 26.3 the concrete slab itself is used.
    let lit = farm(5023, &[("main", vec![st("air", &[]), st("smooth_stone_slab", &[("type", "top"), ("waterlogged", "false")])], vec![1, 0])]);
    let (out, p) = apply(&lit, &s, &[]).unwrap();
    assert_eq!(states(&out)["main"][0].name, "minecraft:gray_concrete_slab");
    assert_eq!(p.changes[0].outcome, LineOutcome::Replaced { target: "gray_concrete_slab".into() });
}

#[test]
fn protected_source_untouched() {
    let lit = farm(V1_21, &[("main", vec![st("air", &[]), st("smooth_stone", &[]), st("glass", &[])], vec![1, 2])]);
    let s = scheme(vec![line("smooth_stone", "gray_concrete", None), line("glass", "gray_stained_glass", None)]);
    let (out, p) = apply(&lit, &s, &["minecraft:smooth_stone".into()]).unwrap();
    let got = &states(&out)["main"];
    assert_eq!(got[0], st("smooth_stone", &[]));
    assert_eq!(got[1], st("gray_stained_glass", &[]));
    assert_eq!(p.changes[0].outcome, LineOutcome::Protected);
}

#[test]
fn noop_scheme_round_trips() {
    let palette = vec![st("air", &[]), st("observer", &[("facing", "up"), ("powered", "false")]), st("stone", &[])];
    let lit = farm(V1_21, &[("main", palette, vec![1, 2, 0, 2, 1])]);
    let (out, p) = apply(&lit, &scheme(vec![line("glass", "gray_stained_glass", None)]), &[]).unwrap();
    let back = Litematic::from_bytes(&out.to_bytes().unwrap()).unwrap();
    assert_eq!(back.regions().unwrap(), lit.regions().unwrap());
    assert_eq!(p.before, p.after);
}

#[test]
fn plan_counts_and_materials() {
    let palette = vec![st("air", &[]), st("smooth_stone", &[]), st("glass", &[]), st("observer", &[("facing", "up"), ("powered", "false")])];
    let lit = farm(V1_21, &[("a", palette.clone(), vec![1, 1, 1, 2, 3]), ("b", palette, vec![2, 2, 1, 0])]);
    let s = scheme(vec![line("smooth_stone", "gray_concrete", None), line("glass", "gray_stained_glass", None)]);
    let p = plan(&lit, &s, &[]).unwrap();
    assert_eq!(p.changes.iter().map(|c| (c.source.as_str(), c.count)).collect::<Vec<_>>(), [("smooth_stone", 4), ("glass", 3)]);
    assert_eq!(p.before.get("minecraft:smooth_stone"), Some(&4));
    assert_eq!(p.after.get("minecraft:smooth_stone"), None);
    assert_eq!(p.after.get("minecraft:gray_concrete"), Some(&4));
    assert_eq!(p.after.get("minecraft:gray_stained_glass"), Some(&3));
    assert_eq!(p.after.get("minecraft:observer"), Some(&1));
    // Planning never changes the file.
    assert_eq!(states(&lit)["a"][0], st("smooth_stone", &[]));
}
