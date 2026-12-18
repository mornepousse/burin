//! What the checks say about a toolpath's shapes outside its sheet's material: left out of the
//! cut, counted as the person drew them (one text is one shape).

use super::{Finding, Level};
use crate::{Doc, Toolpath};
use burin_cam::toolpath::{self, JobSize};

/// What to tell the person about the shapes of `tp` left out, if any: how many, or that all are.
pub fn left_out_note(doc: &Doc, tp: &Toolpath) -> Option<String> {
    let job = doc.sheets().job(tp.sheet as usize);
    let size = JobSize::new(job.width(), job.height(), job.thickness());
    let outlines = toolpath::shapes_outside(&tp.op, &size).len();
    if outlines == 0 {
        return None;
    }
    if toolpath::none_in_material(&tp.op, &size) {
        return Some(toolpath::every_shape_outside());
    }
    // Each drawn shape once, however many outlines it has; outlines whose shape is gone count alone.
    let drawn = doc.vectors.current_paths();
    let shapes = tp
        .op
        .source
        .iter()
        .filter_map(|id| drawn.get(id))
        .filter(|paths| paths.iter().any(|p| toolpath::sticks_out(&tp.op, p, &size)))
        .count();
    let n = if shapes > 0 { shapes } else { outlines };
    Some(tn!(n, "{} shape outside the material is left out.", "{} shapes outside the material are left out.", n))
}

/// The shapes outside the material, said. With all of them out it cuts nothing; moves still there
/// are from before, when the shapes were in it, and would cut outside.
pub fn check_left_out(doc: &Doc, tp: &Toolpath) -> Vec<Finding> {
    let Some(text) = left_out_note(doc, tp) else { return Vec::new() };
    let cuts_outside = tp.off_material(doc.sheets().job(tp.sheet as usize)) && !tp.moves().is_empty();
    vec![Finding { level: if cuts_outside { Level::Danger } else { Level::Check }, toolpath: tp.op.name.clone(), text }]
}
