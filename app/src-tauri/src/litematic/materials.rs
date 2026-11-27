//! Block states → the items needed to build them, following Litematica's material list
//! for the common cases. Unknown blocks pass through as their own id.

use std::collections::BTreeMap;

use super::model::{palette_counts, BlockState, Region};

/// Blocks that need no item (fluids, air, technical blocks).
const NO_ITEM: &[&str] = &[
    "air", "cave_air", "void_air", "water", "lava", "bubble_column", "piston_head",
    "moving_piston", "fire", "soul_fire", "nether_portal", "end_portal", "end_gateway",
];

/// Blocks whose item has a different id.
const RENAMES: &[(&str, &str)] = &[
    ("redstone_wire", "redstone"),
    ("tripwire", "string"),
    ("wheat", "wheat_seeds"),
    ("carrots", "carrot"),
    ("potatoes", "potato"),
    ("beetroots", "beetroot_seeds"),
    ("cocoa", "cocoa_beans"),
    ("sweet_berry_bush", "sweet_berries"),
    ("melon_stem", "melon_seeds"),
    ("attached_melon_stem", "melon_seeds"),
    ("pumpkin_stem", "pumpkin_seeds"),
    ("attached_pumpkin_stem", "pumpkin_seeds"),
    ("kelp_plant", "kelp"),
    ("cave_vines", "glow_berries"),
    ("cave_vines_plant", "glow_berries"),
    ("farmland", "dirt"),
    ("dirt_path", "dirt"),
];

/// Wall-mounted variants, longest suffix first.
const WALL_SUFFIXES: &[(&str, &str)] = &[
    ("_wall_hanging_sign", "_hanging_sign"),
    ("_wall_sign", "_sign"),
    ("_wall_banner", "_banner"),
    ("_wall_head", "_head"),
    ("_wall_skull", "_skull"),
    ("_wall_fan", "_fan"),
];

/// The item and quantity one block of this state costs, or `None` if it needs no item.
pub fn item_for(state: &BlockState) -> Option<(String, u64)> {
    let (ns, id) = state.name.split_once(':').unwrap_or(("minecraft", &state.name));
    if ns != "minecraft" {
        return Some((state.name.clone(), 1));
    }
    if NO_ITEM.contains(&id) {
        return None;
    }
    // Upper halves of doors and tall plants; beds are counted by their head.
    if state.prop("half") == Some("upper") || state.prop("part") == Some("foot") {
        return None;
    }

    let count_prop = |key: &str| state.prop(key).and_then(|v| v.parse::<u64>().ok()).unwrap_or(1);
    let mut qty = 1;
    if id.ends_with("_slab") && state.prop("type") == Some("double") {
        qty = 2;
    } else if id == "snow" {
        qty = count_prop("layers");
    } else if id == "sea_pickle" {
        qty = count_prop("pickles");
    } else if id == "turtle_egg" {
        qty = count_prop("eggs");
    } else if id == "candle" || id.ends_with("_candle") {
        qty = count_prop("candles");
    }

    let item = if let Some((_, to)) = RENAMES.iter().find(|(from, _)| *from == id) {
        to.to_string()
    } else if let Some((from, to)) = WALL_SUFFIXES.iter().find(|(from, _)| id.ends_with(from)) {
        format!("{}{}", &id[..id.len() - from.len()], to)
    } else if id.ends_with("wall_torch") {
        id.replace("wall_torch", "torch")
    } else {
        id.to_string()
    };
    Some((format!("minecraft:{item}"), qty))
}

/// Item id → count needed, across all regions.
pub fn material_list(regions: &[Region]) -> BTreeMap<String, u64> {
    let mut out = BTreeMap::new();
    for region in regions {
        for (state, count) in region.palette.iter().zip(palette_counts(region)) {
            if count == 0 {
                continue;
            }
            if let Some((item, qty)) = item_for(state) {
                *out.entry(item).or_insert(0) += count * qty;
            }
        }
    }
    out
}
