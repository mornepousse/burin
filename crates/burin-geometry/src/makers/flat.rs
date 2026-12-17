//! A piece's geometry as plain data, to be turned, cut in two and made a piece again.

use super::dovetail::Row;
use super::piece::Piece;
use crate::geom::P;

/// What a piece is made of, without its name and its count: the outline anticlockwise and what is inside it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Flat {
    outline: Vec<P>,
    cuts: Vec<Vec<P>>,
    pockets: Vec<(Vec<P>, f64)>,
    drills: Vec<(P, f64)>,
    engraved: Vec<Vec<P>>,
}

/// How near two lengths may be and be the same, in mm.
const SAME_MM: f64 = 1e-9;

/// A closed line as seen with its two axes swapped: the same shape mirrored, turning the other way round, so the
/// points are taken in the other order to turn as they did.
fn turned(points: &[P]) -> Vec<P> {
    points.iter().rev().map(|p| [p[1], p[0]]).collect()
}

fn swapped(points: &[P]) -> Vec<P> {
    points.iter().map(|p| [p[1], p[0]]).collect()
}

impl Flat {
    /// An outline with nothing inside it.
    fn bare(outline: Vec<P>) -> Flat {
        Flat { outline, cuts: Vec::new(), pockets: Vec::new(), drills: Vec::new(), engraved: Vec::new() }
    }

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

    /// Where the piece's bottom and top are across `band` when they are straight and level through all of it and
    /// nothing else comes into it: no other line of the outline, no cut, pocket, hole or engraving.
    pub(super) fn straight_between(&self, band: [f64; 2]) -> Option<[f64; 2]> {
        let n = self.outline.len();
        let (mut bottom, mut top) = (None, None);
        for k in 0..n {
            let (a, b) = (self.outline[k], self.outline[(k + 1) % n]);
            let (low, high) = (a[0].min(b[0]), a[0].max(b[0]));
            if low >= band[1] || high <= band[0] {
                continue;
            }
            let level = (a[1] - b[1]).abs() < SAME_MM && low <= band[0] && high >= band[1];
            match (level, b[0] > a[0]) {
                (true, true) if bottom.is_none() => bottom = Some(a[1]),
                (true, false) if top.is_none() => top = Some(a[1]),
                _ => return None,
            }
        }
        let meets = self.inner_spans().iter().any(|span| span[0] < band[1] && span[1] > band[0]);
        match (bottom, top) {
            (Some(low), Some(high)) if high > low && !meets => Some([low, high]),
            _ => None,
        }
    }

    /// The points of the outline from number `from` to number `to`, going round, both included.
    fn between(&self, from: usize, to: usize) -> Vec<P> {
        let n = self.outline.len();
        let mut points = Vec::new();
        let mut at = from % n;
        loop {
            points.push(self.outline[at]);
            if at == to % n {
                return points;
            }
            at = (at + 1) % n;
        }
    }

    /// The piece cut at the row: what is before it with the tails, and what is after it with the sockets. Its cuts,
    /// pockets, holes and engravings go to the part they are in.
    pub(super) fn cut_at(&self, row: &Row) -> (Flat, Flat) {
        let n = self.outline.len();
        let tails = row.tails();
        let (foot, head) = (tails[0], tails[tails.len() - 1]);
        let level = |k: usize, y: f64| {
            let (a, b) = (self.outline[k], self.outline[(k + 1) % n]);
            (a[1] - y).abs() < SAME_MM && (b[1] - y).abs() < SAME_MM && a[0].min(b[0]) <= foot[0] && a[0].max(b[0]) >= foot[0]
        };
        let bottom = (0..n).find(|k| level(*k, foot[1]) && self.outline[(k + 1) % n][0] > self.outline[*k][0]);
        let top = (0..n).find(|k| level(*k, head[1]) && self.outline[(k + 1) % n][0] < self.outline[*k][0]);
        let (bottom, top) = (bottom.unwrap_or(0), top.unwrap_or(0));
        let mut before_outline = self.between(top + 1, bottom);
        before_outline.extend(tails);
        let mut after_outline = self.between(bottom + 1, top);
        after_outline.extend(row.sockets());
        let (mut before, mut after) = (Flat::bare(before_outline), Flat::bare(after_outline));
        self.share_inside(foot[0], &mut before, &mut after);
        (before, after)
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
