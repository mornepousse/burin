//! Flat regions, each some closed loops read even-odd, put together, cut from one another, grown
//! and shrunk.

use super::{signed_area, P};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use i_overlay::mesh::float::outline::offset::OutlineOffset;
use i_overlay::mesh::float::stroke::offset::StrokeOffset;
use i_overlay::mesh::float::style::{LineCap, LineJoin, OutlineStyle, StrokeStyle};
pub(crate) use spikes::drop_spikes;

mod spikes;
#[cfg(test)]
mod tests;

/// Coordinates are kept on a grid this fine (in the job's unit), so that the same edge met by two
/// boolean operations comes out at the very same points.
pub(crate) const SNAP_GRID: f64 = 1e-4;

/// The sharpest point a shape grown with sharp corners keeps, in degrees.
const POINTIEST: f64 = 15.0;

/// Shapes: each an outline turning anticlockwise, then its holes turning clockwise.
pub type Shapes = Vec<Vec<Vec<P>>>;

/// `subject` combined with `clip` by `rule`, outlines anticlockwise and holes clockwise.
pub fn overlay(subject: &[Vec<P>], clip: &[Vec<P>], rule: OverlayRule) -> Shapes {
    let shapes: Shapes = snap_loops(subject.to_vec()).overlay(&snap_loops(clip.to_vec()), rule, FillRule::EvenOdd);
    shapes
        .into_iter()
        .map(|shape| {
            snap_loops(shape)
                .into_iter()
                .enumerate()
                .map(|(k, c)| if (signed_area(&c) > 0.0) == (k == 0) { c } else { c.into_iter().rev().collect() })
                .collect::<Vec<_>>()
        })
        .filter(|s: &Vec<Vec<P>>| !s.is_empty() && signed_area(&s[0]) > 0.0)
        .collect()
}

fn snap_loops(loops: Vec<Vec<P>>) -> Vec<Vec<P>> {
    loops
        .into_iter()
        .map(|l| {
            let mut out: Vec<P> = Vec::with_capacity(l.len());
            for p in l {
                let q = [(p[0] / SNAP_GRID).round() * SNAP_GRID, (p[1] / SNAP_GRID).round() * SNAP_GRID];
                if out.last() != Some(&q) {
                    out.push(q);
                }
            }
            while out.len() > 1 && out.first() == out.last() {
                out.pop();
            }
            // No slivers either: a line run out and back would make a wall of no thickness.
            drop_spikes(out)
        })
        .filter(|l| l.len() >= 3 && signed_area(l).abs() > SNAP_GRID * SNAP_GRID * 10.0)
        .collect()
}

/// The region the closed loops enclose (even-odd) shrunk by `inset`, exactly: straight lines stay
/// straight, corners where two offsets meet stay sharp, and the region's inward corners become
/// arcs. Each arc is drawn in pieces no longer than `arc_step` of its radius.
pub(crate) fn shrunk(loops: &[Vec<P>], inset: f64, arc_step: f64) -> Vec<Vec<P>> {
    let region = overlay(loops, &[], OverlayRule::Subject);
    if region.is_empty() {
        return Vec::new();
    }
    let style = OutlineStyle::new(-inset).line_join(LineJoin::Round(arc_step));
    let out: Shapes = region.outline(&style);
    out.into_iter().flatten().filter(|l| l.len() >= 3).collect()
}

/// The region the closed loops enclose (even-odd) grown by `by` all round (shrunk below 0),
/// exactly. Corners left open by that come out `sharp`, or rounded keeping `by` from the old
/// corner, in steps straying no more than `sag` from the round.
pub fn grown(loops: &[Vec<P>], by: f64, sharp: bool, sag: f64) -> Vec<Vec<P>> {
    let region = overlay(loops, &[], OverlayRule::Subject);
    if region.is_empty() || by == 0.0 {
        return loops_of(&region);
    }
    // Points sharper than this many degrees would run out endlessly: those are cut off square.
    let join = if sharp {
        LineJoin::Miter(POINTIEST.to_radians())
    } else {
        LineJoin::Round((2.0 * (1.0 - sag / by.abs()).clamp(0.5, 1.0).acos()).clamp(0.01, 0.4))
    };
    let out: Shapes = region.outline(&OutlineStyle::new(by).line_join(join));
    out.into_iter().flatten().filter(|l| l.len() >= 3).collect()
}

pub fn loops_of(shapes: &Shapes) -> Vec<Vec<P>> {
    shapes.iter().flatten().cloned().collect()
}

/// The band a tool of `width` cuts along a line, round at its ends and corners.
pub fn band(path: &[P], closed: bool, width: f64) -> Vec<Vec<P>> {
    let style = StrokeStyle::new(width).line_join(LineJoin::Round(0.1)).start_cap(LineCap::Round(0.1)).end_cap(LineCap::Round(0.1));
    let shapes: Shapes = path.to_vec().stroke(style, closed);
    loops_of(&overlay(&shapes.into_iter().flatten().collect::<Vec<_>>(), &[], OverlayRule::Subject))
}

/// The union of several regions, each read even-odd on its own: overlapping regions stay
/// removed where they overlap (put together as loops, even-odd would cancel the overlap).
pub fn union_all<'a>(regions: impl IntoIterator<Item = &'a Vec<Vec<P>>>) -> Vec<Vec<P>> {
    let mut acc: Vec<Vec<P>> = Vec::new();
    for r in regions {
        let own = loops_of(&overlay(r, &[], OverlayRule::Subject));
        acc = if acc.is_empty() { own } else { loops_of(&overlay(&acc, &own, OverlayRule::Union)) };
    }
    acc
}
