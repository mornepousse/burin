//! `BoardPicture`: a picture of the person's own as the look of the board in the 3D view, a photo of
//! the real wood say.

use super::{own_bytes, Image};
use crate::base::i18n::tr;
use crate::project::{Job, MATERIALS};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// The look of a board that's its own picture, after those of `MATERIALS`.
pub const OWN_LOOK: usize = MATERIALS.len();
/// The longest side kept of a picture, in pixels: enough for a board on the screen.
const MOST_PIXELS: u32 = 1200;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoardPicture {
    pub name: String,
    #[serde(default, with = "own_bytes")]
    pub data: Option<Arc<Vec<u8>>>,
    /// How wide one picture is on the board. Beyond, it goes on mirrored, with no seam.
    pub wide: f64,
}

impl BoardPicture {
    pub fn key(&self) -> (usize, u64) {
        (self.data.as_ref().map_or(0, |d| Arc::as_ptr(d) as usize), self.wide.to_bits())
    }

    pub fn image(&self) -> Option<Image> {
        Image::decode(self.data.as_ref()?).ok()
    }

    /// The picture from a file, made small enough to go in a project.
    pub fn of(name: String, bytes: &[u8], wide: f64) -> Result<BoardPicture, String> {
        let read = image::load_from_memory(bytes).map_err(|e| tf!("Could not read this picture: {e}"))?;
        let small = if read.width().max(read.height()) > MOST_PIXELS { read.thumbnail(MOST_PIXELS, MOST_PIXELS) } else { read };
        let mut out = std::io::Cursor::new(Vec::new());
        small.to_rgb8().write_to(&mut out, image::ImageFormat::Jpeg).map_err(|e| tf!("Could not read this picture: {e}"))?;
        Ok(BoardPicture { name, data: Some(Arc::new(out.into_inner())), wide })
    }
}

/// What tells a board's picture from another: its bytes, and its width.
pub type BoardKey = Option<(usize, u64)>;

/// The colour of a board's picture at a place, its first copy's bottom left corner at 0, 0.
pub fn board_colour(img: &Image, wide: f32, x: f32, y: f32) -> [f32; 3] {
    let tall = wide * img.h as f32 / img.w as f32;
    // There and back again, from 0 to 1.
    let fold = |t: f32| {
        let t = t.rem_euclid(2.0);
        if t > 1.0 {
            2.0 - t
        } else {
            t
        }
    };
    let (u, v) = (fold(x / wide) * (img.w - 1) as f32, (1.0 - fold(y / tall)) * (img.h - 1) as f32);
    let (ix, iy) = (u as usize, v as usize);
    let (jx, jy) = ((ix + 1).min(img.w - 1), (iy + 1).min(img.h - 1));
    let (tx, ty) = (u - ix as f32, v - iy as f32);
    let at = |x: usize, y: usize| img.pixel(x, y);
    let (a, b, c, d) = (at(ix, iy), at(jx, iy), at(ix, jy), at(jx, jy));
    std::array::from_fn(|k| (a[k] * (1.0 - tx) + b[k] * tx) * (1.0 - ty) + (c[k] * (1.0 - tx) + d[k] * tx) * ty)
}

impl Job {
    /// The name of a look, and whether it's the board's own picture.
    pub fn look_name(&self, look: Option<usize>, plain: &'static str) -> String {
        match (look, &self.picture) {
            (Some(k), Some(p)) if k >= OWN_LOOK => p.name.clone(),
            (Some(k), _) => tr(MATERIALS[k.min(MATERIALS.len() - 1)].0).into(),
            (None, _) => plain.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_looks_like_its_picture_mirrored_beyond_it() {
        // Two pixels: black on the left, white on the right.
        let img = Image { w: 2, h: 1, rgba: Arc::new(vec![0, 0, 0, 255, 255, 255, 255, 255]) };
        let at = |x: f32| board_colour(&img, 4.0, x, 0.5)[0];
        assert!(at(0.0) < 1.0 && at(3.99) > 250.0);
        assert!((at(5.0) - at(3.0)).abs() < 1.0, "it turns back where it ends");
        assert!(at(7.99) < 1.0);
    }
}
