//! A job file made by another program (.crv3d), as a project: its material, layers, shapes, guide
//! lines and toolpaths.

use self::saved_options::saved_group;
use self::toolpaths::{pair_carvings_with_clearing, saved_toolpaths};
use super::{Datum, Doc, Guide, Job, Layer, Prim, Units, MATERIALS};
use burin_base::i18n::tr;
use burin_files::import::crv3d::Project;
use burin_geometry::geom::{self, P};
use std::collections::HashMap;

mod saved_options;
mod toolpaths;

pub use saved_options::kept_moves_follow;

/// What the shapes of a job file leave for its toolpaths and groups to find them by.
pub(super) struct ShapesRead {
    /// The shape each mark of the file became, by the mark.
    pub(super) by_mark: HashMap<[u8; 16], u64>,
    /// The tabs put on each shape, by the shape's id.
    pub(super) tabs_of: HashMap<u64, Vec<P>>,
    /// Shapes with impossible numbers (a damaged file) are left out, and said so.
    impossible: usize,
}

/// The project a job file holds, and how many of its shapes were left out for having impossible
/// coordinates (a damaged file).
pub fn doc_from(p: &Project) -> (Doc, usize) {
    let mut doc = Doc::default();
    // Everything here counts from the sheet's bottom left corner.
    let shift = [-p.min[0], -p.min[1]];
    saved_job(&mut doc.job, p, shift);
    saved_layers(&mut doc, p);
    let shapes = saved_shapes(&mut doc, p, shift);
    saved_toolpaths(&mut doc, p, shift, &shapes);
    pair_carvings_with_clearing(&mut doc, p);
    // Last: toolpaths found their shapes by what each goes by, and still can inside a group.
    for group in &p.groups {
        if let Some(v) = saved_group(&mut doc, &shapes.by_mark, group) {
            doc.vectors.push(v);
        }
    }
    saved_guides(&mut doc, p, shift);
    if !p.notes.is_empty() {
        doc.notes.clone_from(&p.notes);
    }
    saved_look(&mut doc.job, p);
    (doc, shapes.impossible)
}

/// What the file holds that didn't come in, in sentences.
pub fn not_read(p: &Project) -> Vec<String> {
    let mut said = Vec::new();
    if p.inches {
        said.push(tr("This project counts in inches, and its sizes came in as millimetres: check them before cutting anything."));
    }
    if p.has_model {
        said.push(tr("Its 3D model isn't read: only its drawing and its toolpaths came in."));
    }
    if p.job_type == 2 {
        said.push(tr("It is a rotary job, which Burin doesn't have: it opens as a flat one."));
    }
    if p.cut_short {
        said.push(tr("Its groups go beyond what Burin reads: some groups, or the shapes their toolpaths cut, may be missing."));
    }
    said.into_iter().map(str::to_string).collect()
}

/// The material's size, which side is up, and where the machine's zero is.
fn saved_job(j: &mut Job, p: &Project, shift: [f64; 2]) {
    let (w, h) = (p.max[0] - p.min[0], p.max[1] - p.min[1]);
    j.units = Units::Mm;
    j.set_width(w);
    j.set_height(h);
    j.set_thickness(p.max[2] - p.min[2]);
    // Zero at the bottom of the material means the machine bed.
    j.z_on_bed = p.max[2] > 0.0 && p.min[2] >= 0.0;
    // Cut from two sides, and turned over around which axis. A rotary job
    // opens as one side: Burin has no rotary jobs.
    j.two_sided = p.job_type == 1;
    j.flip_around_y = p.side_flip != 0;
    j.datum = match p.datum {
        1 => Datum::BottomRight,
        2 => Datum::TopRight,
        3 => Datum::TopLeft,
        4 => Datum::Centre,
        _ => Datum::BottomLeft,
    };
    // The machine's zero stays exactly where the file has it, even off the named spot.
    j.set_use_offset(false);
    let named = j.origin();
    let gap = [named[0] - shift[0], named[1] - shift[1]];
    if gap[0].abs() > geom::NEAR || gap[1].abs() > geom::NEAR {
        j.set_use_offset(true);
        j.set_offset(gap);
    }
}

/// The file's layers, each with its name and colour.
fn saved_layers(doc: &mut Doc, p: &Project) {
    if !p.layers.is_empty() {
        doc.layers = p
            .layers
            .iter()
            .map(|l| {
                let mut layer = Layer::named(&l.name);
                // Black reads as the usual ink on the sheet.
                if l.color != [0, 0, 0] {
                    layer.color = l.color;
                }
                layer
            })
            .collect();
    }
}

/// The file's shapes, each on its layer, with the tabs put on them.
fn saved_shapes(doc: &mut Doc, p: &Project, shift: [f64; 2]) -> ShapesRead {
    let mut by_mark: HashMap<[u8; 16], u64> = HashMap::new();
    // The tabs put on each shape, by the shape's id.
    let mut tabs_of: HashMap<u64, Vec<P>> = HashMap::new();
    // Shapes with impossible numbers (a damaged file) are left out, and said so.
    let mut impossible = 0;
    for (i, (layer, outline)) in p.shapes.iter().enumerate() {
        let mut outline = outline.clone();
        for q in &mut outline.pts {
            *q = [q[0] + shift[0], q[1] + shift[1]];
        }
        if !geom::sane(&outline.pts) {
            impossible += 1;
            continue;
        }
        doc.active_layer = *layer;
        // The letters of one text block share its mark: they stay one object.
        let same =
            p.marks.get(i).filter(|m| p.texts.contains(m) && i > 0 && p.marks.get(i - 1) == Some(*m)).and_then(|m| by_mark.get(m).copied());
        if let Some(v) = same.and_then(|id| doc.vectors.iter_mut().find(|v| v.id() == id)) {
            v.paths.push(outline);
            continue;
        }
        let id = doc.add_vector(vec![outline], Prim::Free);
        if let Some(mark) = p.marks.get(i) {
            by_mark.insert(*mark, id);
        }
        if let Some(spots) = p.tabs.get(i).filter(|t| !t.is_empty()) {
            tabs_of.insert(id, spots.iter().map(|q| [q[0] + shift[0], q[1] + shift[1]]).collect::<Vec<_>>());
        }
    }
    doc.active_layer = 0;
    ShapesRead { by_mark, tabs_of, impossible }
}

/// The file's guide lines.
fn saved_guides(doc: &mut Doc, p: &Project, shift: [f64; 2]) {
    // Guide lines: straight up and down, across, or at an angle through their point.
    for g in &p.guides {
        let vertical = g.kind == 1 || g.direction[0].abs() < geom::SAME;
        let across = g.kind == 2 || g.direction[1].abs() < geom::SAME;
        let at = [g.point[0] + shift[0], g.point[1] + shift[1]];
        if vertical {
            doc.guides.push(Guide::straight(true, at[0]));
        } else if across {
            doc.guides.push(Guide::straight(false, at[1]));
        } else if g.direction[0].is_finite() && g.direction[1].is_finite() {
            let mut guide = Guide::straight(false, at[1]);
            guide.pivot = at[0];
            guide.set_angle(g.direction[1].atan2(g.direction[0]).to_degrees());
            doc.guides.push(guide);
        }
    }
}

/// The look of the material in the 3D view.
fn saved_look(job: &mut Job, p: &Project) {
    // The model's look: the nearest wood Burin has, or a solid colour close to the material's
    // (colours chosen for Burin).
    if let Some(look) = &p.look {
        let lower = look.to_lowercase();
        let wood = MATERIALS.iter().position(|m| lower.contains(&m.0.to_lowercase().split(' ').next().unwrap_or("").to_string()));
        let solid = if lower.contains("mdf") {
            Some([196, 160, 118])
        } else if lower.contains("granite") || lower.contains("black") {
            Some([46, 46, 50])
        } else if lower.contains("red") {
            Some([190, 44, 38])
        } else if lower.contains("white") {
            Some([236, 236, 232])
        } else {
            None
        };
        match (wood, solid) {
            (Some(w), _) => job.material = Some(w),
            (None, Some(c)) => {
                job.material = None;
                job.solid = c;
            }
            _ => {}
        }
    }
}
