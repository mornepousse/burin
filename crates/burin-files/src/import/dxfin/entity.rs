//! One entity of a DXF drawing: its code/value pairs, and the lines it draws.

use super::hatch::hatch_outlines;
use super::polyline::{is_mesh, polyline_path};
use super::round;
use super::spline::dxf_spline;
use super::writing::{line_text, paragraph};
use crate::import::{Budget, ImportedText, LeftOut};
use burin_geometry::geom::{Path, P};

/// What a pair costs to go through besides its value, in bytes: its code and its place.
const PAIR_WEIGHT: usize = 8;

/// One entity: its kind and its code/value pairs (a POLYLINE with its VERTEX pairs after it).
pub(super) struct Entity<'a> {
    pub(super) kind: &'a str,
    pub(super) fields: Vec<(i32, &'a str)>,
    /// How much going through it once costs, in bytes of the file: its pairs.
    pub(super) weight: usize,
}

impl Entity<'_> {
    pub(super) fn text(&self, code: i32) -> Option<&str> {
        self.fields.iter().find(|f| f.0 == code).map(|f| f.1)
    }
    pub(super) fn num(&self, code: i32, default: f64) -> f64 {
        self.text(code).and_then(|v| v.trim().parse().ok()).unwrap_or(default)
    }
    /// Whether it is drawn on the underside of the page (extrusion 0, 0, -1).
    pub(super) fn seen_from_below(&self) -> bool {
        self.num(230, 1.0) < 0.0
    }
}

/// A block: its base point and what it holds.
pub(super) struct Block<'a> {
    pub(super) base: P,
    pub(super) entities: Vec<Entity<'a>>,
}

/// The entity starting at pair `i` (a 0 code), and where the next one starts.
pub(super) fn entity_at<'a>(pairs: &[(i32, &'a str)], i: usize) -> (Entity<'a>, usize) {
    let kind = pairs[i].1;
    let mut j = i + 1;
    while j < pairs.len() {
        let (c, v) = pairs[j];
        // A POLYLINE goes on through its VERTEX records to SEQEND.
        if c == 0 && !(kind == "POLYLINE" && v == "VERTEX") {
            break;
        }
        j += 1;
    }
    let fields = pairs[i + 1..j].to_vec();
    if kind == "POLYLINE" && pairs.get(j).is_some_and(|p| p.0 == 0 && p.1 == "SEQEND") {
        // SEQEND has its own pairs (its layer): skipped with it.
        j += 1;
        while j < pairs.len() && pairs[j].0 != 0 {
            j += 1;
        }
    }
    let weight = fields.iter().map(|f| PAIR_WEIGHT + f.1.len()).sum::<usize>() + PAIR_WEIGHT;
    (Entity { kind, fields, weight }, j)
}

/// What an entity of the drawing gives.
pub(super) enum Drawn {
    Lines(Vec<Path>),
    /// A text, on no layer yet.
    Text(Box<ImportedText>),
    LeftOut(LeftOut),
    /// Something that never shows as a line: the window of a printed page, the end of a list.
    Nothing,
}

/// An entity's own lines, where it is drawn (before any block's placing), its curves within `sag`,
/// their points taken from `budget` before they are kept: past it, the entity is left out whole.
pub(super) fn entity_paths(e: &Entity, sag: f64, budget: &mut Budget) -> Drawn {
    let drawn = match e.kind {
        // Made side by side or edge by edge, each taken as it comes.
        "LWPOLYLINE" | "POLYLINE" if !is_mesh(e) => {
            let below = e.seen_from_below();
            found(polyline_path(e, sag, budget).map(|path| Path { pts: flipped(path.pts, below), closed: path.closed }))
        }
        "HATCH" => Some(hatch_outlines(&e.fields, sag, budget))
            .filter(|loops| !loops.is_empty())
            .map_or(Drawn::LeftOut(LeftOut::Hatch), Drawn::Lines),
        // One piece, no longer than a curve's most steps: made, then taken before it is kept.
        _ => match one_piece(e, sag) {
            Drawn::Lines(paths) if !budget.take_points(paths.iter().map(|p| p.pts.len()).sum()) => Drawn::Nothing,
            drawn => drawn,
        },
    };
    if budget.is_used_up() {
        return Drawn::LeftOut(LeftOut::TooBig);
    }
    drawn
}

/// Whether an entity of this kind never shows as a line.
pub(super) fn draws_nothing(kind: &str) -> bool {
    matches!(kind, "SEQEND" | "VIEWPORT" | "ATTDEF" | "ENDBLK")
}

/// Lines or a polyline found, or left out.
fn found(path: Option<Path>) -> Drawn {
    path.map_or(Drawn::LeftOut(LeftOut::Other), |path| Drawn::Lines(vec![path]))
}

/// The lines of an entity that is one piece, or what it is when it has none.
fn one_piece(e: &Entity, sag: f64) -> Drawn {
    // Drawn seen from below (extrusion 0, 0, -1): its x is mirrored.
    let below = e.seen_from_below();
    let point = |x: i32| [e.num(x, 0.0), e.num(x + 10, 0.0)];
    let one = |path: Path| Drawn::Lines(vec![path]);
    match e.kind {
        "LINE" => one(Path::open(vec![point(10), point(11)])),
        "CIRCLE" => one(Path::closed(flipped(round::circle(point(10), e.num(40, 0.0), sag), below))),
        "ARC" => {
            let sweep = (e.num(51, 0.0) - e.num(50, 0.0)).rem_euclid(360.0);
            let sweep = if sweep == 0.0 { 360.0 } else { sweep };
            one(Path::open(flipped(round::arc(point(10), e.num(40, 0.0), e.num(50, 0.0), sweep, sag), below)))
        }
        "ELLIPSE" => one(ellipse_path(e, sag)),
        "POLYLINE" if is_mesh(e) => Drawn::LeftOut(LeftOut::Solid),
        "SPLINE" => found(dxf_spline(&e.fields)),
        "ATTRIB" if e.num(70, 0.0) as i64 & 1 == 1 => Drawn::LeftOut(LeftOut::Hidden),
        "TEXT" | "ATTRIB" => written(line_text(e)),
        "MTEXT" => written(paragraph(e)),
        // Four corners, the last two the other way round; or three, the last given twice.
        "SOLID" | "TRACE" => {
            let mut corners = vec![point(10), point(11), point(13), point(12)];
            corners.dedup();
            one(Path::closed(flipped(corners, below)))
        }
        kind => not_drawn(kind),
    }
}

/// A text that has words and a height; left out otherwise.
fn written(text: Option<ImportedText>) -> Drawn {
    match text {
        Some(text) if text.is_sane() => Drawn::Text(Box::new(text)),
        _ => Drawn::LeftOut(LeftOut::Text),
    }
}

/// What an entity that has no lines counts as.
fn not_drawn(kind: &str) -> Drawn {
    if draws_nothing(kind) {
        return Drawn::Nothing;
    }
    Drawn::LeftOut(match kind {
        "RTEXT" | "ARCALIGNEDTEXT" | "ACAD_TABLE" => LeftOut::Text,
        "MPOLYGON" => LeftOut::Hatch,
        "DIMENSION" | "ARC_DIMENSION" | "LARGE_RADIAL_DIMENSION" | "LEADER" | "MULTILEADER" | "MLEADER" | "TOLERANCE" => LeftOut::Dimension,
        "IMAGE" | "WIPEOUT" | "OLEFRAME" | "OLE2FRAME" | "PDFUNDERLAY" | "DGNUNDERLAY" | "DWFUNDERLAY" => LeftOut::Picture,
        "POINT" => LeftOut::Point,
        "3DFACE" | "3DSOLID" | "BODY" | "REGION" | "MESH" | "SURFACE" | "EXTRUDEDSURFACE" | "LOFTEDSURFACE" | "REVOLVEDSURFACE" => {
            LeftOut::Solid
        }
        _ => LeftOut::Other,
    })
}

/// The points mirrored in x when the entity is drawn seen from below.
fn flipped(pts: Vec<P>, below: bool) -> Vec<P> {
    if below {
        pts.into_iter().map(|p| [-p[0], p[1]]).collect()
    } else {
        pts
    }
}

/// An ellipse, or the part of one between two angles. Its centre and long axis are where they
/// are drawn, even seen from below: only the way round changes then.
fn ellipse_path(e: &Entity, sag: f64) -> Path {
    let major = [e.num(11, 0.0), e.num(21, 0.0)];
    let ratio = e.num(40, 1.0) * if e.seen_from_below() { -1.0 } else { 1.0 };
    let minor = [-major[1] * ratio, major[0] * ratio];
    round::ellipse([e.num(10, 0.0), e.num(20, 0.0)], major, minor, e.num(41, 0.0), e.num(42, std::f64::consts::TAU), sag)
}
