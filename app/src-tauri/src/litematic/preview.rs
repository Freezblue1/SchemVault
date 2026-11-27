//! Litematica's embedded preview (`Metadata.PreviewImageData`) → PNG.

use std::io::Cursor;

use image::{ImageFormat, Rgba, RgbaImage};

#[derive(Debug, thiserror::Error)]
pub enum PreviewError {
    #[error("preview has {0} pixels, which is not a square image")]
    NotSquare(usize),
    #[error("could not encode PNG: {0}")]
    Encode(#[from] image::ImageError),
}

/// Encode a square image of ARGB pixels as PNG bytes.
pub fn preview_png(argb: &[i32]) -> Result<Vec<u8>, PreviewError> {
    let side = (argb.len() as f64).sqrt() as u32;
    if argb.is_empty() || (side * side) as usize != argb.len() {
        return Err(PreviewError::NotSquare(argb.len()));
    }
    let img = RgbaImage::from_fn(side, side, |x, y| {
        let p = argb[(y * side + x) as usize] as u32;
        Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8])
    });
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png)?;
    Ok(out.into_inner())
}
