//! The parts the toolpaths cut out of the drawing's own lines, and what is cut into each.

use crate::Doc;
use burin_cam::toolpath::{Op, OpKind, Side};
use burin_geometry::geom::regions::{band, loops_of, overlay, Shapes};
use burin_geometry::geom::{self, Path};
use burin_model3d::solid::Removal;
use i_overlay::core::overlay_rule::OverlayRule;

/// The groove a shallow profile or an engraving leaves: a band of the tool's width along the
/// lines, kept to the inside or the outside of the shape for a profile on that side.
fn groove(op: &Op, area: &[Vec<[f64; 2]>]) -> Vec<Vec<[f64; 2]>> {
    let lines: Vec<Vec<[f64; 2]>> =
        op.paths.iter().filter(|p| p.pts.len() >= 2).flat_map(|p| band(&p.pts, p.closed, op.tool.dia)).collect();
    match (op.kind, op.side) {
        (OpKind::Profile, Side::Inside) => loops_of(&overlay(&lines, area, OverlayRule::Intersect)),
        (OpKind::Profile, Side::Outside) => loops_of(&overlay(&lines, area, OverlayRule::Difference)),
        _ => lines,
    }
}

/// The round holes a drilling makes: one of the drill's size at the middle of each shape.
fn drilled_holes(op: &Op) -> Vec<Vec<[f64; 2]>> {
    let r = op.tool.dia / 2.0;
    op.paths
        .iter()
        .filter_map(|p| geom::bbox([p]))
        .map(|(lo, hi)| geom::circle([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0], r))
        .collect()
}

/// Each part with what is cut into it: a part lying inside another one is cut out of it, and
/// only what reaches into a part's box is cut into it.
fn parts_with_their_cuts(parts: &Shapes, removals: &[Removal]) -> Vec<(Shapes, Vec<Removal>)> {
    // A part lying inside another one is cut out of it.
    let inside_point = |shape: &Vec<Vec<[f64; 2]>>| {
        let (a, b) = (shape[0][0], shape[0][1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dy).max(geom::NIL);
        [(a[0] + b[0]) / 2.0 - dy / len * 1e-3, (a[1] + b[1]) / 2.0 + dx / len * 1e-3]
    };
    let contains = |shape: &Vec<Vec<[f64; 2]>>, q: [f64; 2]| {
        geom::inside_even_odd(shape.iter().map(|l| Path::closed(l.clone())).collect::<Vec<_>>().iter(), q)
    };
    let mut out = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let inner: Vec<Vec<[f64; 2]>> = parts
            .iter()
            .enumerate()
            .filter(|(k, other)| {
                *k != i && contains(part, inside_point(other)) && geom::signed_area(&other[0]) < geom::signed_area(&part[0])
            })
            .flat_map(|(_, o)| o.clone())
            .collect();
        let shape = if inner.is_empty() { vec![part.clone()] } else { overlay(&part.clone(), &inner, OverlayRule::Difference) };
        let Some((lo, hi)) = geom::bbox(part.iter().map(|l| Path::closed(l.clone())).collect::<Vec<_>>().iter()) else {
            continue;
        };
        for s in shape {
            // Only what reaches into this part's box is cut into it.
            let mine: Vec<Removal> = removals
                .iter()
                .filter(|r| {
                    r.region
                        .iter()
                        .flatten()
                        .any(|q| q[0] >= lo[0] - 1.0 && q[0] <= hi[0] + 1.0 && q[1] >= lo[1] - 1.0 && q[1] <= hi[1] + 1.0)
                })
                .map(|r| Removal { region: loops_of(&overlay(&r.region, &s, OverlayRule::Intersect)), depth: r.depth })
                .filter(|r| !r.region.is_empty())
                .collect();
            out.push((vec![s], mine));
        }
    }
    out
}

/// The parts the toolpaths cut out, each with what is cut into it, from the drawing's own
/// lines: a part is a shape cut right through on its outside (or along it); what is cut
/// through on the inside, pocketed or drilled through is a hole in it; a pocket is cut flat to
/// its depth, a drilling is a round hole of the drill's size, a shallower profile a groove of
/// the tool's width. V-carves, 3D and textures aren't shapes a CAD program models this way and
/// are left out.
pub(super) fn machined_parts(doc: &Doc) -> Vec<(Shapes, Vec<Removal>)> {
    let (parts, removals) = parts_and_cuts(doc);
    parts_with_their_cuts(&parts, &removals)
}

/// What the toolpaths cut right through on its outside (the parts), and everything else they
/// take away, each with its depth.
fn parts_and_cuts(doc: &Doc) -> (Shapes, Vec<Removal>) {
    let thickness = doc.job.thickness();
    let through = |d: f64| d >= thickness - geom::NEAR;
    let closed =
        |paths: &[Path]| -> Vec<Vec<[f64; 2]>> { paths.iter().filter(|p| p.closed && p.pts.len() >= 3).map(|p| p.pts.clone()).collect() };
    let mut parts: Shapes = Vec::new();
    let mut removals: Vec<Removal> = Vec::new();
    for tp in &doc.toolpaths {
        let op = &tp.op;
        let depth = op.cut_depth;
        let area = loops_of(&overlay(&closed(&op.paths), &[], OverlayRule::Subject));
        match op.kind {
            OpKind::Profile if through(depth) && op.side != Side::Inside => parts.extend(overlay(&area, &[], OverlayRule::Subject)),
            OpKind::Profile if through(depth) => removals.push(Removal { region: area, depth }),
            OpKind::Profile | OpKind::Engrave => removals.push(Removal { region: groove(op, &area), depth }),
            OpKind::Pocket => removals.push(Removal { region: area, depth }),
            OpKind::Drill => removals.push(Removal { region: drilled_holes(op), depth }),
            _ => {}
        }
    }
    (parts, removals)
}
