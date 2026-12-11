//! The 3D model's heights as a grey picture.

use crate::model3d::relief::Grid;

/// A model's heights as a 16 bit grey picture: white is the highest. The first row of a picture is its top.
pub fn grey_picture(model: &Grid) -> image::ImageBuffer<image::Luma<u16>, Vec<u16>> {
    let finite = || model.data.iter().copied().filter(|z| z.is_finite());
    let low = finite().fold(f32::INFINITY, f32::min);
    let high = finite().fold(f32::NEG_INFINITY, f32::max);
    let range = (high - low).max(1e-9);
    image::ImageBuffer::from_fn(model.nx as u32, model.ny as u32, |x, y| {
        let z = model.data[x as usize + (model.ny - 1 - y as usize) * model.nx];
        let level = if z.is_finite() { (z - low) / range } else { 0.0 };
        image::Luma([(level.clamp(0.0, 1.0) * 65535.0) as u16])
    })
}
