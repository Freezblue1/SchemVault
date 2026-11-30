//! The 16 built-in color schemes. They live in code so they can't be edited away and improve
//! with app updates; "Duplicate" makes an editable copy.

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

pub fn builtin_schemes() -> Vec<Scheme> {
    COLORS.iter().map(|(c, n)| scheme(c, n)).collect()
}

pub fn builtin(key: &str) -> Option<Scheme> {
    let color = key.strip_prefix("builtin:")?;
    COLORS.iter().find(|(c, _)| *c == color).map(|(c, n)| scheme(c, n))
}
