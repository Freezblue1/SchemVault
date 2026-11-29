//! The whole file as an untyped NBT tree, with typed read-only views over it.
//!
//! Keeping the full tree means tags we don't model (entities, tile entities, pending ticks,
//! future format fields) survive a read → write cycle untouched.

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};

use fastnbt::Value;
use flate2::{read::GzDecoder, write::GzEncoder, Compression};

use super::codec;

#[derive(Debug, thiserror::Error)]
pub enum LitematicError {
    #[error("not a gzip-compressed file")]
    NotGzip(#[source] std::io::Error),
    #[error("invalid NBT data: {0}")]
    Nbt(String),
    #[error("missing or invalid `{0}` tag")]
    Missing(&'static str),
    #[error("could not write file: {0}")]
    Write(String),
}

pub type Result<T> = std::result::Result<T, LitematicError>;

type Compound = HashMap<String, Value>;

#[derive(Debug, Clone)]
pub struct Litematic {
    pub root: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    pub version: i32,
    pub sub_version: Option<i32>,
    /// 0 when the file predates data versions being stored.
    pub data_version: i32,
    pub name: String,
    pub author: String,
    pub description: String,
    /// Absolute extent of all regions.
    pub enclosing_size: [i32; 3],
    pub total_blocks: Option<i64>,
    /// Epoch milliseconds.
    pub time_created: Option<i64>,
    pub time_modified: Option<i64>,
    /// ARGB pixels of a square image.
    pub preview: Option<Vec<i32>>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockState {
    pub name: String,
    pub properties: BTreeMap<String, String>,
}

impl BlockState {
    pub fn prop(&self, key: &str) -> Option<&str> {
        self.properties.get(key).map(String::as_str)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub name: String,
    pub position: [i32; 3],
    /// Signed: the sign gives the direction from `position`.
    pub size: [i32; 3],
    pub palette: Vec<BlockState>,
    pub block_states: Vec<i64>,
}

impl Region {
    pub fn volume(&self) -> usize {
        self.size.iter().map(|s| s.unsigned_abs() as usize).product()
    }

    /// Palette index of every position, in Litematica's `y, z, x` order.
    pub fn indices(&self) -> Vec<u32> {
        codec::decode(&self.block_states, codec::bits_for(self.palette.len()), self.volume())
    }
}

impl Litematic {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let mut raw = Vec::new();
        GzDecoder::new(bytes)
            .read_to_end(&mut raw)
            .map_err(LitematicError::NotGzip)?;
        let root: Value =
            fastnbt::from_bytes(&raw).map_err(|e| LitematicError::Nbt(e.to_string()))?;
        let lit = Self { root };
        let root = lit.compound()?;
        compound(root, "Regions")?;
        compound(root, "Metadata")?;
        Ok(lit)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let raw = fastnbt::to_bytes(&self.root).map_err(|e| LitematicError::Write(e.to_string()))?;
        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        gz.write_all(&raw).map_err(|e| LitematicError::Write(e.to_string()))?;
        gz.finish().map_err(|e| LitematicError::Write(e.to_string()))
    }

    pub fn header(&self) -> Result<Header> {
        let root = self.compound()?;
        let meta = compound(root, "Metadata")?;
        let size = vec3(compound(meta, "EnclosingSize")?).ok_or(LitematicError::Missing("EnclosingSize"))?;
        Ok(Header {
            version: int(root.get("Version")).ok_or(LitematicError::Missing("Version"))? as i32,
            sub_version: int(root.get("SubVersion")).map(|v| v as i32),
            data_version: int(root.get("MinecraftDataVersion")).unwrap_or(0) as i32,
            name: string(meta.get("Name")),
            author: string(meta.get("Author")),
            description: string(meta.get("Description")),
            enclosing_size: size.map(i32::abs),
            total_blocks: int(meta.get("TotalBlocks")),
            time_created: int(meta.get("TimeCreated")),
            time_modified: int(meta.get("TimeModified")),
            preview: match meta.get("PreviewImageData") {
                Some(Value::IntArray(a)) if !a.is_empty() => Some(a.iter().copied().collect()),
                _ => None,
            },
        })
    }

    /// All regions, sorted by name so results are deterministic.
    pub fn regions(&self) -> Result<Vec<Region>> {
        let regions = compound(self.compound()?, "Regions")?;
        let mut names: Vec<&String> = regions.keys().collect();
        names.sort();
        names
            .into_iter()
            .map(|name| {
                let Some(Value::Compound(r)) = regions.get(name) else {
                    return Err(LitematicError::Missing("Regions"));
                };
                let position = vec3(compound(r, "Position")?).ok_or(LitematicError::Missing("Position"))?;
                let size = vec3(compound(r, "Size")?).ok_or(LitematicError::Missing("Size"))?;
                let palette = match r.get("BlockStatePalette") {
                    Some(Value::List(items)) => items.iter().map(block_state).collect::<Result<Vec<_>>>()?,
                    _ => return Err(LitematicError::Missing("BlockStatePalette")),
                };
                let block_states = match r.get("BlockStates") {
                    Some(Value::LongArray(a)) => a.to_vec(),
                    _ => return Err(LitematicError::Missing("BlockStates")),
                };
                Ok(Region { name: name.clone(), position, size, palette, block_states })
            })
            .collect()
    }

    /// Replaces one region's palette and packed block data. Every other tag (entities, tile
    /// entities, ticks, metadata) is left as it was. `block_states` must be packed for
    /// `codec::bits_for(palette.len())`.
    pub fn set_region_blocks(&mut self, region: &str, palette: &[BlockState], block_states: Vec<i64>) -> Result<()> {
        let Value::Compound(root) = &mut self.root else { return Err(LitematicError::Missing("root compound")) };
        let Some(Value::Compound(regions)) = root.get_mut("Regions") else { return Err(LitematicError::Missing("Regions")) };
        let Some(Value::Compound(r)) = regions.get_mut(region) else { return Err(LitematicError::Missing("Regions")) };
        let entries = palette
            .iter()
            .map(|s| {
                let mut c: Compound = HashMap::from([("Name".to_string(), Value::String(s.name.clone()))]);
                if !s.properties.is_empty() {
                    let props = s.properties.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect();
                    c.insert("Properties".into(), Value::Compound(props));
                }
                Value::Compound(c)
            })
            .collect();
        r.insert("BlockStatePalette".into(), Value::List(entries));
        r.insert("BlockStates".into(), Value::LongArray(fastnbt::LongArray::new(block_states)));
        Ok(())
    }

    fn compound(&self) -> Result<&Compound> {
        match &self.root {
            Value::Compound(c) => Ok(c),
            _ => Err(LitematicError::Missing("root compound")),
        }
    }
}

fn compound<'a>(c: &'a Compound, key: &'static str) -> Result<&'a Compound> {
    match c.get(key) {
        Some(Value::Compound(inner)) => Ok(inner),
        _ => Err(LitematicError::Missing(key)),
    }
}

fn int(v: Option<&Value>) -> Option<i64> {
    match v? {
        Value::Byte(n) => Some(*n as i64),
        Value::Short(n) => Some(*n as i64),
        Value::Int(n) => Some(*n as i64),
        Value::Long(n) => Some(*n),
        _ => None,
    }
}

fn string(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

fn vec3(c: &Compound) -> Option<[i32; 3]> {
    Some([int(c.get("x"))? as i32, int(c.get("y"))? as i32, int(c.get("z"))? as i32])
}

fn block_state(v: &Value) -> Result<BlockState> {
    let Value::Compound(c) = v else { return Err(LitematicError::Missing("BlockStatePalette")) };
    let Some(Value::String(name)) = c.get("Name") else { return Err(LitematicError::Missing("Name")) };
    let properties = match c.get("Properties") {
        Some(Value::Compound(p)) => p
            .iter()
            .filter_map(|(k, v)| match v {
                Value::String(s) => Some((k.clone(), s.clone())),
                _ => None,
            })
            .collect(),
        _ => BTreeMap::new(),
    };
    Ok(BlockState { name: name.clone(), properties })
}

const AIR: [&str; 3] = ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"];

pub fn is_air(state: &BlockState) -> bool {
    AIR.contains(&state.name.as_str())
}

/// Number of occurrences of each palette index in a region.
pub fn palette_counts(region: &Region) -> Vec<u64> {
    let mut counts = vec![0u64; region.palette.len()];
    let bits = codec::bits_for(region.palette.len());
    codec::for_each(&region.block_states, bits, region.volume(), |i| {
        if let Some(c) = counts.get_mut(i as usize) {
            *c += 1;
        }
    });
    counts
}

/// Non-air blocks across all regions.
pub fn block_count(regions: &[Region]) -> u64 {
    regions
        .iter()
        .map(|r| {
            palette_counts(r)
                .iter()
                .zip(&r.palette)
                .filter(|(_, s)| !is_air(s))
                .map(|(c, _)| c)
                .sum::<u64>()
        })
        .sum()
}
