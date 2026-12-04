//! Recoloring: swaps the blocks a scheme names for other blocks, keeping their properties where
//! the new block has them. Only palette entries change; block positions stay as they are, and
//! entries that end up identical are merged.

mod builtin;
pub mod traits;

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::blocks::{table_for, BlockTable, TableNote};
use crate::litematic::model::palette_counts;
use crate::litematic::{codec, material_list, BlockState, Litematic, LitematicError, Region};

pub use builtin::{builtin, builtin_schemes, SOURCE_PALETTE};

/// One "this block → that block" rule. Ids have no namespace (`smooth_stone`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemeLine {
    pub source: String,
    pub target: String,
    /// Used when `target` doesn't exist in the schematic's version.
    pub fallback: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scheme {
    /// `builtin:<color>` or a user scheme's id.
    pub key: String,
    pub name: String,
    pub builtin: bool,
    pub lines: Vec<SchemeLine>,
}

/// What happened to one source block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LineOutcome {
    Replaced { target: String },
    /// The target doesn't exist in this version; the fallback was used.
    Fallback { target: String },
    /// Neither the target nor a fallback exists in this version; blocks kept as they are.
    KeptMissing { target: String },
    /// Marked "keep for this farm".
    Protected,
    /// The farm has none of this block.
    NotPresent,
}

/// A farm-relevant property of a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Trait {
    Spawning,
    Transparency,
    Light,
    Slipperiness,
    BlastResistance,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Warning {
    /// The swap changes `what` from `from` to `to` (values in words, e.g. "6" → "1.8").
    Changes { what: Trait, from: String, to: String },
    /// The trait table doesn't know this block, so the swap wasn't checked.
    NotChecked { block: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceChange {
    pub source: String,
    pub count: u64,
    pub outcome: LineOutcome,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecolorPlan {
    /// The block table used, e.g. "1.21".
    pub table_version: String,
    pub table_note: Option<TableNote>,
    /// One per scheme line, in scheme order.
    pub changes: Vec<SourceChange>,
    /// Material lists (item id → count) before and after.
    pub before: BTreeMap<String, u64>,
    pub after: BTreeMap<String, u64>,
}

#[derive(Debug, thiserror::Error)]
pub enum SchemeLookupError {
    #[error("no color scheme with that key")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Db(crate::db::DbError),
}

/// A built-in scheme (`builtin:<color>`) or one of the user's (its id).
pub fn scheme_by_key(key: &str, schemes: &impl crate::db::SchemeRepository) -> Result<Scheme, SchemeLookupError> {
    if let Some(s) = builtin(key) {
        return Ok(s);
    }
    if key.starts_with("builtin:") {
        return Err(SchemeLookupError::NotFound);
    }
    let id = uuid::Uuid::parse_str(key.trim()).map_err(|_| SchemeLookupError::Invalid(format!("not a scheme key: {key}")))?;
    schemes.get(id).map_err(|e| match e {
        crate::db::DbError::NotFound => SchemeLookupError::NotFound,
        other => SchemeLookupError::Db(other),
    })
}

/// Makes `s` usable in a Windows file name: invalid characters become `_`, trailing dots and
/// spaces go. Matches the UI's `defaultRecolorName`.
fn file_safe(s: &str) -> String {
    let replaced: String =
        s.chars().map(|c| if "<>:\"/\\|?*".contains(c) || (c as u32) < 0x20 { '_' } else { c }).collect();
    replaced.trim_end_matches(['.', ' ']).trim().to_string()
}

/// "Iron Farm (Gray).litematic".
pub fn download_name(schematic_name: &str, scheme_name: &str) -> String {
    let name = file_safe(schematic_name);
    let name = if name.is_empty() { "Schematic".to_string() } else { name };
    format!("{name} ({}).litematic", file_safe(scheme_name))
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("{0}")]
    Litematic(#[from] LitematicError),
    #[error("could not write the file: {0}")]
    Io(#[from] std::io::Error),
    #[error("choose a folder outside the library; its files are kept exactly as imported")]
    InsideLibrary,
    /// Saving one part of a multi-part farm failed; the parts before it were written.
    #[error("{part}: {source}")]
    Part { part: String, source: Box<SaveError> },
}

/// "Gold Farm - Nether.litematic": a part of a multi-part farm, as imported.
pub fn part_original_name(farm: &str, part: &str) -> String {
    let farm = file_safe(farm);
    let farm = if farm.is_empty() { "Schematic".to_string() } else { farm };
    format!("{farm} - {}.litematic", file_safe(part))
}

/// "Gold Farm - Nether (Gray).litematic", for one part of a multi-part farm.
pub fn part_file_name(farm: &str, part: &str, scheme_name: &str) -> String {
    let farm = file_safe(farm);
    let farm = if farm.is_empty() { "Schematic".to_string() } else { farm };
    format!("{farm} - {} ({}).litematic", file_safe(part), file_safe(scheme_name))
}

/// One plan for a farm with several parts: counts and material lists summed, each source once (in
/// the first plan's order), its outcome from the first plan that has that block, warnings without repeats.
pub fn merge_plans(plans: Vec<RecolorPlan>) -> RecolorPlan {
    let mut plans = plans.into_iter();
    let Some(mut merged) = plans.next() else {
        return RecolorPlan { table_version: String::new(), table_note: None, changes: Vec::new(), before: BTreeMap::new(), after: BTreeMap::new() };
    };
    for plan in plans {
        for change in plan.changes {
            match merged.changes.iter_mut().find(|c| c.source == change.source) {
                Some(m) => {
                    if m.count == 0 && change.count > 0 {
                        m.outcome = change.outcome.clone();
                    }
                    m.count += change.count;
                    for w in change.warnings {
                        if !m.warnings.contains(&w) {
                            m.warnings.push(w);
                        }
                    }
                }
                None => merged.changes.push(change),
            }
        }
        for (k, v) in plan.before {
            *merged.before.entry(k).or_default() += v;
        }
        for (k, v) in plan.after {
            *merged.after.entry(k).or_default() += v;
        }
    }
    merged
}

/// Recolors every part of a farm into `folder`, one file per part named by [`part_file_name`].
/// Refuses a folder inside `library_dir`. Returns the merged plan and the files written.
pub fn save_parts_to(
    parts: &[(String, Vec<u8>)],
    farm: &str,
    scheme: &Scheme,
    protected: &[String],
    folder: &std::path::Path,
    library_dir: &std::path::Path,
) -> Result<(RecolorPlan, Vec<std::path::PathBuf>), SaveError> {
    let dir = std::fs::canonicalize(folder)?;
    if let Ok(lib) = std::fs::canonicalize(library_dir)
        && dir.starts_with(&lib)
    {
        return Err(SaveError::InsideLibrary);
    }
    let mut plans = Vec::new();
    let mut files = Vec::new();
    for (part, bytes) in parts {
        // The folder as given: canonical paths carry Windows' long-path prefix.
        let dest = folder.join(part_file_name(farm, part, &scheme.name));
        let plan = save_to(bytes, scheme, protected, &dest, library_dir)
            .map_err(|e| SaveError::Part { part: part.clone(), source: Box::new(e) })?;
        plans.push(plan);
        files.push(dest);
    }
    Ok((merge_plans(plans), files))
}

/// Recolors `original` (a .litematic file's bytes) and writes the result to `dest`, through a
/// temp file in the same folder. Refuses any destination inside `library_dir`.
pub fn save_to(
    original: &[u8],
    scheme: &Scheme,
    protected: &[String],
    dest: &std::path::Path,
    library_dir: &std::path::Path,
) -> Result<RecolorPlan, SaveError> {
    let parent = dest.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
    let parent = std::fs::canonicalize(parent)?;
    if let Ok(lib) = std::fs::canonicalize(library_dir)
        && parent.starts_with(&lib)
    {
        return Err(SaveError::InsideLibrary);
    }
    let lit = Litematic::from_bytes(original)?;
    let (out, plan) = apply(&lit, scheme, protected)?;
    let bytes = out.to_bytes()?;
    let file_name = dest.file_name().ok_or_else(|| std::io::Error::other("no file name"))?;
    let tmp = parent.join(format!(".{}.tmp", file_name.to_string_lossy()));
    std::fs::write(&tmp, &bytes)?;
    if let Err(e) = std::fs::rename(&tmp, parent.join(file_name)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(plan)
}

/// `minecraft:stone` / `stone` → `stone`; other namespaces → `None`.
pub(crate) fn short_id(id: &str) -> Option<&str> {
    match id.split_once(':') {
        Some(("minecraft", rest)) => Some(rest),
        Some(_) => None,
        None => Some(id),
    }
}

/// `src` turned into `target`: properties the target also has are copied when the value is
/// allowed there; the rest of the target's properties get their defaults.
pub fn map_state(src: &BlockState, target: &str, table: &BlockTable) -> BlockState {
    let short = short_id(target).unwrap_or(target);
    let mut properties = BTreeMap::new();
    if let Some(info) = table.get(short) {
        for (key, allowed) in &info.properties {
            let value = src
                .properties
                .get(key)
                .filter(|v| allowed.contains(v))
                .or_else(|| info.defaults.get(key));
            if let Some(v) = value {
                properties.insert(key.clone(), v.clone());
            }
        }
    }
    BlockState { name: format!("minecraft:{short}"), properties }
}

/// The plan only; the file isn't changed.
pub fn plan(lit: &Litematic, scheme: &Scheme, protected: &[String]) -> Result<RecolorPlan, LitematicError> {
    run(lit, scheme, protected).map(|(_, p)| p)
}

/// The recolored file and its plan.
pub fn apply(lit: &Litematic, scheme: &Scheme, protected: &[String]) -> Result<(Litematic, RecolorPlan), LitematicError> {
    run(lit, scheme, protected)
}

fn resolve(line: &SchemeLine, table: &BlockTable) -> LineOutcome {
    if table.contains(&line.target) {
        LineOutcome::Replaced { target: line.target.clone() }
    } else if let Some(fb) = line.fallback.as_ref().filter(|f| table.contains(f)) {
        LineOutcome::Fallback { target: fb.clone() }
    } else {
        LineOutcome::KeptMissing { target: line.target.clone() }
    }
}

/// What changes for a farm when `from` becomes `to`.
fn swap_warnings(from: &BlockState, to: &BlockState) -> Vec<Warning> {
    match (traits::of(from), traits::of(to)) {
        (Some(a), Some(b)) => traits::differences(&a, &b)
            .into_iter()
            .map(|(what, from, to)| Warning::Changes { what, from, to })
            .collect(),
        (a, _) => {
            let unknown = if a.is_none() { from } else { to };
            vec![Warning::NotChecked { block: short_id(&unknown.name).unwrap_or(&unknown.name).to_string() }]
        }
    }
}

fn run(lit: &Litematic, scheme: &Scheme, protected: &[String]) -> Result<(Litematic, RecolorPlan), LitematicError> {
    let (table, table_note) = table_for(lit.header()?.data_version);
    let regions = lit.regions()?;
    let protected: HashSet<&str> = protected.iter().filter_map(|p| short_id(p)).collect();

    // Source id → (line index, the block to turn it into, if any).
    let mut targets: HashMap<&str, (usize, Option<String>)> = HashMap::new();
    let mut outcomes = Vec::with_capacity(scheme.lines.len());
    for (i, line) in scheme.lines.iter().enumerate() {
        let source = short_id(&line.source).unwrap_or(&line.source);
        let outcome = if protected.contains(source) { LineOutcome::Protected } else { resolve(line, table) };
        let to = match &outcome {
            LineOutcome::Replaced { target } | LineOutcome::Fallback { target } => Some(target.clone()),
            _ => None,
        };
        targets.entry(source).or_insert((i, to));
        outcomes.push(outcome);
    }

    let mut counts = vec![0u64; scheme.lines.len()];
    let mut warnings: Vec<Vec<Warning>> = vec![Vec::new(); scheme.lines.len()];
    let mut out = lit.clone();
    let mut after_regions = Vec::with_capacity(regions.len());
    for region in &regions {
        let region_counts = palette_counts(region);
        let mut new_palette: Vec<BlockState> = Vec::with_capacity(region.palette.len());
        let mut seen: HashMap<BlockState, u32> = HashMap::new();
        let mut remap = Vec::with_capacity(region.palette.len());
        let mut changed = false;
        for (state, count) in region.palette.iter().zip(&region_counts) {
            let mapped = match short_id(&state.name).and_then(|s| targets.get(s)) {
                Some((line, to)) => {
                    counts[*line] += count;
                    match to {
                        Some(t) => {
                            let mapped = map_state(state, t, table);
                            for w in swap_warnings(state, &mapped) {
                                if !warnings[*line].contains(&w) {
                                    warnings[*line].push(w);
                                }
                            }
                            mapped
                        }
                        None => state.clone(),
                    }
                }
                None => state.clone(),
            };
            changed |= &mapped != state;
            let next = new_palette.len() as u32;
            let index = *seen.entry(mapped.clone()).or_insert_with(|| {
                new_palette.push(mapped);
                next
            });
            remap.push(index);
        }
        if !changed {
            after_regions.push(region.clone());
            continue;
        }
        let indices: Vec<u32> = region.indices().iter().map(|&i| remap.get(i as usize).copied().unwrap_or(0)).collect();
        let block_states = codec::encode(&indices, codec::bits_for(new_palette.len()));
        out.set_region_blocks(&region.name, &new_palette, block_states.clone())?;
        after_regions.push(Region { palette: new_palette, block_states, ..region.clone() });
    }

    let changes = scheme
        .lines
        .iter()
        .zip(outcomes)
        .zip(counts)
        .zip(warnings)
        .map(|(((line, outcome), count), warnings)| SourceChange {
            source: short_id(&line.source).unwrap_or(&line.source).to_string(),
            count,
            outcome: if count == 0 { LineOutcome::NotPresent } else { outcome },
            warnings,
        })
        .collect();
    let plan = RecolorPlan {
        table_version: table.version.clone(),
        table_note,
        changes,
        before: material_list(&regions),
        after: material_list(&after_regions),
    };
    Ok((out, plan))
}
