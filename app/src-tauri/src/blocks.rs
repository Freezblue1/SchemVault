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
