//! One flat piece a model makes.

use crate::geom::P;

/// One flat piece, drawn from its own origin, in mm. Its outline and inner cuts are closed, the
/// outline turning anticlockwise. Its name is English, translated where it is shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    name: &'static str,
    outline: Vec<P>,
    cuts: Vec<Vec<P>>,
    pockets: Vec<(Vec<P>, f64)>,
    drills: Vec<(P, f64)>,
    engraved: Vec<Vec<P>>,
    copies: usize,
}

impl Piece {
    /// One piece with this outline and nothing inside.
    pub fn new(name: &'static str, outline: Vec<P>) -> Piece {
        Piece { name, outline, cuts: Vec::new(), pockets: Vec::new(), drills: Vec::new(), engraved: Vec::new(), copies: 1 }
    }

    /// The same piece with another outline: a handle's bump or notch taken into its top.
    pub(super) fn with_outline(mut self, outline: Vec<P>) -> Piece {
        self.outline = outline;
        self
    }

    /// With a cut-out through the board inside it.
    pub fn with_cut(mut self, inner: Vec<P>) -> Piece {
        self.cuts.push(inner);
        self
    }

    /// With a pocket of this depth in mm: a groove, a housing, a blind hole.
    pub fn with_pocket(mut self, outline: Vec<P>, depth: f64) -> Piece {
        self.pockets.push((outline, depth));
        self
    }

    /// With a hole drilled through, at its centre and of its diameter in mm.
    pub fn with_drill(mut self, at: P, dia: f64) -> Piece {
        self.drills.push((at, dia));
        self
    }

    /// With an open line engraved shallow.
    pub fn with_engraving(mut self, line: Vec<P>) -> Piece {
        self.engraved.push(line);
        self
    }

    /// Made `n` times, once at least.
    pub fn copies(mut self, n: usize) -> Piece {
        self.copies = n.max(1);
        self
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn outline(&self) -> &[P] {
        &self.outline
    }

    pub fn cuts(&self) -> &[Vec<P>] {
        &self.cuts
    }

    pub fn pockets(&self) -> &[(Vec<P>, f64)] {
        &self.pockets
    }

    pub fn drills(&self) -> &[(P, f64)] {
        &self.drills
    }

    pub fn engraved(&self) -> &[Vec<P>] {
        &self.engraved
    }

    /// How many times it is made.
    pub fn count(&self) -> usize {
        self.copies
    }

    /// The width and height of its outline.
    pub fn size(&self) -> [f64; 2] {
        if self.outline.is_empty() {
            return [0.0, 0.0];
        }
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for p in &self.outline {
            for axis in 0..2 {
                lo[axis] = lo[axis].min(p[axis]);
                hi[axis] = hi[axis].max(p[axis]);
            }
        }
        [hi[0] - lo[0], hi[1] - lo[1]]
    }
}
