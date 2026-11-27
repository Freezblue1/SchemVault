//! Litematica `.litematic` files: NBT tree, typed views, block data codec.
pub mod codec;
pub mod materials;
pub mod model;
pub mod preview;

pub use materials::material_list;
pub use model::{block_count, BlockState, Header, Litematic, LitematicError, Region};
pub use preview::preview_png;
