//! The material's size, origin and sides.

use super::bytes::{f64_at, u32_at};

/// The material as the `MaterialSize` stream gives it: its box, where the origin is, its sides.
pub(super) struct Material {
    /// The file counts in inches.
    pub(super) inches: bool,
    pub(super) min: [f64; 3],
    pub(super) max: [f64; 3],
    pub(super) datum: u32,
    pub(super) job_type: u32,
    pub(super) side_flip: u32,
}

pub(super) fn read_material(size: &[u8]) -> Result<Material, String> {
    let number = |i: usize| f64_at(size, 6 + i * 8);
    let (Some(a), Some(b), Some(c), Some(e), Some(f), Some(g)) = (number(0), number(1), number(2), number(3), number(4), number(5)) else {
        return Err(crate::base::i18n::tr("The material size in this project can't be read.").into());
    };
    let datum = u32_at(size, 54).unwrap_or(0);
    // After the corner come the Z zero, then from version 6 the sides and the flip
    // (version, millimetres, zero on the surface, the box, X/Y zero, Z zero,
    // job type, flip, then each side).
    let version = u32_at(size, 0).unwrap_or(0);
    let (job_type, side_flip) = if version >= 6 { (u32_at(size, 62).unwrap_or(0), u32_at(size, 66).unwrap_or(0)) } else { (0, 0) };
    if !(e > a && f > b && g > c) {
        return Err(crate::base::i18n::tr("The material size in this project can't be read.").into());
    }
    let inches = size.get(4) == Some(&0);
    Ok(Material { inches, min: [a, b, c], max: [e, f, g], datum, job_type, side_flip })
}
