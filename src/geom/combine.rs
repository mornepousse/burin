//! Shapes welded, subtracted and crossed with each other.

use super::{Path, P};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BoolOp {
    Weld,
    Subtract,
    Intersect,
}

/// Combines the shapes: `Subtract` removes `clip` from `subject`.
pub fn boolean(subject: &[Path], clip: &[Path], op: BoolOp) -> Vec<Path> {
    let loops = |paths: &[Path]| -> Vec<Vec<P>> { paths.iter().filter(|p| p.closed && p.pts.len() >= 3).map(|p| p.pts.clone()).collect() };
    let rule = match op {
        BoolOp::Weld => OverlayRule::Union,
        BoolOp::Subtract => OverlayRule::Difference,
        BoolOp::Intersect => OverlayRule::Intersect,
    };
    let shapes = loops(subject).overlay(&loops(clip), rule, FillRule::EvenOdd);
    shapes.into_iter().flatten().map(Path::closed).collect()
}

/// The outlines of what loops all drawn one way, their holes the other way, cover together: how
/// the letters of a font are drawn. Where letters overlap they become one; their insides stay.
pub fn letters_welded(paths: &[Path]) -> Vec<Path> {
    let loops: Vec<Vec<P>> = paths.iter().filter(|p| p.closed && p.pts.len() >= 3).map(|p| p.pts.clone()).collect();
    let shapes = loops.overlay(&Vec::<Vec<P>>::new(), OverlayRule::Subject, FillRule::NonZero);
    shapes.into_iter().flatten().map(Path::closed).collect()
}
