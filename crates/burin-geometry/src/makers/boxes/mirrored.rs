//! A piece and its reflection: the two sides of a box that carry a groove on their inside faces. The board is cut
//! from one face, so a groove on the inside of the left side is on the outside of the right one when the same
//! drawing is turned over: the right side is drawn as the left one seen in a mirror.

use crate::geom::P;
use crate::makers::Piece;

/// The piece and its reflection about the vertical middle of its outline, each under its own name, the first
/// as drawn. Every closed line is put back the way round it went, so outlines still go anticlockwise.
pub(super) fn with_reflection(piece: &Piece, name: &'static str, reflected_name: &'static str) -> [Piece; 2] {
    let low = piece.outline().iter().map(|p| p[0]).fold(f64::MAX, f64::min);
    let high = piece.outline().iter().map(|p| p[0]).fold(f64::MIN, f64::max);
    let reflect = |p: &P| [low + high - p[0], p[1]];
    let reflected_loop = |points: &[P]| -> Vec<P> {
        let mut reflected: Vec<P> = points.iter().map(reflect).collect();
        reflected.reverse();
        reflected
    };
    let mut mirror = Piece::new(reflected_name, reflected_loop(piece.outline()));
    for cut in piece.cuts() {
        mirror = mirror.with_cut(reflected_loop(cut));
    }
    for (pocket, depth) in piece.pockets() {
        mirror = mirror.with_pocket(reflected_loop(pocket), *depth);
    }
    for (at, diameter) in piece.drills() {
        mirror = mirror.with_drill(reflect(at), *diameter);
    }
    for line in piece.engraved() {
        mirror = mirror.with_engraving(line.iter().map(reflect).collect());
    }
    [renamed(piece, name), mirror]
}

/// The same piece under another name.
fn renamed(piece: &Piece, name: &'static str) -> Piece {
    let mut copy = Piece::new(name, piece.outline().to_vec());
    for cut in piece.cuts() {
        copy = copy.with_cut(cut.clone());
    }
    for (pocket, depth) in piece.pockets() {
        copy = copy.with_pocket(pocket.clone(), *depth);
    }
    for (at, diameter) in piece.drills() {
        copy = copy.with_drill(*at, *diameter);
    }
    for line in piece.engraved() {
        copy = copy.with_engraving(line.clone());
    }
    copy.copies(piece.count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reflection_has_the_pocket_at_the_other_end_and_both_go_anticlockwise() {
        let outline = vec![[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]];
        let piece = Piece::new("Side", outline).with_pocket(vec![[0.0, 10.0], [30.0, 10.0], [30.0, 20.0], [0.0, 20.0]], 5.0);
        let [left, right] = with_reflection(&piece, "Left Side", "Right Side");
        assert_eq!((left.name(), right.name()), ("Left Side", "Right Side"));
        let (pocket, depth) = &right.pockets()[0];
        let xs: Vec<f64> = pocket.iter().map(|p| p[0]).collect();
        assert!(xs.iter().all(|x| *x >= 70.0 - 1e-9) && *depth == 5.0, "{pocket:?}");
        assert!(crate::geom::signed_area(right.outline()) > 0.0);
        assert!(crate::geom::signed_area(pocket) * crate::geom::signed_area(&left.pockets()[0].0) > 0.0, "still going the same way round");
    }
}
