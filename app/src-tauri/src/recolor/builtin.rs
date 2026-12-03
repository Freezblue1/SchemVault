//! The built-in schemes: the 16 dye colors, then "Dirt cheap" (cobblestone). They live in code so they
//! can't be edited away and improve with app updates; "Duplicate" makes an editable copy.

use super::{Scheme, SchemeLine};

/// The blocks the user's farms are built with. Built-in schemes replace only these.
pub const SOURCE_PALETTE: [&str; 6] =
    ["glass", "glass_pane", "smooth_stone", "smooth_stone_slab", "stone_brick_stairs", "stone_brick_wall"];

/// Dye colors in the game's order, with display names.
const COLORS: [(&str, &str); 16] = [
    ("white", "White"),
    ("orange", "Orange"),
    ("magenta", "Magenta"),
    ("light_blue", "Light blue"),
    ("yellow", "Yellow"),
    ("lime", "Lime"),
    ("pink", "Pink"),
    ("gray", "Gray"),
    ("light_gray", "Light gray"),
    ("cyan", "Cyan"),
    ("purple", "Purple"),
    ("blue", "Blue"),
    ("brown", "Brown"),
    ("green", "Green"),
    ("red", "Red"),
    ("black", "Black"),
];

fn line(source: &str, target: String, fallback: Option<&str>) -> SchemeLine {
    SchemeLine { source: source.into(), target, fallback: fallback.map(String::from) }
}

/// Concrete slabs and stairs need 26.3. Before that, Gray uses deepslate brick and the other
/// colors leave slabs and stairs as built. Only Gray changes walls (there are no concrete walls).
fn scheme(color: &str, name: &str) -> Scheme {
    let gray = color == "gray";
    let mut lines = vec![
        line("glass", format!("{color}_stained_glass"), None),
        line("glass_pane", format!("{color}_stained_glass_pane"), None),
        line("smooth_stone", format!("{color}_concrete"), None),
        line("smooth_stone_slab", format!("{color}_concrete_slab"), gray.then_some("deepslate_brick_slab")),
        line("stone_brick_stairs", format!("{color}_concrete_stairs"), gray.then_some("deepslate_brick_stairs")),
    ];
    if gray {
        lines.push(line("stone_brick_wall", "deepslate_brick_wall".into(), None));
    }
    Scheme { key: format!("builtin:{color}"), name: name.into(), builtin: true, lines }
}

/// "Dirt cheap": the stone blocks become their cobblestone versions, which exist in every supported
/// version and have the same blast resistance. Glass stays: it's cheap already, and farms use it
/// because mobs can't spawn on it and light passes through.
fn dirt_cheap() -> Scheme {
    Scheme {
        key: "builtin:cobblestone".into(),
        name: "Dirt cheap".into(),
        builtin: true,
        lines: vec![
            line("smooth_stone", "cobblestone".into(), None),
            line("smooth_stone_slab", "cobblestone_slab".into(), None),
            line("stone_brick_stairs", "cobblestone_stairs".into(), None),
            line("stone_brick_wall", "cobblestone_wall".into(), None),
        ],
    }
}

pub fn builtin_schemes() -> Vec<Scheme> {
    let mut all: Vec<Scheme> = COLORS.iter().map(|(c, n)| scheme(c, n)).collect();
    all.push(dirt_cheap());
    all
}

pub fn builtin(key: &str) -> Option<Scheme> {
    let name = key.strip_prefix("builtin:")?;
    if name == "cobblestone" {
        return Some(dirt_cheap());
    }
    COLORS.iter().find(|(c, _)| *c == name).map(|(c, n)| scheme(c, n))
}
