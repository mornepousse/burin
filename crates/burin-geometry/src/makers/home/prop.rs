//! A stand that props a board leaning back: a right triangle, seen from the side, whose slanting side
//! the board lies on. A tab stands out of that side, square to it, through a slot in the board.

use super::tabbed_edge::with_tab;
use crate::boxes::outline::finished;
use crate::geom::P;
use crate::makers::storage::slot::slot;
use crate::makers::{Common, MakerProblem, Piece};

/// Where the tab starts and ends along the board, as shares of its length.
const TAB_FROM: f64 = 1.0 / 3.0;
const TAB_TO: f64 = 2.0 / 3.0;

/// The slanting side of a stand, `length` long, leaning `angle` degrees from the floor.
#[derive(Debug, Clone, Copy)]
pub(super) struct Prop {
    length: f64,
    angle: f64,
}

impl Prop {
    /// A stand for a board `length` long on its slope, leaning `degrees` from the floor.
    pub(super) fn new(length: f64, degrees: f64) -> Prop {
        Prop { length, angle: degrees.to_radians() }
    }

    /// How far the foot of the stand is from its back, along the floor.
    pub(super) fn base(&self) -> f64 {
        self.length * self.angle.cos()
    }

    /// How tall the stand is at its back.
    pub(super) fn rise(&self) -> f64 {
        self.length * self.angle.sin()
    }

    /// From and to along the board where the tab is, from the foot.
    pub(super) fn tab_span(&self) -> [f64; 2] {
        [self.length * TAB_FROM, self.length * TAB_TO]
    }

    /// The stand called `name`, its tab a board thick. Refused when the board is too short for a tab
    /// the cutter can cut round.
    pub(super) fn piece(&self, name: &'static str, common: &Common) -> Result<Piece, MakerProblem> {
        let tab = self.tab_span();
        if tab[1] - tab[0] < common.cutter() {
            return Err(MakerProblem::NarrowerThanCutter { what: "A tab", width: tab[1] - tab[0] });
        }
        let (foot, back, top) = ([0.0, 0.0], [self.base(), 0.0], [self.base(), self.rise()]);
        let mut outline: Vec<P> = vec![foot, back];
        // The tab is on the slope, going down from the top, so its distances are counted from there.
        let from_top = [self.length - tab[1], self.length - tab[0]];
        outline.extend(with_tab(top, foot, from_top, common.thickness()));
        Ok(Piece::new(name, finished(&outline, common.relief())))
    }

    /// The slot in the leaning board for the tab: `across` the board from its left side, the board drawn with
    /// its lower edge at 0 and its length up the slope. A board thick with the play, and the tab's length with it.
    pub(super) fn slot_in_board(&self, across: f64, common: &Common) -> Vec<P> {
        let tab = self.tab_span();
        let size = [common.thickness() + common.play(), tab[1] - tab[0] + common.play()];
        slot([across, (tab[0] + tab[1]) / 2.0], size, common.relief())
    }
}
