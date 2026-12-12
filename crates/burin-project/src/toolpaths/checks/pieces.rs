//! What the checks look at in the pieces cut free: those so close that the strip left between
//! them gives way, and those that little holds at the end of their cut.

use super::{Finding, Level};
use crate::{Doc, Job, Toolpath, Units};
use burin_base::i18n::tr;
use burin_cam::toolpath::{cuts_free, trim, OpKind};
use burin_geometry::geom::{bbox, dist2_seg, inside_even_odd, Path, NEAR, P};

/// A strip between two cuts thinner than this many tool diameters breaks while it is cut.
const BREAKS: f64 = 1.0 / 3.0;
/// One thinner than this bends and lets the piece shake.
const BENDS: f64 = 1.0;
/// One thinner than this holds nothing once the rest is cut.
const HOLDS: f64 = 2.0;
/// A piece narrower than this many tool diameters is easily thrown.
const SMALL: f64 = 8.0;

/// A piece a toolpath cuts free.
struct Piece<'a> {
    /// The toolpath's place among those looked at.
    toolpath: usize,
    path: &'a Path,
    lo: P,
    hi: P,
    /// How far from its shape the cut round it reaches.
    reach: f64,
    tabs: bool,
    name: Option<String>,
}

/// Two pieces side by side.
struct Between<'a> {
    a: &'a Piece<'a>,
    b: &'a Piece<'a>,
    /// The strip left between their cuts, below zero when they run into each other.
    strip: f64,
    /// Where they are nearest.
    place: P,
}

/// Everything worth saying about the pieces these toolpaths cut free, when they are cut together.
pub fn check_pieces(doc: &Doc, chosen: &[&Toolpath]) -> Vec<Finding> {
    let pieces: Vec<Piece> =
        chosen.iter().enumerate().filter(|(_, t)| cuts_free(&t.op, doc.job.thickness())).flat_map(|(i, t)| pieces_of(doc, i, t)).collect();
    let mut near = Vec::new();
    for (i, a) in pieces.iter().enumerate() {
        near.extend(pieces[i + 1..].iter().filter_map(|b| between(a, b, chosen)));
    }
    let mut out: Vec<Finding> = near.iter().filter_map(|n| too_close(n, &doc.job, chosen)).collect();
    for (i, t) in chosen.iter().enumerate() {
        let loose = pieces.iter().filter(|p| p.toolpath == i && !p.tabs && is_loose(p, &near, &doc.job, t.op.tool.dia)).count();
        if loose > 0 {
            let text = tn!(loose, "{loose} piece has little to hold it at the end of its cut and could come loose: tick Tabs to hold the part, or fix it down.", "{loose} pieces have little to hold them at the end of their cuts and could come loose: tick Tabs to hold the part, or fix them down.");
            out.push(Finding { level: Level::Check, toolpath: t.op.name.clone(), text });
        }
    }
    out
}

/// The pieces one toolpath cuts free: its closed shapes that aren't holes in another.
fn pieces_of<'a>(doc: &Doc, toolpath: usize, t: &'a Toolpath) -> Vec<Piece<'a>> {
    debug_assert!(t.op.kind == OpKind::Profile);
    let closed: Vec<&Path> = t.op.paths.iter().filter(|p| p.closed && p.pts.len() > 2).collect();
    let outer = |i: usize| !inside_even_odd(closed.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, p)| *p), closed[i].pts[0]);
    let tabs = t.op.tabs && (t.op.tab_count > 0 || !t.op.tab_spots.is_empty());
    let reach = t.op.tool.dia + t.op.allowance;
    (0..closed.len())
        .filter(|i| outer(*i))
        .filter_map(|i| {
            let (lo, hi) = bbox([closed[i]])?;
            Some(Piece { toolpath, path: closed[i], lo, hi, reach, tabs, name: piece_name(doc, t, closed[i]) })
        })
        .collect()
}

/// What the piece with this outline is called, when the person made a piece of it.
fn piece_name(doc: &Doc, t: &Toolpath, outline: &Path) -> Option<String> {
    let at = outline.pts[0];
    let same = |p: &Path| p.pts.iter().any(|q| (q[0] - at[0]).hypot(q[1] - at[1]) < NEAR);
    let shape = doc.vectors.iter().find(|v| t.op.source.contains(&v.id()) && v.paths.iter().any(same))?;
    Some(doc.pieces().name(shape.piece?))
}

/// The strip left between two pieces, when it is thin enough to matter.
fn between<'a>(a: &'a Piece, b: &'a Piece, chosen: &[&Toolpath]) -> Option<Between<'a>> {
    let dia = chosen[a.toolpath].op.tool.dia.max(chosen[b.toolpath].op.tool.dia);
    let most = a.reach + b.reach + HOLDS * dia;
    if (0..2).any(|d| a.lo[d] - b.hi[d] > most || b.lo[d] - a.hi[d] > most) || a.path == b.path {
        return None;
    }
    // One inside the other is cut out of its hole: nothing to hold in between.
    if inside_even_odd([a.path], b.path.pts[0]) || inside_even_odd([b.path], a.path.pts[0]) {
        return None;
    }
    let (gap, place) = nearest(a.path, b.path);
    (gap < most).then_some(Between { a, b, strip: gap - a.reach - b.reach, place })
}

/// How near two outlines come to each other, and where.
fn nearest(a: &Path, b: &Path) -> (f64, P) {
    let one_way = |from: &Path, to: &Path| {
        let to_path = |p: P| to.segments().map(|(s, e)| dist2_seg(p, s, e)).fold(f64::MAX, f64::min);
        from.pts.iter().map(|p| (to_path(*p), *p)).min_by(|x, y| x.0.total_cmp(&y.0)).unwrap_or((f64::MAX, [0.0, 0.0]))
    };
    let (x, y) = (one_way(a, b), one_way(b, a));
    let (d, p) = if x.0 <= y.0 { x } else { y };
    (d.sqrt(), p)
}

/// What to say of two pieces whose strip is too thin.
fn too_close(n: &Between, job: &Job, chosen: &[&Toolpath]) -> Option<Finding> {
    let last = n.a.toolpath.max(n.b.toolpath);
    let dia = chosen[n.a.toolpath].op.tool.dia.max(chosen[n.b.toolpath].op.tool.dia);
    if n.strip >= BENDS * dia {
        return None;
    }
    // With tabs on both, a broken strip doesn't let a piece go.
    let level = if n.strip < BREAKS * dia && !(n.a.tabs && n.b.tabs) { Level::Danger } else { Level::Check };
    let who = match (&n.a.name, &n.b.name) {
        (Some(a), Some(b)) if a != b => tf!("{a} and {b}"),
        _ => tr("Two pieces").to_string(),
    };
    let unit = if job.units == Units::Mm { "mm" } else { "in" };
    let origin = job.origin();
    let (x, y) = (trim(rounded(n.place[0] - origin[0])), trim(rounded(n.place[1] - origin[1])));
    let text = if n.strip <= NEAR {
        tf!("{who} are too close: nothing will be left between them (near X {x} Y {y}). Cutting the second one can push the first, already free, into the tool.")
    } else {
        let strip = trim(rounded(n.strip));
        tf!("{who} are too close: only {strip} {unit} will be left between them (near X {x} Y {y}). Cutting the second one can push the first, already free, into the tool.")
    };
    Some(Finding { level, toolpath: chosen[last].op.name.clone(), text })
}

/// Whether little holds a piece: it is small, or by the edge of the material or another piece.
fn is_loose(p: &Piece, near: &[Between], job: &Job, dia: f64) -> bool {
    let narrow = (p.hi[0] - p.lo[0]).min(p.hi[1] - p.lo[1]);
    let edge = p.lo[0].min(p.lo[1]).min(job.width() - p.hi[0]).min(job.height() - p.hi[1]) - p.reach;
    let beside = |n: &Between| std::ptr::eq(n.a, p) || std::ptr::eq(n.b, p);
    narrow < SMALL * dia || edge < HOLDS * dia || near.iter().any(beside)
}

/// To a hundredth, as it is read.
fn rounded(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
