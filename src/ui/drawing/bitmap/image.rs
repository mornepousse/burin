//! The decoded pixels of a picture.

use std::path::Path as FilePath;
use std::sync::Arc;

/// Decoded pixels: rows from the top, four bytes each.
#[derive(Clone, Debug)]
pub(crate) struct Image {
    pub w: usize,
    pub h: usize,
    pub rgba: Arc<Vec<u8>>,
}

impl Image {
    pub(crate) fn load(file: &FilePath) -> Result<Image, String> {
        Image::decode(&crate::platform::read(file).map_err(|e| tf!("Could not read this picture: {e}"))?)
    }

    /// The pixels of a picture's file.
    pub(crate) fn decode(bytes: &[u8]) -> Result<Image, String> {
        let decoded = image::load_from_memory(bytes).map_err(|e| tf!("Could not read this picture: {e}"))?.to_rgba8();
        let (w, h) = (decoded.width() as usize, decoded.height() as usize);
        if w == 0 || h == 0 {
            return Err(crate::i18n::tr("This picture is empty.").into());
        }
        Ok(Image { w, h, rgba: Arc::new(decoded.into_raw()) })
    }

    /// The colour of a pixel over a white background.
    pub(crate) fn pixel(&self, x: usize, y: usize) -> [f32; 3] {
        let i = (y * self.w + x) * 4;
        let p = &self.rgba[i..i + 4];
        let a = p[3] as f32 / 255.0;
        [p[0] as f32 * a + 255.0 * (1.0 - a), p[1] as f32 * a + 255.0 * (1.0 - a), p[2] as f32 * a + 255.0 * (1.0 - a)]
    }
}
