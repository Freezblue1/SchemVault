//! Farm-relevant block traits, used to warn when a swap changes how a farm behaves.
//!
//! A hand-kept table written as family rules (vanilla values). Blocks it doesn't know return
//! `None`, and the recolor dialog lists them as "not checked" rather than passing them silently.

use crate::litematic::BlockState;

use super::short_id;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Traits {
    /// Hostile mobs can spawn on top of it.
    pub spawnable: bool,
    /// Light passes through it.
    pub transparent: bool,
    pub light: u8,
    pub slippery: bool,
    pub blast: f32,
}

const WOODS: [&str; 12] =
    ["oak", "spruce", "birch", "jungle", "acacia", "dark_oak", "mangrove", "cherry", "bamboo", "crimson", "warped", "pale_oak"];

/// Blast resistance of a building material, by its base name ("stone_brick", "gray_concrete").
fn material_blast(m: &str) -> Option<f32> {
    if m.ends_with("_concrete_powder") {
        return Some(0.5);
    }
    if m.ends_with("_concrete") {
        return Some(1.8);
    }
    if m.ends_with("_wool") {
        return Some(0.8);
    }
    if m.ends_with("_glazed_terracotta") {
        return Some(1.4);
    }
    if m == "terracotta" || m.ends_with("_terracotta") {
        return Some(4.2);
    }
    if m.ends_with("_planks") || WOODS.contains(&m) {
        return Some(3.0);
    }
    Some(match m {
        "stone" | "smooth_stone" | "stone_brick" | "mossy_stone_brick" | "cracked_stone_brick" | "chiseled_stone_brick"
        | "cobblestone" | "mossy_cobblestone" | "andesite" | "polished_andesite" | "diorite" | "polished_diorite"
        | "granite" | "polished_granite" | "deepslate" | "cobbled_deepslate" | "polished_deepslate" | "deepslate_brick"
        | "deepslate_tile" | "smooth_quartz" | "smooth_sandstone" | "smooth_red_sandstone" | "blackstone"
        | "polished_blackstone" | "polished_blackstone_brick" | "nether_brick" | "red_nether_brick" | "purpur"
        | "prismarine" | "prismarine_brick" | "dark_prismarine" | "brick" | "tuff" | "polished_tuff" | "tuff_brick"
        | "resin_brick" => 6.0,
        "mud_brick" => 3.0,
        "end_stone_brick" => 9.0,
        "quartz" | "sandstone" | "red_sandstone" | "cut_sandstone" | "cut_red_sandstone" => 0.8,
        "obsidian" | "crying_obsidian" => 1200.0,
        _ => return None,
    })
}

/// "stone_bricks" → "stone_brick", "quartz_block" → "quartz", "purpur_pillar" → "purpur".
fn base_material(id: &str) -> &str {
    let id = id.strip_suffix("_block").or_else(|| id.strip_suffix("_pillar")).unwrap_or(id);
    if id.ends_with("bricks") || id.ends_with("tiles") {
        &id[..id.len() - 1]
    } else {
        id
    }
}

fn full(blast: f32) -> Traits {
    Traits { spawnable: true, transparent: false, light: 0, slippery: false, blast }
}

pub fn of(state: &BlockState) -> Option<Traits> {
    let id = short_id(&state.name)?;
    let see_through = |blast| Traits { spawnable: false, transparent: true, light: 0, slippery: false, blast };

    if id == "glass" || id.ends_with("_stained_glass") || id == "glass_pane" || id.ends_with("_stained_glass_pane") {
        return Some(see_through(0.3));
    }
    if id == "tinted_glass" {
        return Some(Traits { transparent: false, ..see_through(0.3) });
    }
    let lit = |light, blast| Some(Traits { light, ..full(blast) });
    match id {
        "sea_lantern" | "glowstone" | "ochre_froglight" | "verdant_froglight" | "pearlescent_froglight" => return lit(15, 0.3),
        "shroomlight" | "jack_o_lantern" => return lit(15, 1.0),
        "crying_obsidian" => return lit(10, 1200.0),
        "magma_block" => return lit(3, 0.5),
        "ice" | "frosted_ice" => return Some(Traits { slippery: true, ..see_through(0.5) }),
        "packed_ice" => return Some(Traits { slippery: true, ..full(0.5) }),
        "blue_ice" => return Some(Traits { slippery: true, ..full(2.8) }),
        "slime_block" => return Some(Traits { slippery: true, ..see_through(0.0) }),
        _ => {}
    }

    if let Some(m) = id.strip_suffix("_slab") {
        let blast = material_blast(base_material(m))?;
        let ty = state.prop("type").unwrap_or("bottom");
        return Some(Traits { spawnable: ty != "bottom", transparent: ty != "double", ..full(blast) });
    }
    if let Some(m) = id.strip_suffix("_stairs") {
        let blast = material_blast(base_material(m))?;
        return Some(Traits { spawnable: state.prop("half") == Some("top"), transparent: true, ..full(blast) });
    }
    if let Some(m) = id.strip_suffix("_wall") {
        return Some(see_through(material_blast(base_material(m))?));
    }
    material_blast(base_material(id)).map(full)
}

/// The traits that differ between two states, in a fixed order, as words for the dialog.
pub fn differences(a: &Traits, b: &Traits) -> Vec<(super::Trait, String, String)> {
    use super::Trait::*;
    let yn = |v: bool| if v { "yes" } else { "no" }.to_string();
    let mut out = Vec::new();
    if a.spawnable != b.spawnable {
        out.push((Spawning, yn(a.spawnable), yn(b.spawnable)));
    }
    if a.transparent != b.transparent {
        out.push((Transparency, yn(a.transparent), yn(b.transparent)));
    }
    if a.light != b.light {
        out.push((Light, a.light.to_string(), b.light.to_string()));
    }
    if a.slippery != b.slippery {
        out.push((Slipperiness, yn(a.slippery), yn(b.slippery)));
    }
    if a.blast != b.blast {
        out.push((BlastResistance, a.blast.to_string(), b.blast.to_string()));
    }
    out
}
