//! A front panel: a flat panel with a row of round holes for knobs, switches or sockets, a window for a display or
//! a gauge, and screw holes in its corners. Each round hole can have a line engraved under it to write by.

use crate::geom::P;
use crate::makers::storage::holes::with_hole;
use crate::makers::storage::slot::slot;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How far the round holes and the window are from the edge of the panel, in mm.
const EDGE: f64 = 12.0;
/// The wood left between two holes, or between a hole and the window, at the least, in mm.
const BETWEEN: f64 = 4.0;
/// How far under a round hole its engraved line is, in mm; the line is as wide as the hole.
const LINE_UNDER: f64 = 4.0;

/// The panel's settings; lengths in mm. A window of 0 is left out, and so are the round holes when there are none.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 200.0, 120.0, 1000.0),
    Setting::length("height", "Height", 100.0, 90.0, 600.0),
    Setting::count("holes", "Round holes in a row", 3, 0, 12),
    Setting::length("hole", "Diameter of the round holes", 14.0, 4.0, 60.0),
    Setting::check("lines", "Engrave a line under each round hole", true),
    Setting::length("window_width", "Width of the window (0 for none)", 80.0, 0.0, 800.0),
    Setting::length("window_height", "Height of the window", 30.0, 0.0, 400.0),
    Setting::check("corners", "Screw holes in the corners", true),
    Setting::length("screw", "Diameter of the screw holes", 4.5, 2.0, 12.0),
    Setting::length("screw_edge", "Distance of the screw holes from the edge", 8.0, 4.0, 30.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "front_panel",
    family: Family::Mechanical,
    name: "Front Panel",
    about: "A flat panel for the front of a box of electronics: a row of round holes, a window, and screw holes in the corners.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The place and size of each thing cut through the panel, in mm: a round hole is its centre and diameter.
struct Layout {
    round: Vec<(P, f64)>,
    window: Option<(P, [f64; 2])>,
}

/// The panel, with everything cut through it, refused when the things run into each other or the edge.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let size = [values.get("width"), values.get("height")];
    let layout = layout_of(values, size)?;
    let screws = screws(values, size)?;
    layout.check_apart(&screws)?;
    let mut panel = Piece::new("Front Panel", vec![[0.0, 0.0], [size[0], 0.0], size, [0.0, size[1]]]);
    for (at, dia) in layout.round.iter().chain(screws.iter()) {
        panel = with_hole(panel, *at, *dia, common);
    }
    if let Some((at, window)) = layout.window {
        panel = panel.with_cut(slot(at, window, common.relief()));
    }
    if values.on("lines") {
        for (at, dia) in &layout.round {
            let y = at[1] - dia / 2.0 - LINE_UNDER;
            panel = panel.with_engraving(vec![[at[0] - dia / 2.0, y], [at[0] + dia / 2.0, y]]);
        }
    }
    Ok(vec![panel])
}

/// Where the round holes and the window go: the window along the top, the holes in a row below it, or in the middle
/// without a window.
fn layout_of(values: &Values, size: [f64; 2]) -> Result<Layout, MakerProblem> {
    let (count, dia) = (values.count("holes"), values.get("hole"));
    let window = [values.get("window_width"), values.get("window_height")];
    let has_window = window[0] > 0.0 && window[1] > 0.0;
    if window[0] > size[0] - 2.0 * EDGE || window[1] > size[1] - 2.0 * EDGE {
        return Err(MakerProblem::NoRoom { what: "The window doesn't fit in the panel" });
    }
    let top = size[1] - EDGE;
    let window_place = has_window.then(|| ([size[0] / 2.0, top - window[1] / 2.0], window));
    let row_at = if has_window { EDGE + dia / 2.0 + LINE_UNDER } else { size[1] / 2.0 };
    let room_for_row = size[0] - 2.0 * EDGE - dia;
    if count > 0 && room_for_row < 0.0 {
        return Err(MakerProblem::NoRoom { what: "The round holes don't fit in the panel" });
    }
    let step = if count > 1 { room_for_row / (count - 1) as f64 } else { 0.0 };
    if count > 1 && step < dia + BETWEEN {
        return Err(MakerProblem::NoRoom { what: "Too many round holes for the panel" });
    }
    let first = if count > 1 { EDGE + dia / 2.0 } else { size[0] / 2.0 };
    let round: Vec<(P, f64)> = (0..count).map(|k| ([first + step * k as f64, row_at], dia)).collect();
    Ok(Layout { round, window: window_place })
}

/// The screw holes in the corners, when asked: each with its centre and diameter. Refused when a hole would
/// run past the edge of the panel.
fn screws(values: &Values, size: [f64; 2]) -> Result<Vec<(P, f64)>, MakerProblem> {
    if !values.on("corners") {
        return Ok(Vec::new());
    }
    let (dia, edge) = (values.get("screw"), values.get("screw_edge"));
    if dia / 2.0 >= edge {
        return Err(MakerProblem::NoRoom { what: "A screw hole runs off the edge of the panel" });
    }
    let (far_x, far_y) = (size[0] - edge, size[1] - edge);
    Ok([[edge, edge], [far_x, edge], [far_x, far_y], [edge, far_y]].into_iter().map(|at| (at, dia)).collect())
}

impl Layout {
    /// Refuses a round hole or a screw hole that runs into another or into the window. A screw hole that runs off
    /// the panel is refused where the screws are placed.
    fn check_apart(&self, screws: &[(P, f64)]) -> Result<(), MakerProblem> {
        let all: Vec<(P, f64)> = self.round.iter().chain(screws.iter()).copied().collect();
        for (k, (at, dia)) in all.iter().enumerate() {
            for (other, other_dia) in &all[k + 1..] {
                let apart = (at[0] - other[0]).hypot(at[1] - other[1]);
                if apart < (dia + other_dia) / 2.0 + BETWEEN {
                    return Err(MakerProblem::NoRoom { what: "Two holes run into each other" });
                }
            }
            if let Some((middle, size)) = self.window {
                let across = [(at[0] - middle[0]).abs() - size[0] / 2.0, (at[1] - middle[1]).abs() - size[1] / 2.0];
                let near = across[0].max(0.0).hypot(across[1].max(0.0));
                if near < dia / 2.0 + BETWEEN {
                    return Err(MakerProblem::NoRoom { what: "A hole runs into the window" });
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::makers::find;

    /// The pieces at the start but for these.
    fn made(changes: &[(&str, f64)]) -> Result<Vec<Piece>, MakerProblem> {
        let mut values = Values::starting(SETTINGS);
        for (key, v) in changes {
            values.set(SETTINGS.iter().find(|s| s.key() == *key).unwrap(), *v);
        }
        MAKER.pieces(&values, &Common::new(18.0, 6.0, 0.1))
    }

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("front_panel").is_some_and(|m| m.family == Family::Mechanical));
    }

    #[test]
    fn it_has_the_holes_asked_the_window_and_the_four_screw_holes() {
        let panel = made(&[]).unwrap().remove(0);
        assert_eq!(panel.size(), [200.0, 100.0]);
        // Three round holes of 14 are cut, the window is cut, the four screw holes of 4.5 are drilled.
        assert_eq!(panel.cuts().len(), 3 + 1);
        assert_eq!(panel.drills().len(), 4);
        assert_eq!(panel.engraved().len(), 3);
    }

    #[test]
    fn the_round_holes_are_in_one_row_evenly_spread() {
        let panel = made(&[("holes", 4.0), ("window_width", 0.0)]).unwrap().remove(0);
        let middles: Vec<f64> = panel.cuts().iter().map(|c| c.iter().map(|p| p[0]).sum::<f64>() / c.len() as f64).collect();
        assert_eq!(middles.len(), 4);
        let steps: Vec<f64> = middles.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(steps.iter().all(|s| (s - steps[0]).abs() < 1e-6), "{steps:?}");
    }

    #[test]
    fn no_window_no_corners_and_no_lines_leave_only_the_holes() {
        let panel = made(&[("window_width", 0.0), ("corners", 0.0), ("lines", 0.0)]).unwrap().remove(0);
        assert_eq!((panel.cuts().len(), panel.drills().len(), panel.engraved().len()), (3, 0, 0));
    }

    #[test]
    fn too_many_holes_or_a_window_that_is_too_big_are_refused() {
        assert!(matches!(made(&[("holes", 12.0)]), Err(MakerProblem::NoRoom { .. })));
        assert!(matches!(made(&[("window_width", 190.0)]), Err(MakerProblem::NoRoom { .. })));
        assert!(matches!(made(&[("window_height", 80.0)]), Err(MakerProblem::NoRoom { .. })));
    }

    #[test]
    fn a_screw_hole_that_runs_past_the_edge_of_the_panel_is_refused() {
        let refused = made(&[("screw", 12.0), ("screw_edge", 4.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { what: "A screw hole runs off the edge of the panel" })), "{refused:?}");
        // The hole just touching the edge is refused too; one with wood left beside it is made.
        assert!(made(&[("screw", 8.0), ("screw_edge", 4.0)]).is_err());
        assert!(made(&[("screw", 7.0), ("screw_edge", 4.0)]).is_ok());
        // Without the screw holes, their size does not matter.
        assert!(made(&[("screw", 12.0), ("screw_edge", 4.0), ("corners", 0.0)]).is_ok());
    }

    #[test]
    fn the_engraved_line_is_as_wide_as_its_hole() {
        let panel = made(&[("holes", 1.0), ("hole", 14.0)]).unwrap().remove(0);
        let line = &panel.engraved()[0];
        assert!((line[1][0] - line[0][0] - 14.0).abs() < 1e-9, "{line:?}");
    }

    #[test]
    fn a_window_narrower_than_the_cutter_is_refused() {
        let refused = made(&[("window_height", 4.0)]);
        assert!(matches!(refused, Err(MakerProblem::NarrowerThanCutter { .. })), "{refused:?}");
    }
}
