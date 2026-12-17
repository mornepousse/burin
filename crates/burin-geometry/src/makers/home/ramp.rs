//! A ramp over a step, built from flat boards: right triangles standing on edge across its width, and two
//! boards that each lie on one edge of the triangles: the wall at the high end and the slope. Every triangle
//! has a tab on its upright edge and one on its slanting edge, square to it, through a slot in the board
//! lying on it. The top of the slope board reaches the step's height at the high end.

use super::plates::rectangle;
use super::tabbed_edge::with_tab;
use crate::boxes::outline::finished;
use crate::geom::P;
use crate::makers::joints::narrowest_finger;
use crate::makers::storage::slot::slot;
use crate::makers::{Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How far the first and the last triangle are from the sides of the boards, in mm.
const SIDE_MARGIN: f64 = 10.0;
/// The least board left between two triangles, in mm.
const BETWEEN_LEAST: f64 = 10.0;
/// Where the tab starts and ends along an edge, as shares of its length.
const TAB_FROM: f64 = 1.0 / 3.0;
const TAB_TO: f64 = 2.0 / 3.0;

/// The ramp's settings; lengths in mm. The width is the step's.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 120.0, 100.0, 1000.0),
    Setting::length("rise", "Height of the step", 80.0, 60.0, 300.0),
    Setting::length("run", "Length of the ramp", 300.0, 60.0, 1200.0),
    Setting::count("ribs", "Ribs between the sides", 1, 0, 10),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "ramp",
    family: Family::Home,
    name: "Ramp",
    about:
        "A ramp over a step: triangles on edge standing on the ground, a wall and a sloping board on top, each held by tabs through slots.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    build,
};

/// The ramp seen from the side: the triangles stand on the ground, the slope board lies on their slanting
/// edge and the wall board on their upright edge at the high end. The top of the slope board is what a wheel
/// rolls on: it must reach the step's height at the high end.
#[derive(Debug, Clone, Copy)]
struct Layout {
    /// How far the ramp goes along the ground.
    run: f64,
    /// How tall the triangles are at the high end; the slope board and the wall stand above that.
    height: f64,
    /// The slope's cosine.
    cos: f64,
    thickness: f64,
}

impl Layout {
    /// The layout for a step `rise` high over a ramp `run` long, on a board `t` thick; refused when the
    /// triangles would be too low for their tabs.
    fn of(rise: f64, run: f64, common: &Common) -> Result<Layout, MakerProblem> {
        let t = common.thickness();
        // The board's top is `t / cos` above the triangle's slanting edge, and the cosine depends on the
        // height: each round brings the height nearer to the one whose top is exactly at `rise`.
        let mut height = rise;
        for _ in 0..60 {
            height = rise - t * run.hypot(height) / run;
        }
        let cos = run / run.hypot(height);
        let layout = Layout { run, height, cos, thickness: t };
        if height / 3.0 < narrowest_finger(common) {
            return Err(MakerProblem::NarrowerThanCutter { what: "A tab of the ramp's wall", width: height.max(0.0) / 3.0 });
        }
        if layout.top_at_low_end() >= layout.top_at_high_end() {
            return Err(MakerProblem::NoRoom { what: "The ramp doesn't climb" });
        }
        Ok(layout)
    }

    /// How long the slanting edge is.
    fn slope(&self) -> f64 {
        self.run.hypot(self.height)
    }

    /// How long the slope board is: the slanting edge, and a little more at the high end. The board's end is cut
    /// square across it, so its top corner is lower than the top of the board over the edge's end by
    /// `t sin² / cos`; the extra length `t tan` lifts that corner to the step's height, right at the wall.
    fn slope_board(&self) -> f64 {
        self.slope() + self.thickness * self.height / self.run
    }

    /// How high above the ground the top of the slope board is at the high end, over the end of the edge.
    fn top_at_high_end(&self) -> f64 {
        self.height + self.thickness / self.cos
    }

    /// How high above the ground the top of the slope board is at the low end: the lip a wheel climbs.
    fn top_at_low_end(&self) -> f64 {
        self.thickness / self.cos
    }
}

/// The triangles, the wall and the slope boards, each with a slot for each triangle.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let width = values.get("width");
    let layout = Layout::of(values.get("rise"), values.get("run"), common)?;
    let triangles = values.count("ribs") + 2;
    let step = (width - 2.0 * SIDE_MARGIN - t) / (triangles - 1) as f64;
    if step < t + BETWEEN_LEAST {
        return Err(MakerProblem::NoRoom { what: "Too many ribs for the width" });
    }
    let across: Vec<f64> = (0..triangles).map(|k| SIDE_MARGIN + k as f64 * step + t / 2.0).collect();
    // `centre` is where the tab's middle is along the board, from the ground or the toe.
    let board = |name: &'static str, length: f64, tab_along: f64, centre: f64| {
        let size = [t + common.play(), tab_along * (TAB_TO - TAB_FROM) + common.play()];
        let plain = Piece::new(name, rectangle(width, length));
        across.iter().fold(plain, |piece, x| piece.with_cut(slot([*x, centre], size, common.relief())))
    };
    // The wall goes from the ground to the step's top; its tab is only as long as the triangle is tall.
    let wall = board("Ramp Wall", values.get("rise"), layout.height, layout.height / 2.0);
    Ok(vec![
        triangle(&layout, common).copies(triangles),
        wall,
        board("Ramp Slope", layout.slope_board(), layout.slope(), layout.slope() / 2.0),
    ])
}

/// A rib: a triangle with a tab on its upright edge and one on its slanting edge. It stands on the ground.
fn triangle(layout: &Layout, common: &Common) -> Piece {
    let t = common.thickness();
    let (run, height) = (layout.run, layout.height);
    let (toe, foot, top): (P, P, P) = ([0.0, 0.0], [run, 0.0], [run, height]);
    let span = |length: f64| [length * TAB_FROM, length * TAB_TO];
    let mut outline: Vec<P> = vec![toe];
    outline.extend(with_tab(foot, top, span(height), t));
    outline.extend(with_tab(top, toe, span(layout.slope()), t));
    Piece::new("Ramp Rib", finished(&outline, common.relief()))
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;

    /// Where the top corner of the slope board's high end is: how far along the ground and how high.
    fn high_corner(layout: &Layout) -> P {
        let sin = layout.height / layout.slope();
        let extra = layout.slope_board() - layout.slope();
        [layout.run - layout.thickness * sin + extra * layout.cos, layout.height + layout.thickness * layout.cos + extra * sin]
    }

    #[test]
    fn it_makes_two_sides_and_each_rib_asked_as_triangles() {
        let pieces = built(&MAKER, &[("ribs", 3.0), ("width", 300.0)]).unwrap();
        assert_eq!(named(&pieces, "Ramp Rib").count(), 5);
        assert_eq!(built(&MAKER, &[("ribs", 0.0)]).unwrap()[0].count(), 2);
    }

    #[test]
    fn the_wall_and_the_slope_have_a_slot_for_each_triangle() {
        let pieces = built(&MAKER, &[("ribs", 2.0), ("width", 300.0)]).unwrap();
        for name in ["Ramp Wall", "Ramp Slope"] {
            assert_eq!(named(&pieces, name).cuts().len(), 4, "{name}");
        }
    }

    #[test]
    fn the_top_of_the_slope_reaches_the_height_of_the_step_at_the_high_end() {
        let common = Common::new(18.0, 6.0, 0.2);
        for (rise, run) in [(60.0, 300.0), (80.0, 400.0), (150.0, 600.0), (100.0, 100.0)] {
            let layout = Layout::of(rise, run, &common).unwrap();
            assert!((layout.top_at_high_end() - rise).abs() < 1e-6, "{rise} {run}: {}", layout.top_at_high_end());
        }
    }

    #[test]
    fn the_top_corner_of_the_slope_board_meets_the_step_at_the_wall_for_every_rise_and_run_in_range() {
        let common = Common::new(18.0, 6.0, 0.2);
        let (rises, runs) = ([60.0, 100.0, 300.0], [60.0, 100.0, 300.0, 1200.0]);
        let mut checked = 0;
        for rise in rises {
            for run in runs {
                let Ok(layout) = Layout::of(rise, run, &common) else { continue };
                let corner = high_corner(&layout);
                assert!((corner[1] - rise).abs() < 1e-6, "{rise}/{run}: corner at {corner:?}");
                assert!((corner[0] - run).abs() < 1e-6, "{rise}/{run}: corner at {corner:?}");
                checked += 1;
            }
        }
        assert!(checked >= 6, "only {checked} of the range's ends build");
    }

    #[test]
    fn the_ends_of_the_range_either_build_or_are_refused_with_a_reason() {
        for (rise, run) in [(60.0, 60.0), (60.0, 1200.0), (300.0, 60.0), (300.0, 1200.0), (100.0, 100.0)] {
            let pieces = built(&MAKER, &[("rise", rise), ("run", run)]);
            assert!(
                pieces.is_ok() || matches!(pieces, Err(MakerProblem::NoRoom { .. } | MakerProblem::NarrowerThanCutter { .. })),
                "{pieces:?}"
            );
        }
    }

    #[test]
    fn the_low_end_is_one_board_high_not_a_floor_and_a_board() {
        let common = Common::new(18.0, 6.0, 0.2);
        let layout = Layout::of(80.0, 300.0, &common).unwrap();
        let lip = layout.top_at_low_end();
        assert!(lip > 18.0 && lip < 1.5 * 18.0, "{lip}");
    }

    #[test]
    fn the_triangles_are_as_tall_as_the_step_less_the_slope_board_and_stand_on_the_ground() {
        let common = Common::new(18.0, 6.0, 0.2);
        let layout = Layout::of(80.0, 300.0, &common).unwrap();
        let pieces = built(&MAKER, &[("rise", 80.0), ("run", 300.0)]).unwrap();
        let outline = named(&pieces, "Ramp Rib").outline();
        let lowest = outline.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        assert!(lowest.abs() < 1e-9, "the base is on the ground: {lowest}");
        assert!(outline.iter().any(|p| (p[0] - 300.0).abs() < 1e-6 && (p[1] - layout.height).abs() < 1e-6));
        assert!(layout.height < 80.0 - 18.0, "{}", layout.height);
    }

    #[test]
    fn the_wall_is_as_tall_as_the_step_and_the_slope_a_little_longer_than_the_slanting_edge() {
        let pieces = built(&MAKER, &[("rise", 80.0), ("run", 400.0), ("width", 150.0)]).unwrap();
        assert_eq!(size_of(named(&pieces, "Ramp Wall").outline()), [150.0, 80.0]);
        let common = Common::new(18.0, 6.0, 0.2);
        let layout = Layout::of(80.0, 400.0, &common).unwrap();
        let slope_board = size_of(named(&pieces, "Ramp Slope").outline())[1];
        assert!((slope_board - layout.slope_board()).abs() < 1e-9);
        assert!(slope_board > layout.slope());
    }

    #[test]
    fn a_step_too_low_for_the_triangles_tabs_is_refused() {
        let common = Common::new(18.0, 6.0, 0.2);
        let refused = Layout::of(40.0, 300.0, &common);
        assert!(matches!(refused, Err(MakerProblem::NarrowerThanCutter { .. })), "{refused:?}");
    }

    #[test]
    fn ribs_too_close_together_are_refused() {
        let refused = built(&MAKER, &[("ribs", 10.0), ("width", 120.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
