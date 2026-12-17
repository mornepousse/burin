//! The pieces a model of things to make has built, laid on the sheet: each copy its own shapes, in
//! rows from the sheet's corner, on a layer of their own, in the job's unit.

use crate::{Doc, Prim, Units};
use burin_base::formula::MM_PER_INCH;
use burin_base::i18n::tr;
use burin_base::tf;
use burin_geometry::geom::{self, Path, P};
use burin_geometry::makers::{self, Common, Piece};

/// How far apart the pieces are, and from the sheet's edges, in cutter diameters: room for the
/// cutter to go round each one.
const GAP_IN_CUTTERS: f64 = 2.0;
/// How tall a piece's label is, as a share of the piece's narrower side.
const LABEL_HEIGHT: f64 = 0.12;
/// How wide a piece's label may be, as a share of the piece's width.
const LABEL_WIDTH: f64 = 0.6;
/// How close two diameters or depths may be, in the job's unit, and still be cut as one.
const SAME_SIZE: f64 = 1e-9;

/// The pieces of a model, each copy where it goes on the sheet, in the job's unit.
pub struct MakerPieces {
    placed: Vec<Placed>,
    /// Whether they all lie within the sheet.
    fits: bool,
}

/// One copy of a piece where it goes on the sheet.
struct Placed {
    /// Its English name, translated where it is shown.
    name: &'static str,
    /// Its outline, then its cuts through the board.
    cut: Vec<Path>,
    /// Its outline's lower and upper corners, where its label goes.
    room: [P; 2],
    /// Its holes to drill: middle and diameter.
    drills: Vec<(P, f64)>,
    /// Its pockets: outline and depth.
    pockets: Vec<(Path, f64)>,
    /// Its engraved lines.
    engraved: Vec<Path>,
}

/// The shapes the pieces were made of, in the job's unit.
pub struct MadePieces {
    /// One per copy of a piece: its outline, with its cuts through the board.
    pub outlines: Vec<u64>,
    /// By diameter: the circles to drill.
    pub drills: Vec<(f64, Vec<u64>)>,
    /// By depth: the outlines to pocket.
    pub pockets: Vec<(f64, Vec<u64>)>,
    /// The lines to engrave.
    pub engravings: Vec<u64>,
}

impl MakerPieces {
    /// In rows from the sheet's lower left corner, as wide as the sheet, two cutter diameters
    /// apart, each copy laid. The pieces are in mm, and laid in the job's unit.
    pub fn laid_out(pieces: &[Piece], common: &Common, doc: &Doc) -> MakerPieces {
        let scale = if doc.job.units == Units::Mm { 1.0 } else { 1.0 / MM_PER_INCH };
        let gap = scale * if common.cutter() > 0.0 { common.cutter() * GAP_IN_CUTTERS } else { common.thickness() };
        let (width, height) = (doc.job.width(), doc.job.height());
        let mut at = [gap, gap];
        let mut row_height: f64 = 0.0;
        let mut placed = Vec::new();
        let mut fits = true;
        for piece in pieces.iter().flat_map(|p| std::iter::repeat_n(p, p.count())) {
            let [w, h] = piece.size().map(|v| v * scale);
            if at[0] + w + gap > width && at[0] > gap {
                at = [gap, at[1] + row_height + gap];
                row_height = 0.0;
            }
            fits &= at[0] + w + gap <= width && at[1] + h + gap <= height;
            placed.push(Placed::of(piece, at, scale));
            at[0] += w + gap;
            row_height = row_height.max(h);
        }
        MakerPieces { placed, fits }
    }

    /// Whether every piece lies within the sheet.
    pub fn fits(&self) -> bool {
        self.fits
    }

    /// Puts the pieces in the project, on a layer called `layer`. Each copy, its holes, pockets and
    /// engravings make a piece called by its translated name; with `labels`, the name is written in
    /// its middle.
    pub fn add_to(self, doc: &mut Doc, layer: &str, labels: bool) -> MadePieces {
        let layer = doc.layer_called(&[layer]);
        let before = doc.active_layer;
        doc.active_layer = layer;
        let mut made = MadePieces { outlines: Vec::new(), drills: Vec::new(), pockets: Vec::new(), engravings: Vec::new() };
        for placed in self.placed {
            placed.add_to(doc, labels, &mut made);
        }
        doc.active_layer = before;
        made
    }
}

impl Placed {
    /// A copy of `piece` with its outline's lower left corner at `at`, its sizes times `scale`.
    fn of(piece: &Piece, at: P, scale: f64) -> Placed {
        let lo = piece.outline().iter().fold([f64::INFINITY; 2], |lo, p| [lo[0].min(p[0]), lo[1].min(p[1])]);
        // A piece without an outline is laid from its own origin.
        let lo = if lo[0].is_finite() { lo } else { [0.0; 2] };
        let to = |p: &P| [(p[0] - lo[0]) * scale + at[0], (p[1] - lo[1]) * scale + at[1]];
        let moved = |pts: &[P]| pts.iter().map(to).collect::<Vec<P>>();
        let [w, h] = piece.size().map(|v| v * scale);
        Placed {
            name: piece.name(),
            cut: std::iter::once(piece.outline()).chain(piece.cuts().iter().map(Vec::as_slice)).map(|c| Path::closed(moved(c))).collect(),
            room: [at, [at[0] + w, at[1] + h]],
            drills: piece.drills().iter().map(|(c, dia)| (to(c), dia * scale)).collect(),
            pockets: piece.pockets().iter().map(|(o, depth)| (Path::closed(moved(o)), depth * scale)).collect(),
            engraved: piece.engraved().iter().map(|line| Path::open(moved(line))).collect(),
        }
    }

    /// Puts this copy in the project, on the layer worked on, noting its shapes in `made`.
    fn add_to(self, doc: &mut Doc, labels: bool, made: &mut MadePieces) {
        let name = shown_name(self.name);
        let outline = doc.add_vector(self.cut, Prim::Free);
        let mut piece = vec![outline];
        made.outlines.push(outline);
        for (c, dia) in self.drills {
            let circle = Prim::Circle { c, r: dia / 2.0 };
            let hole = doc.add_vector(circle.paths(), circle);
            piece.push(hole);
            by_size(&mut made.drills, dia, hole);
        }
        for (path, depth) in self.pockets {
            let pocket = doc.add_vector(vec![path], Prim::Free);
            piece.push(pocket);
            by_size(&mut made.pockets, depth, pocket);
        }
        for line in self.engraved {
            let engraving = doc.add_vector(vec![line], Prim::Free);
            piece.push(engraving);
            made.engravings.push(engraving);
        }
        if labels {
            let prim = label(&name, self.room);
            piece.push(doc.add_vector(prim.paths(), prim));
        }
        if piece.len() > 1 {
            doc.pieces_mut().make_named(&piece, &name);
        }
    }
}

/// A piece's name in the current language; a part of a split piece is the piece's name and its place: "Side part 1/2".
fn shown_name(name: &'static str) -> String {
    match makers::part_of(name) {
        Some((piece, place)) => tf!("{} part {}", tr(piece), place),
        None => tr(name).to_string(),
    }
}

/// Adds `id` to the list of its size, a new one when no list has that size.
fn by_size(lists: &mut Vec<(f64, Vec<u64>)>, size: f64, id: u64) {
    match lists.iter_mut().find(|(s, _)| (s - size).abs() < SAME_SIZE) {
        Some((_, ids)) => ids.push(id),
        None => lists.push((size, vec![id])),
    }
}

/// The piece's name written in the middle of `room`, as tall as fits.
fn label(text: &str, [lo, hi]: [P; 2]) -> Prim {
    let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
    let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let mut height = w.min(h) * LABEL_HEIGHT;
    let (width, _) = extent(&written(text, [0.0; 2], height));
    if width > w * LABEL_WIDTH {
        height *= w * LABEL_WIDTH / width;
    }
    let (_, centre) = extent(&written(text, [0.0; 2], height));
    written(text, [middle[0] - centre[0], middle[1] - centre[1]], height)
}

/// A text of this height starting at `at`.
fn written(text: &str, at: P, height: f64) -> Prim {
    Prim::Text { at, height, text: text.to_string(), style: Default::default() }
}

/// How wide a shape's drawing is, and its middle.
fn extent(prim: &Prim) -> (f64, P) {
    geom::bbox(&prim.paths()).map_or((0.0, [0.0; 2]), |(lo, hi)| (hi[0] - lo[0], [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]))
}
