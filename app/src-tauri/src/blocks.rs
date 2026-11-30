//! Which blocks exist in each Minecraft version, with their properties and default states.
//!
//! Generated at dev time from Mojang's data reports by `tools/block_tables.py` and embedded in the
//! app, so recoloring works offline for every version. A table covers its release and the patch
//! releases after it, up to the next table.

use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct BlockInfo {
    /// Property name → allowed values, in the game's order.
    #[serde(rename = "p")]
    pub properties: BTreeMap<String, Vec<String>>,
    /// The default state's properties.
    #[serde(rename = "d")]
    pub defaults: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub struct BlockTable {
    pub version: String,
    #[serde(rename = "dataVersion")]
    pub data_version: i32,
    blocks: HashMap<String, BlockInfo>,
}

impl BlockTable {
    /// `id` with or without the `minecraft:` prefix; other namespaces aren't in the tables.
    pub fn get(&self, id: &str) -> Option<&BlockInfo> {
        let short = match id.split_once(':') {
            Some(("minecraft", rest)) => rest,
            Some(_) => return None,
            None => id,
        };
        self.blocks.get(short)
    }

    pub fn contains(&self, id: &str) -> bool {
        self.get(id).is_some()
    }

    /// All block ids (no namespace), unordered.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.blocks.keys().map(String::as_str)
    }
}

/// The ids (as given) that aren't blocks in the newest version.
pub fn unknown_in_newest(ids: &[String]) -> Vec<String> {
    ids.iter().filter(|id| !newest().contains(id)).cloned().collect()
}

/// A block offered by the scheme editor's search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockChoice {
    /// No namespace, e.g. `smooth_stone_slab`.
    pub id: String,
    pub name: String,
}

/// Blocks of the newest version matching `query` (id or name, case-insensitive; spaces match
/// underscores). Exact matches first, then prefixes, then the rest, each alphabetical.
/// `name_of` gives an English name when one is known; otherwise one is made from the id.
pub fn search(query: &str, limit: usize, name_of: impl Fn(&str) -> Option<String>) -> Vec<BlockChoice> {
    let q = query.trim().to_lowercase().replace(' ', "_");
    let q = q.strip_prefix("minecraft:").unwrap_or(&q).to_string();
    let mut hits: Vec<(u8, BlockChoice)> = newest()
        .ids()
        .filter_map(|id| {
            let name = name_of(id).unwrap_or_else(|| crate::gamedata::label_from_id(id));
            let lname = name.to_lowercase().replace(' ', "_");
            let rank = if q.is_empty() {
                2
            } else if id == q || lname == q {
                0
            } else if id.starts_with(&q) || lname.starts_with(&q) {
                1
            } else if id.contains(&q) || lname.contains(&q) {
                2
            } else {
                return None;
            };
            Some((rank, BlockChoice { id: id.to_string(), name }))
        })
        .collect();
    hits.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.id.cmp(&b.1.id)));
    hits.into_iter().take(limit).map(|(_, c)| c).collect()
}

/// Why a schematic was matched to a table other than its own version's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TableNote {
    /// The file records no Minecraft version.
    UnknownVersion,
    /// The file is older than 1.17, the oldest table.
    OlderThanTables,
}

const EMBEDDED: [&[u8]; 18] = [
    include_bytes!("../data/blocks/1.17.json.gz"),
    include_bytes!("../data/blocks/1.18.json.gz"),
    include_bytes!("../data/blocks/1.19.json.gz"),
    include_bytes!("../data/blocks/1.19.3.json.gz"),
    include_bytes!("../data/blocks/1.19.4.json.gz"),
    include_bytes!("../data/blocks/1.20.json.gz"),
    include_bytes!("../data/blocks/1.20.3.json.gz"),
    include_bytes!("../data/blocks/1.20.5.json.gz"),
    include_bytes!("../data/blocks/1.21.json.gz"),
    include_bytes!("../data/blocks/1.21.2.json.gz"),
    include_bytes!("../data/blocks/1.21.4.json.gz"),
    include_bytes!("../data/blocks/1.21.5.json.gz"),
    include_bytes!("../data/blocks/1.21.6.json.gz"),
    include_bytes!("../data/blocks/1.21.9.json.gz"),
    include_bytes!("../data/blocks/1.21.11.json.gz"),
    include_bytes!("../data/blocks/26.1.json.gz"),
    include_bytes!("../data/blocks/26.2.json.gz"),
    include_bytes!("../data/blocks/26.3.json.gz"),
];

fn decode(gz: &[u8]) -> BlockTable {
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(gz).read_to_end(&mut raw).expect("embedded block table is valid gzip");
    serde_json::from_slice(&raw).expect("embedded block table is valid JSON")
}

/// Every table, oldest first. Decoded on first use.
pub fn tables() -> &'static [BlockTable] {
    static TABLES: OnceLock<Vec<BlockTable>> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut t: Vec<BlockTable> = EMBEDDED.iter().map(|gz| decode(gz)).collect();
        t.sort_by_key(|t| t.data_version);
        t
    })
}

pub fn newest() -> &'static BlockTable {
    tables().last().expect("at least one block table")
}

/// The table for a file's data version: the newest table not newer than the file. Files with no
/// version, or older than the oldest table, use the oldest table and say why.
pub fn table_for(data_version: i32) -> (&'static BlockTable, Option<TableNote>) {
    let all = tables();
    if data_version <= 0 {
        return (&all[0], Some(TableNote::UnknownVersion));
    }
    match all.iter().rev().find(|t| t.data_version <= data_version) {
        Some(t) => (t, None),
        None => (&all[0], Some(TableNote::OlderThanTables)),
    }
}
