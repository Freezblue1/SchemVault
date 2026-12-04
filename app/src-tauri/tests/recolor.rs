use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use fastnbt::{LongArray, Value};
use schematic_vault_lib::blocks::{tables, BlockTable};
use schematic_vault_lib::litematic::codec;
use schematic_vault_lib::litematic::{BlockState, Litematic};
use schematic_vault_lib::recolor::traits;
use schematic_vault_lib::recolor::{apply, builtin, builtin_schemes, map_state, merge_plans, part_file_name, plan, LineOutcome, Scheme, SchemeLine, Trait, Warning, SOURCE_PALETTE};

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

// ---- built-in schemes and the done line ----

const COLORS: [&str; 16] = [
    "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple", "blue",
    "brown", "green", "red", "black",
];

#[test]
fn sixteen_builtins_with_expected_lines() {
    let all = builtin_schemes();
    assert_eq!(all[..16].iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), COLORS.map(|c| format!("builtin:{c}")));
    assert_eq!(all.len(), 17);
    assert_eq!(all[3].name, "Light blue");
    assert!(all.iter().all(|s| s.builtin));
    assert_eq!(SOURCE_PALETTE, ["glass", "glass_pane", "smooth_stone", "smooth_stone_slab", "stone_brick_stairs", "stone_brick_wall"]);
    let gray = builtin("builtin:gray").unwrap();
    assert_eq!(
        gray.lines,
        vec![
            line("glass", "gray_stained_glass", None),
            line("glass_pane", "gray_stained_glass_pane", None),
            line("smooth_stone", "gray_concrete", None),
            line("smooth_stone_slab", "gray_concrete_slab", Some("deepslate_brick_slab")),
            line("stone_brick_stairs", "gray_concrete_stairs", Some("deepslate_brick_stairs")),
            line("stone_brick_wall", "deepslate_brick_wall", None),
        ]
    );
    let red = builtin("builtin:red").unwrap();
    assert_eq!(red.lines.len(), 5);
    assert!(red.lines.iter().all(|l| l.fallback.is_none()));
    assert!(builtin("builtin:quartz").is_none());
}

#[test]
fn builtin_targets_exist() {
    let (old, new) = (table("1.17"), table("26.3"));
    for s in builtin_schemes() {
        for l in &s.lines {
            assert!(new.contains(&l.target), "{} in 26.3", l.target);
            if let Some(fb) = &l.fallback {
                assert!(old.contains(fb), "{fb} in 1.17");
            }
            if !l.target.ends_with("_slab") && !l.target.ends_with("_stairs") {
                assert!(old.contains(&l.target), "{} in 1.17", l.target);
            }
        }
    }
}

/// Every state of the six source blocks, plus functional blocks that must never change.
fn test_farm_palette() -> Vec<BlockState> {
    let mut p = vec![st("air", &[]), st("glass", &[]), st("smooth_stone", &[])];
    for ty in ["top", "bottom", "double"] {
        for wl in ["true", "false"] {
            p.push(st("smooth_stone_slab", &[("type", ty), ("waterlogged", wl)]));
        }
    }
    for facing in ["north", "south", "west", "east"] {
        for half in ["top", "bottom"] {
            for shape in ["straight", "inner_left", "inner_right", "outer_left", "outer_right"] {
                for wl in ["true", "false"] {
                    p.push(st("stone_brick_stairs", &[("facing", facing), ("half", half), ("shape", shape), ("waterlogged", wl)]));
                }
            }
        }
    }
    for (e, n, s, w, up, wl) in [
        ("none", "low", "tall", "none", "true", "false"),
        ("tall", "tall", "tall", "tall", "false", "true"),
        ("low", "none", "low", "none", "true", "false"),
    ] {
        p.push(st("stone_brick_wall", &[("east", e), ("north", n), ("south", s), ("west", w), ("up", up), ("waterlogged", wl)]));
    }
    for (e, n, s, w, wl) in [("true", "false", "true", "false", "false"), ("false", "true", "false", "true", "true"), ("false", "false", "false", "false", "false")] {
        p.push(st("glass_pane", &[("east", e), ("north", n), ("south", s), ("waterlogged", wl), ("west", w)]));
    }
    p.push(st("observer", &[("facing", "up"), ("powered", "false")]));
    p.push(st("redstone_wire", &[("east", "side"), ("north", "none"), ("power", "0"), ("south", "none"), ("west", "side")]));
    p.push(st("white_stained_glass", &[]));
    p.push(st("stone_bricks", &[]));
    p.push(st("smooth_quartz_slab", &[("type", "top"), ("waterlogged", "false")]));
    p
}

fn test_farm(data_version: i32) -> (Vec<BlockState>, Litematic) {
    let palette = test_farm_palette();
    let indices: Vec<u32> = (0..palette.len() as u32).collect();
    let lit = farm(data_version, &[("farm", palette.clone(), indices)]);
    (palette, lit)
}

/// What the Gray scheme must turn `s` into, with `slab_stairs` as the slab/stairs material.
fn gray_expected(s: &BlockState, slab_stairs: &str) -> BlockState {
    let renamed = |name: &str| BlockState { name: format!("minecraft:{name}"), properties: s.properties.clone() };
    match s.name.trim_start_matches("minecraft:") {
        "glass" => st("gray_stained_glass", &[]),
        "smooth_stone" => st("gray_concrete", &[]),
        "glass_pane" => renamed("gray_stained_glass_pane"),
        "smooth_stone_slab" => renamed(&format!("{slab_stairs}_slab")),
        "stone_brick_stairs" => renamed(&format!("{slab_stairs}_stairs")),
        "stone_brick_wall" => renamed("deepslate_brick_wall"),
        _ => s.clone(),
    }
}

fn check_gray(data_version: i32, slab_stairs: &str) {
    let (palette, lit) = test_farm(data_version);
    let (out, p) = apply(&lit, &builtin("builtin:gray").unwrap(), &[]).unwrap();
    let back = Litematic::from_bytes(&out.to_bytes().unwrap()).unwrap();
    let got = &states(&back)["farm"];
    assert_eq!(got.len(), palette.len());
    for (before, after) in palette.iter().zip(got) {
        assert_eq!(after, &gray_expected(before, slab_stairs), "from {before:?}");
    }
    assert!(p.changes.iter().all(|c| !matches!(c.outcome, LineOutcome::KeptMissing { .. } | LineOutcome::NotPresent)));
}

#[test]
fn gray_on_test_farm_26_3() {
    check_gray(5023, "gray_concrete");
}

#[test]
fn gray_on_test_farm_1_21() {
    check_gray(V1_21, "deepslate_brick");
}

#[test]
fn red_on_1_21_keeps_slabs_stairs_walls() {
    let (palette, lit) = test_farm(V1_21);
    let (out, p) = apply(&lit, &builtin("builtin:red").unwrap(), &[]).unwrap();
    let got = &states(&out)["farm"];
    for (before, after) in palette.iter().zip(got) {
        let name = before.name.trim_start_matches("minecraft:");
        let expected = match name {
            "glass" => st("red_stained_glass", &[]),
            "smooth_stone" => st("red_concrete", &[]),
            "glass_pane" => BlockState { name: "minecraft:red_stained_glass_pane".into(), properties: before.properties.clone() },
            _ => before.clone(),
        };
        assert_eq!(after, &expected);
    }
    let kept: Vec<&str> = p.changes.iter().filter(|c| matches!(c.outcome, LineOutcome::KeptMissing { .. })).map(|c| c.source.as_str()).collect();
    assert_eq!(kept, ["smooth_stone_slab", "stone_brick_stairs"]);
}

#[test]
fn dirt_cheap_builtin_uses_only_cobblestone() {
    let all = builtin_schemes();
    let cheap = all.last().unwrap();
    assert_eq!((cheap.key.as_str(), cheap.name.as_str(), cheap.builtin), ("builtin:cobblestone", "Dirt cheap", true));
    assert_eq!(
        cheap.lines,
        vec![
            line("smooth_stone", "cobblestone", None),
            line("smooth_stone_slab", "cobblestone_slab", None),
            line("stone_brick_stairs", "cobblestone_stairs", None),
            line("stone_brick_wall", "cobblestone_wall", None),
        ]
    );
    assert_eq!(builtin("builtin:cobblestone").as_ref(), Some(cheap));
}

fn check_dirt_cheap(data_version: i32) {
    let (palette, lit) = test_farm(data_version);
    let (out, p) = apply(&lit, &builtin("builtin:cobblestone").unwrap(), &[]).unwrap();
    let back = Litematic::from_bytes(&out.to_bytes().unwrap()).unwrap();
    let got = &states(&back)["farm"];
    for (before, after) in palette.iter().zip(got) {
        let renamed = |name: &str| BlockState { name: format!("minecraft:{name}"), properties: before.properties.clone() };
        let expected = match before.name.trim_start_matches("minecraft:") {
            "smooth_stone" => renamed("cobblestone"),
            "smooth_stone_slab" => renamed("cobblestone_slab"),
            "stone_brick_stairs" => renamed("cobblestone_stairs"),
            "stone_brick_wall" => renamed("cobblestone_wall"),
            // Glass and panes stay: they're cheap already, and farms rely on them for spawning and light.
            _ => before.clone(),
        };
        assert_eq!(after, &expected, "{data_version}: from {before:?}");
    }
    assert!(p.changes.iter().all(|c| !matches!(c.outcome, LineOutcome::KeptMissing { .. } | LineOutcome::Fallback { .. })));
    assert!(p.changes.iter().all(|c| c.warnings.is_empty()), "{:?}", p.changes);
}

#[test]
fn dirt_cheap_on_test_farm_every_version() {
    check_dirt_cheap(2730); // 1.17.1
    check_dirt_cheap(V1_21);
    check_dirt_cheap(5023); // 26.3
}

// ---- farm-relevant warnings ----

fn warnings_for(source: BlockState, target: &str) -> Vec<Warning> {
    let short = source.name.trim_start_matches("minecraft:").to_string();
    let lit = farm(V1_21, &[("main", vec![st("air", &[]), source], vec![1])]);
    let p = plan(&lit, &scheme(vec![line(&short, target, None)]), &[]).unwrap();
    p.changes[0].warnings.clone()
}

#[test]
fn smooth_stone_to_concrete_warns_blast() {
    assert_eq!(
        warnings_for(st("smooth_stone", &[]), "gray_concrete"),
        vec![Warning::Changes { what: Trait::BlastResistance, from: "6".into(), to: "1.8".into() }]
    );
}

#[test]
fn glass_to_stained_glass_no_warning() {
    assert!(warnings_for(st("glass", &[]), "gray_stained_glass").is_empty());
    let pane = st("glass_pane", &[("east", "true"), ("north", "false"), ("south", "false"), ("waterlogged", "false"), ("west", "true")]);
    assert!(warnings_for(pane, "gray_stained_glass_pane").is_empty());
    let wall = st("stone_brick_wall", &[("east", "low"), ("north", "none"), ("south", "none"), ("up", "true"), ("waterlogged", "false"), ("west", "low")]);
    assert!(warnings_for(wall, "deepslate_brick_wall").is_empty());
}

#[test]
fn bottom_slab_to_top_slab_spawning() {
    let bottom = traits::of(&st("smooth_stone_slab", &[("type", "bottom"), ("waterlogged", "false")])).unwrap();
    let top = traits::of(&st("smooth_stone_slab", &[("type", "top"), ("waterlogged", "false")])).unwrap();
    assert!(!bottom.spawnable && top.spawnable);
    assert!(bottom.transparent && top.transparent);
    let upside_down = traits::of(&st("stone_brick_stairs", &[("facing", "east"), ("half", "top"), ("shape", "straight"), ("waterlogged", "false")])).unwrap();
    assert!(upside_down.spawnable);
    // A bottom slab turned into a full block becomes spawnable and stops letting light through.
    let w = warnings_for(st("smooth_stone_slab", &[("type", "bottom"), ("waterlogged", "false")]), "stone");
    assert_eq!(
        w,
        vec![
            Warning::Changes { what: Trait::Spawning, from: "no".into(), to: "yes".into() },
            Warning::Changes { what: Trait::Transparency, from: "yes".into(), to: "no".into() },
        ]
    );
}

#[test]
fn unknown_target_not_checked() {
    assert_eq!(warnings_for(st("smooth_stone", &[]), "dirt"), vec![Warning::NotChecked { block: "dirt".into() }]);
}

#[test]
fn light_and_slipperiness_changes() {
    let w = warnings_for(st("smooth_stone", &[]), "sea_lantern");
    assert!(w.contains(&Warning::Changes { what: Trait::Light, from: "0".into(), to: "15".into() }));
    let w = warnings_for(st("smooth_stone", &[]), "packed_ice");
    assert!(w.contains(&Warning::Changes { what: Trait::Slipperiness, from: "no".into(), to: "yes".into() }));
}

#[test]
fn gray_plan_warnings() {
    let blast_sources = |dv: i32| {
        let (_, lit) = test_farm(dv);
        let p = plan(&lit, &builtin("builtin:gray").unwrap(), &[]).unwrap();
        for c in &p.changes {
            assert!(c.warnings.iter().all(|w| matches!(w, Warning::Changes { what: Trait::BlastResistance, .. })), "{c:?}");
        }
        p.changes.iter().filter(|c| !c.warnings.is_empty()).map(|c| c.source.clone()).collect::<Vec<_>>()
    };
    assert_eq!(blast_sources(V1_21), ["smooth_stone"]);
    assert_eq!(blast_sources(5023), ["smooth_stone", "smooth_stone_slab", "stone_brick_stairs"]);
}

// ---- farms with several parts ----

#[test]
fn merge_plans_sums_and_keeps_first_outcome() {
    let red = builtin("builtin:red").unwrap();
    let old = plan(&test_farm(V1_21).1, &red, &[]).unwrap();
    let new = plan(&test_farm(5023).1, &red, &[]).unwrap();
    let slab = |p: &schematic_vault_lib::recolor::RecolorPlan| {
        p.changes.iter().find(|c| c.source == "smooth_stone_slab").unwrap().clone()
    };
    assert!(matches!(slab(&old).outcome, LineOutcome::KeptMissing { .. }));
    assert!(matches!(slab(&new).outcome, LineOutcome::Replaced { .. }));

    let merged = merge_plans(vec![old.clone(), new.clone()]);
    assert_eq!(merged.table_version, old.table_version);
    assert_eq!(merged.changes.iter().map(|c| c.source.as_str()).collect::<Vec<_>>(), old.changes.iter().map(|c| c.source.as_str()).collect::<Vec<_>>());
    assert_eq!(slab(&merged).count, slab(&old).count + slab(&new).count);
    assert_eq!(slab(&merged).outcome, slab(&old).outcome);
    // Warnings that both parts have appear once.
    let stone = |p: &schematic_vault_lib::recolor::RecolorPlan| p.changes.iter().find(|c| c.source == "smooth_stone").unwrap().warnings.clone();
    assert_eq!(stone(&merged), stone(&old));
    for (k, v) in &merged.before {
        assert_eq!(*v, old.before.get(k).unwrap_or(&0) + new.before.get(k).unwrap_or(&0), "{k}");
    }
    for (k, v) in &merged.after {
        assert_eq!(*v, old.after.get(k).unwrap_or(&0) + new.after.get(k).unwrap_or(&0), "{k}");
    }
    // The other way round, the first part with slabs decides.
    assert!(matches!(slab(&merge_plans(vec![new, old])).outcome, LineOutcome::Replaced { .. }));
}

#[test]
fn merge_plans_takes_the_outcome_from_a_part_that_has_the_block() {
    let red = builtin("builtin:red").unwrap();
    let glass_only = farm(5023, &[("a", vec![st("air", &[]), st("glass", &[])], vec![1])]);
    let full = plan(&test_farm(5023).1, &red, &[]).unwrap();
    let merged = merge_plans(vec![plan(&glass_only, &red, &[]).unwrap(), full]);
    let slab = merged.changes.iter().find(|c| c.source == "smooth_stone_slab").unwrap();
    assert!(matches!(slab.outcome, LineOutcome::Replaced { .. }), "{:?}", slab.outcome);
}

#[test]
fn part_file_names_are_file_safe() {
    assert_eq!(part_file_name("Gold Farm", "Nether: top/bottom", "Gray"), "Gold Farm - Nether_ top_bottom (Gray).litematic");
    assert_eq!(part_file_name("Gold Farm", "Overworld", "Dirt cheap"), "Gold Farm - Overworld (Dirt cheap).litematic");
}
