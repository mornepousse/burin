//! The middle of a knob: the hole its bolt goes through and, if asked, a six-sided pocket in one face for the bolt's
//! head. The cutter rounds the pocket's corners, which are too close together for a relief to clear them, so the
//! pocket is drawn a little wider, by just what the rounding takes off a corner of the head.

use crate::geom::P;
use crate::makers::storage::holes::with_hole;
use crate::makers::{Common, MakerProblem, Piece};
use std::f64::consts::{FRAC_PI_3, FRAC_PI_6};

/// How much board is left round the bolt hole and the head's pocket, in mm.
const ROOM_AROUND: f64 = 3.0;

/// What a knob needs in its middle, in mm: the bolt's hole, the width across the flats of its head (nothing for no
/// pocket) and how deep the pocket goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct KnobCentre {
    bolt: f64,
    head: f64,
    depth: f64,
}

impl KnobCentre {
    pub(super) fn new(bolt: f64, head: f64, depth: f64) -> KnobCentre {
        KnobCentre { bolt, head, depth }
    }

    /// The knob with its bolt hole and pocket at `centre`, when they fit in the solid middle of the knob, `room` in
    /// mm from the centre; refused when they don't.
    pub(super) fn made(&self, knob: Piece, centre: P, room: f64, common: &Common) -> Result<Piece, MakerProblem> {
        let wanted_room = self.bolt / 2.0 + ROOM_AROUND;
        if wanted_room > room {
            return Err(MakerProblem::NoRoom { what: "The bolt hole is too big for the knob" });
        }
        let with_bolt = with_hole(knob, centre, self.bolt, common);
        if self.head <= 0.0 {
            return Ok(with_bolt);
        }
        if self.head <= self.bolt {
            return Err(MakerProblem::NoRoom { what: "The bolt head must be wider than the bolt hole" });
        }
        if self.depth >= common.thickness() {
            return Err(MakerProblem::NoRoom { what: "The pocket for the bolt head is as deep as the board" });
        }
        let corner_radius = self.pocket_half_width(common) / FRAC_PI_6.cos();
        if corner_radius + ROOM_AROUND > room {
            return Err(MakerProblem::NoRoom { what: "The bolt head doesn't fit in the knob" });
        }
        Ok(with_bolt.with_pocket(hexagon(centre, corner_radius), self.depth))
    }
}

impl KnobCentre {
    /// Half the width across the flats of the pocket as drawn: the head's, the play, and what the cutter's round
    /// corner takes off the reach of a corner of the pocket.
    fn pocket_half_width(&self, common: &Common) -> f64 {
        (self.head + common.play()) / 2.0 + (1.0 - FRAC_PI_6.cos()) * common.cutter() / 2.0
    }
}

/// The corners of a hexagon with a corner at the top, anticlockwise.
fn hexagon(centre: P, corner_radius: f64) -> Vec<P> {
    (0..6)
        .map(|k| {
            let angle = FRAC_PI_6 + FRAC_PI_3 * k as f64;
            [centre[0] + corner_radius * angle.cos(), centre[1] + corner_radius * angle.sin()]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::circle;

    fn knob() -> Piece {
        Piece::new("Knob", circle([30.0, 30.0], 30.0))
    }

    #[test]
    fn a_head_of_10_across_the_flats_gets_a_hexagonal_pocket_a_little_wider() {
        let common = Common::new(18.0, 6.0, 0.1);
        let made = KnobCentre::new(6.0, 10.0, 6.0).made(knob(), [30.0, 30.0], 20.0, &common).unwrap();
        assert_eq!(made.pockets().len(), 1);
        let (pocket, depth) = &made.pockets()[0];
        assert_eq!(*depth, 6.0);
        // Across the flats it is the head and the play wide, and a little more for the cutter's round corners.
        let across_flats = pocket.iter().map(|p| (p[0] - 30.0).abs()).fold(0.0, f64::max);
        let wanted = 10.1 / 2.0 + (1.0 - FRAC_PI_6.cos()) * 3.0;
        assert!((across_flats - wanted).abs() < 1e-9, "{across_flats}");
        assert_eq!(pocket.len(), 6);
    }

    #[test]
    fn no_head_means_no_pocket_and_a_head_narrower_than_the_bolt_is_refused() {
        let common = Common::new(18.0, 6.0, 0.1);
        assert!(KnobCentre::new(6.0, 0.0, 6.0).made(knob(), [30.0, 30.0], 20.0, &common).unwrap().pockets().is_empty());
        let refused = KnobCentre::new(6.0, 4.0, 6.0).made(knob(), [30.0, 30.0], 20.0, &common);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }

    #[test]
    fn a_pocket_as_deep_as_the_board_or_too_wide_for_the_knob_is_refused() {
        let common = Common::new(18.0, 6.0, 0.1);
        let too_deep = KnobCentre::new(6.0, 10.0, 18.0).made(knob(), [30.0, 30.0], 20.0, &common);
        assert!(matches!(too_deep, Err(MakerProblem::NoRoom { .. })), "{too_deep:?}");
        let too_wide = KnobCentre::new(6.0, 30.0, 6.0).made(knob(), [30.0, 30.0], 20.0, &common);
        assert!(matches!(too_wide, Err(MakerProblem::NoRoom { .. })), "{too_wide:?}");
    }
}
