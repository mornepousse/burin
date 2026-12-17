//! A tray that catches the dice: a floor and three walls jointed with fingers, open on the side the dice come from.

use crate::boxes::edge::{Edge, EdgeSide};
use crate::makers::home::carcass::fingers;
use crate::makers::joints::{board_fits, gaps_fit, jointed};
use crate::makers::{Common, MakerProblem, Piece};

/// The floor, the back and the two sides of a tray this wide, this deep and this high outside, open on its front.
/// Refused when a length is too short for the board or its fingers too narrow for the cutter.
pub(super) fn dice_tray(size: [f64; 3], common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let [width, depth, height] = size;
    board_fits(&size, common)?;
    let (x, y, z) = (fingers(width, common)?, fingers(depth, common)?, fingers(height, common)?);
    gaps_fit(&[x, y, z], common)?;
    let open = |e: Edge| Edge::plain(e.length(), common.thickness());
    let (keeps, gives) = (EdgeSide::Keeps, EdgeSide::Gives);
    // Each piece's edges: bottom, right, top, left. The floor's bottom edge is the open front; a side's left one is.
    let floor = [open(x), y.side(keeps), x.side(gives), y.side(keeps)];
    let back = [x.side(keeps), z.side(keeps), open(x), z.side(keeps)];
    let side = [y.side(gives), z.side(gives), open(y), open(z)];
    Ok(vec![jointed("Tray Floor", &floor, common), jointed("Tray Back", &back, common), jointed("Tray Side", &side, common).copies(2)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::makers::games::made::size_of;

    #[test]
    fn it_has_a_floor_a_back_and_two_sides() {
        let pieces = dice_tray([120.0, 100.0, 80.0], &Common::new(18.0, 6.0, 0.2)).unwrap();
        let names: Vec<_> = pieces.iter().map(|p| (p.name(), p.count())).collect();
        assert_eq!(names, [("Tray Floor", 1), ("Tray Back", 1), ("Tray Side", 2)]);
        assert_eq!(size_of(pieces[0].outline()), [120.0, 100.0]);
        assert_eq!(size_of(pieces[2].outline()), [100.0, 80.0]);
    }

    #[test]
    fn a_tray_too_low_for_fingers_the_cutter_can_cut_is_refused() {
        let refused = dice_tray([120.0, 100.0, 40.0], &Common::new(18.0, 6.0, 0.2));
        assert!(refused.is_err());
    }
}
