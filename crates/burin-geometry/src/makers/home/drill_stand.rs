//! A stand for drills with a compartment for each of several heights, each taller than the one in front: two
//! sides cut to climb like stairs, a floor and a board between the compartments, each held by tabs through slots
//! in both sides.

use crate::geom::P;
use crate::makers::storage::slot::slot;
use crate::makers::storage::tabbed::{Side, Tabbed};
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The names of the boards between the compartments, from the front.
const BOARD_NAMES: [&str; 9] =
    ["Row Board 1", "Row Board 2", "Row Board 3", "Row Board 4", "Row Board 5", "Row Board 6", "Row Board 7", "Row Board 8", "Row Board 9"];
/// How far the floor is above the bottom of the sides, in mm.
const FLOOR_RAISE: f64 = 8.0;
/// How much of the side is left in front of the first board and behind the last, in mm.
const LEAD: f64 = 10.0;
/// How much board is left over and under a tab's slot in a side, in mm.
const EDGE: f64 = 8.0;
/// The shortest a tab may be, in mm.
const TAB_LEAST: f64 = 10.0;
/// How much of the depth the floor's tabs take.
const FLOOR_TAB_SHARE: f64 = 0.5;

/// The stand's settings; lengths in mm. The first row's height is of its board above the floor.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 150.0, 80.0, 600.0),
    Setting::count("rows", "Rows", 4, 2, 8),
    Setting::length("row_depth", "Depth of a row", 30.0, 20.0, 120.0),
    Setting::length("first", "Height of the first row", 40.0, 30.0, 300.0),
    Setting::length("climb", "Height each row climbs", 15.0, 0.0, 80.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "drill_stand",
    family: Family::Home,
    name: "Drill Stand",
    about: "A stand for drills with rows that grow taller towards the back, so the handles stand out in steps.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// Where the boards stand: the heights of the rows and the places along the sides.
struct Rows {
    /// How tall each board is above the floor, from the front.
    heights: Vec<f64>,
    /// Where each board starts along the side, from its front end.
    starts: Vec<f64>,
    /// How long the side is.
    length: f64,
    thickness: f64,
}

impl Rows {
    fn of(values: &Values, t: f64) -> Rows {
        let (rows, depth) = (values.count("rows"), values.get("row_depth"));
        let heights: Vec<f64> = (0..=rows).map(|k| values.get("first") + k as f64 * values.get("climb")).collect();
        let starts: Vec<f64> = (0..=rows).map(|k| LEAD + k as f64 * (depth + t)).collect();
        let length = LEAD + rows as f64 * (depth + t) + t + LEAD;
        Rows { heights, starts, length, thickness: t }
    }

    /// How high the floor's top is above the bottom of the sides.
    fn floor_top(&self) -> f64 {
        FLOOR_RAISE + self.thickness
    }

    /// How tall the side is over the part of it in front of board `k + 1`: as tall as that board.
    fn side_height(&self, k: usize) -> f64 {
        self.floor_top() + self.heights[(k + 1).min(self.heights.len() - 1)]
    }

    /// The outline of a side: the floor line, the back, and the top climbing in a step at each board.
    fn side_outline(&self) -> Vec<P> {
        let last = self.heights.len() - 2;
        let mut outline: Vec<P> = vec![[0.0, 0.0], [self.length, 0.0], [self.length, self.side_height(last)]];
        for k in (0..last).rev() {
            outline.push([self.starts[k + 1], self.side_height(k + 1)]);
            outline.push([self.starts[k + 1], self.side_height(k)]);
        }
        outline.push([0.0, self.side_height(0)]);
        outline
    }

    /// The length of the tab of board `k`, up its edge.
    fn tab_length(&self, k: usize) -> f64 {
        self.heights[k] - 2.0 * EDGE
    }
}

/// The two sides, the floor and the boards.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let width = values.get("width");
    let rows = Rows::of(values, t);
    if (0..rows.heights.len()).any(|k| rows.tab_length(k) < TAB_LEAST) {
        return Err(MakerProblem::NoRoom { what: "A row is too low for its tabs" });
    }
    let between = width - 2.0 * t;
    if between < common.cutter() {
        return Err(MakerProblem::NoRoom { what: "The stand is too narrow" });
    }
    let mut side = Piece::new("Side", crate::boxes::outline::finished(&rows.side_outline(), common.relief()));
    let mut boards: Vec<Piece> = Vec::new();
    for (k, name) in BOARD_NAMES.iter().take(rows.heights.len()).enumerate() {
        let tab = rows.tab_length(k);
        let from = rows.floor_top() + EDGE;
        let size = [t + common.play(), tab + common.play()];
        side = side.with_cut(slot(
            [rows.starts[k] + t / 2.0, from + (tab + common.play()) / 2.0 - common.play() / 2.0],
            size,
            common.relief(),
        ));
        let board = Tabbed::new(between, rows.heights[k]).tab(Side::Left, EDGE, EDGE + tab, t).tab(Side::Right, EDGE, EDGE + tab, t);
        boards.push(Piece::new(name, board.outline(common.relief())));
    }
    let floor_tab = (rows.length - 2.0 * LEAD) * FLOOR_TAB_SHARE;
    let floor_at = rows.length / 2.0;
    let size = [floor_tab + common.play(), t + common.play()];
    side = side.with_cut(slot([floor_at, FLOOR_RAISE + t / 2.0], size, common.relief()));
    let floor = Tabbed::new(between, rows.length - 2.0 * LEAD)
        .tab(Side::Left, (rows.length - 2.0 * LEAD - floor_tab) / 2.0, (rows.length - 2.0 * LEAD + floor_tab) / 2.0, t)
        .tab(Side::Right, (rows.length - 2.0 * LEAD - floor_tab) / 2.0, (rows.length - 2.0 * LEAD + floor_tab) / 2.0, t);
    let mut pieces = vec![side.copies(2), Piece::new("Floor", floor.outline(common.relief()))];
    pieces.extend(boards);
    Ok(pieces)
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;

    #[test]
    fn it_makes_a_board_for_each_row_and_one_more() {
        let pieces = built(&MAKER, &[("rows", 3.0)]).unwrap();
        let boards = pieces.iter().filter(|p| p.name().starts_with("Row Board")).count();
        assert_eq!(boards, 4);
        assert_eq!(named(&pieces, "Side").count(), 2);
    }

    #[test]
    fn each_side_has_a_slot_for_every_board_and_one_for_the_floor() {
        let pieces = built(&MAKER, &[("rows", 4.0)]).unwrap();
        assert_eq!(named(&pieces, "Side").cuts().len(), 5 + 1);
    }

    #[test]
    fn each_board_is_as_tall_as_its_row_and_each_row_climbs() {
        let pieces = built(&MAKER, &[("first", 40.0), ("climb", 15.0), ("rows", 3.0)]).unwrap();
        let heights: Vec<f64> = (1..=4).map(|k| size_of(named(&pieces, &format!("Row Board {k}")).outline())[1]).collect();
        assert_eq!(heights, [40.0, 55.0, 70.0, 85.0]);
    }

    #[test]
    fn the_side_is_as_tall_at_the_back_as_the_last_board_and_the_floor() {
        let pieces = built(&MAKER, &[("first", 40.0), ("climb", 15.0), ("rows", 3.0)]).unwrap();
        let [_, tall] = size_of(named(&pieces, "Side").outline());
        assert!((tall - (26.0 + 85.0)).abs() < 1e-9, "{tall}");
    }

    #[test]
    fn the_floor_is_as_wide_as_the_stand_with_its_tabs_in_the_sides() {
        let pieces = built(&MAKER, &[("width", 180.0)]).unwrap();
        assert_eq!(size_of(named(&pieces, "Floor").outline())[0], 180.0);
    }
}
