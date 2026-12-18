//! A toolpath's shapes that lie outside its material: left out when it is calculated, and said.
//! The shapes stay on the toolpath, so that a bigger material takes them back.

use super::{JobSize, Op, OpKind};
use burin_geometry::geom::{inside_even_odd, Path};
use std::borrow::Cow;

/// How far a shape may stick out of the material and still count as in it, in millimetres: one
/// drawn right on the edge stays.
const ON_THE_EDGE_MM: f64 = 0.01;

/// Where in `op.paths` the shapes are that stick out of the material, even in part. Only the
/// shape's own outline counts: a cutter going past the edge by its radius is not looked at here.
pub fn shapes_outside(op: &Op, job: &JobSize) -> Vec<usize> {
    if !placed_on_material(op.kind) {
        return Vec::new();
    }
    let edge = if op.tool.metric { ON_THE_EDGE_MM } else { ON_THE_EDGE_MM / 25.4 };
    let inside = |p: &[f64; 2]| p[0] >= -edge && p[1] >= -edge && p[0] <= job.width() + edge && p[1] <= job.height() + edge;
    op.paths.iter().enumerate().filter(|(_, path)| !path.pts.iter().all(inside)).map(|(i, _)| i).collect()
}

/// What to tell the person about the shapes left out, if any: how many, or that all are.
pub fn left_out_note(op: &Op, job: &JobSize) -> Option<String> {
    let outside = shapes_outside(op, job).len();
    if outside == 0 {
        None
    } else if none_in_material(op, job) {
        Some(every_shape_outside())
    } else {
        Some(tn!(outside, "{} shape outside the material is left out.", "{} shapes outside the material are left out.", outside))
    }
}

/// Whether every shape of the toolpath is left out, so that it can't be made.
pub fn none_in_material(op: &Op, job: &JobSize) -> bool {
    !shapes_outside(op, job).is_empty() && kept_paths(op, job).is_empty()
}

/// The toolpath to calculate: `op` itself, or a copy without the shapes outside the material.
/// None of its shapes in the material: it can't be made.
pub(super) fn within_material<'a>(op: &'a Op, job: &JobSize) -> Result<Cow<'a, Op>, String> {
    if shapes_outside(op, job).is_empty() {
        return Ok(Cow::Borrowed(op));
    }
    let paths = kept_paths(op, job);
    if paths.is_empty() {
        return Err(every_shape_outside());
    }
    Ok(Cow::Owned(Op { paths, ..op.clone() }))
}

/// The kinds whose shapes are drawn where they are cut. A moulding's profile is a cross-section
/// drawn anywhere, a photo has a picture, and a 3D toolpath works from the model.
fn placed_on_material(kind: OpKind) -> bool {
    !kind.uses_model() && !matches!(kind, OpKind::Moulding | OpKind::Photo)
}

/// The shapes that stay: not those outside, nor the holes inside them, which would otherwise be
/// cut on their own.
fn kept_paths(op: &Op, job: &JobSize) -> Vec<Path> {
    let outside = shapes_outside(op, job);
    let gone: Vec<&Path> = outside.iter().filter_map(|i| op.paths.get(*i)).filter(|p| p.closed).collect();
    let in_one_gone = |path: &Path| path.closed && path.pts.first().is_some_and(|p| gone.iter().any(|g| inside_even_odd([*g], *p)));
    op.paths.iter().enumerate().filter(|(i, path)| !outside.contains(i) && !in_one_gone(path)).map(|(_, path)| path.clone()).collect()
}

/// Said when none of the toolpath's shapes is in the material.
fn every_shape_outside() -> String {
    burin_base::i18n::tr(
        "All its shapes are outside the material, so there is nothing to cut. Make the material bigger, or move the shapes onto it.",
    )
    .into()
}
