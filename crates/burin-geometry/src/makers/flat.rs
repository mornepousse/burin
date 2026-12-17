//! A piece's geometry as plain data, to be turned, cut in two and made a piece again.

use super::piece::Piece;
use crate::geom::P;

/// What a piece is made of, without its name and its count: the outline anticlockwise and what is inside it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Flat {
    pub(super) outline: Vec<P>,
    pub(super) cuts: Vec<Vec<P>>,
    pub(super) pockets: Vec<(Vec<P>, f64)>,
    pub(super) drills: Vec<(P, f64)>,
    pub(super) engraved: Vec<Vec<P>>,
}

/// A closed line as seen with its two axes swapped: the same shape mirrored, turning the other way round, so the
/// points are taken in the other order to turn as they did.
fn turned(points: &[P]) -> Vec<P> {
    points.iter().rev().map(|p| [p[1], p[0]]).collect()
}

fn swapped(points: &[P]) -> Vec<P> {
    points.iter().map(|p| [p[1], p[0]]).collect()
}

impl Flat {
    /// The geometry of `piece`.
    pub(super) fn of(piece: &Piece) -> Flat {
        Flat {
            outline: piece.outline().to_vec(),
            cuts: piece.cuts().to_vec(),
            pockets: piece.pockets().to_vec(),
            drills: piece.drills().to_vec(),
            engraved: piece.engraved().to_vec(),
        }
    }

    /// The same with its two axes swapped, so what was its height is its width.
    pub(super) fn transposed(&self) -> Flat {
        Flat {
            outline: turned(&self.outline),
            cuts: self.cuts.iter().map(|c| turned(c)).collect(),
            pockets: self.pockets.iter().map(|(p, depth)| (turned(p), *depth)).collect(),
            drills: self.drills.iter().map(|(at, dia)| ([at[1], at[0]], *dia)).collect(),
            engraved: self.engraved.iter().map(|line| swapped(line)).collect(),
        }
    }

    /// The piece called `name` made `copies` times.
    pub(super) fn into_piece(self, name: &'static str, copies: usize) -> Piece {
        let mut piece = Piece::new(name, self.outline);
        for cut in self.cuts {
            piece = piece.with_cut(cut);
        }
        for (pocket, depth) in self.pockets {
            piece = piece.with_pocket(pocket, depth);
        }
        for (at, dia) in self.drills {
            piece = piece.with_drill(at, dia);
        }
        for line in self.engraved {
            piece = piece.with_engraving(line);
        }
        piece.copies(copies)
    }

    /// The lowest and highest along the first axis of the outline.
    pub(super) fn span(&self) -> [f64; 2] {
        let low = self.outline.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        let high = self.outline.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
        [low, high]
    }

    /// How far along the first axis each cut, pocket, hole and engraved line goes, from and to.
    pub(super) fn inner_spans(&self) -> Vec<[f64; 2]> {
        let of = |points: &[P]| {
            let low = points.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
            let high = points.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
            [low, high]
        };
        let mut spans: Vec<[f64; 2]> = self.cuts.iter().map(|c| of(c)).collect();
        spans.extend(self.pockets.iter().map(|(p, _)| of(p)));
        spans.extend(self.drills.iter().map(|(at, dia)| [at[0] - dia / 2.0, at[0] + dia / 2.0]));
        spans.extend(self.engraved.iter().map(|line| of(line)));
        spans
    }

    /// The part of the inner features whose middle is before `at` along the first axis, and the rest.
    pub(super) fn share_inside(&self, at: f64, before: &mut Flat, after: &mut Flat) {
        let first = |points: &[P]| points.iter().map(|p| p[0]).sum::<f64>() / points.len().max(1) as f64 <= at;
        for cut in &self.cuts {
            let side = if first(cut) { &mut *before } else { &mut *after };
            side.cuts.push(cut.clone());
        }
        for (pocket, depth) in &self.pockets {
            let side = if first(pocket) { &mut *before } else { &mut *after };
            side.pockets.push((pocket.clone(), *depth));
        }
        for (hole, dia) in &self.drills {
            let side = if hole[0] <= at { &mut *before } else { &mut *after };
            side.drills.push((*hole, *dia));
        }
        for line in &self.engraved {
            let side = if first(line) { &mut *before } else { &mut *after };
            side.engraved.push(line.clone());
        }
    }
}
