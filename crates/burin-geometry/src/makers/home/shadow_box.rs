//! The case and the frames for a shadow box: layers of paper cut-outs seen one behind another through a window,
//! lit from behind. The front plate and the four walls are jointed with fingers and open at the back. One frame
//! for each layer sits inside the walls, and the back panel closes the case: a tab in the middle of each of its
//! four edges goes through a slot in the wall, a board in from the open back, so the panel is held.

use super::carcass::Carcass;
use super::plates::{rectangle, with_window};
use super::tabbed_edge::with_tab;
use crate::boxes::outline::finished;
use crate::geom::P;
use crate::makers::joints::jointed;
use crate::makers::storage::slot::slot;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The smallest window the frames leave, across or up, in mm.
const WINDOW_LEAST: f64 = 30.0;

/// Where the tab of the back panel starts and ends along an edge, as shares of the edge.
const TAB_FROM: f64 = 1.0 / 3.0;
const TAB_TO: f64 = 2.0 / 3.0;

/// How far in from the open back the middle of the panel's slot is, in boards: the panel is one board in, with a
/// board of wall behind it.
const PANEL_AT: f64 = 1.5;

/// The box's settings; lengths in mm. A layer takes a board's thickness; the extra depth is room for the light.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 200.0, 100.0, 500.0),
    Setting::length("height", "Height", 260.0, 100.0, 600.0),
    Setting::count("layers", "Layers", 7, 3, 20),
    Setting::length("frame", "Width of the frames", 12.0, 6.0, 40.0),
    Setting::length("extra", "Extra depth for the light", 20.0, 0.0, 100.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "shadow_box",
    family: Family::Home,
    name: "Shadow Box",
    about: "The case for layers of paper cut-outs lit from behind: a front with a window, walls, a frame for each layer and a back panel.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The front plate, the walls, the frames and the back panel.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (width, height, layers) = (values.get("width"), values.get("height"), values.count("layers"));
    // The front plate, the frames, the room for the light, the panel and a board of wall behind it, and the play.
    let depth = (layers as f64 + 3.0) * t + values.get("extra") + common.play();
    let frame = values.get("frame");
    let carcass = Carcass::new([width, height, depth], true, common)?;
    let window = [width - 2.0 * (t + frame), height - 2.0 * (t + frame)];
    if window[0] < WINDOW_LEAST || window[1] < WINDOW_LEAST {
        return Err(MakerProblem::NoRoom { what: "The frames leave no window" });
    }
    let inside = [width - 2.0 * t - common.play(), height - 2.0 * t - common.play()];
    let middle = [width / 2.0, height / 2.0];
    let front = with_window(jointed("Front Plate", &carcass.floor(), common), middle, window, common);
    let layer = with_window(Piece::new("Layer Frame", rectangle(inside[0], inside[1])), [inside[0] / 2.0, inside[1] / 2.0], window, common);
    // A wall has a slot for the tab of the panel's edge that lies against it: `edge` is that edge's length.
    let held = |wall: Piece, length: f64, edge: f64| {
        let size = [(TAB_TO - TAB_FROM) * edge + common.play(), t + common.play()];
        wall.with_cut(slot([length / 2.0, depth - PANEL_AT * t], size, common.relief()))
    };
    Ok(vec![
        front,
        held(jointed("Wide Wall", &carcass.wall(), common), width, inside[0]).copies(2),
        held(jointed("Tall Wall", &carcass.side(), common), height, inside[1]).copies(2),
        layer.copies(layers),
        back_panel(inside, t, common),
    ])
}

/// The back panel: the board inside the walls, with a tab through the wall on each of its four edges.
fn back_panel(inside: [f64; 2], t: f64, common: &Common) -> Piece {
    let [w, h] = inside;
    let corners: [P; 4] = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
    let mut outline: Vec<P> = Vec::new();
    for k in 0..4 {
        let (from, to) = (corners[k], corners[(k + 1) % 4]);
        let edge = (to[0] - from[0]).hypot(to[1] - from[1]);
        outline.extend(with_tab(from, to, [edge * TAB_FROM, edge * TAB_TO], t));
    }
    Piece::new("Back Panel", finished(&outline, common.relief()))
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;

    #[test]
    fn it_makes_the_case_a_frame_for_each_layer_and_a_back() {
        let pieces = built(&MAKER, &[("layers", 5.0)]).unwrap();
        assert_eq!(named(&pieces, "Layer Frame").count(), 5);
        assert_eq!(named(&pieces, "Wide Wall").count(), 2);
        assert_eq!(named(&pieces, "Tall Wall").count(), 2);
        assert_eq!(named(&pieces, "Front Plate").cuts().len(), 1);
    }

    #[test]
    fn the_walls_are_as_deep_as_the_layers_and_the_extra() {
        let pieces = built(&MAKER, &[("layers", 4.0), ("extra", 30.0), ("width", 200.0), ("height", 260.0)]).unwrap();
        assert_eq!(size_of(named(&pieces, "Wide Wall").outline()), [200.0, 7.0 * 18.0 + 30.0 + 0.2]);
        assert_eq!(size_of(named(&pieces, "Tall Wall").outline()), [260.0, 7.0 * 18.0 + 30.0 + 0.2]);
    }

    #[test]
    fn the_frames_fit_between_the_walls_and_their_window_is_the_front_plates() {
        let pieces = built(&MAKER, &[("width", 200.0), ("height", 260.0), ("frame", 12.0)]).unwrap();
        let frame = size_of(named(&pieces, "Layer Frame").outline());
        assert!(frame[0] < 200.0 - 36.0 && frame[1] < 260.0 - 36.0, "{frame:?}");
        let (front, behind) = (size_of(&named(&pieces, "Front Plate").cuts()[0]), size_of(&named(&pieces, "Layer Frame").cuts()[0]));
        assert!((front[0] - behind[0]).abs() < 1e-6 && (front[1] - behind[1]).abs() < 1e-6, "{front:?} {behind:?}");
    }

    #[test]
    fn the_back_panel_is_held_by_a_tab_on_each_edge_through_a_slot_in_each_wall() {
        let pieces = built(&MAKER, &[("width", 200.0), ("height", 260.0), ("layers", 4.0), ("extra", 30.0)]).unwrap();
        let panel = named(&pieces, "Back Panel");
        // The panel is the inside of the case and a board's tab out of each edge: flush with the outside.
        let [wide, tall] = size_of(panel.outline());
        assert!((wide - (200.0 - 0.2)).abs() < 1e-9 && (tall - (260.0 - 0.2)).abs() < 1e-9, "{wide} {tall}");
        for (name, length, edge) in [("Wide Wall", 200.0, 200.0 - 36.2), ("Tall Wall", 260.0, 260.0 - 36.2)] {
            let wall = named(&pieces, name);
            assert_eq!(wall.cuts().len(), 1, "{name}");
            let cut = &wall.cuts()[0];
            let [slot_wide, slot_tall] = size_of(cut);
            // As long as the panel's tab and as wide as the board, with the play, plus the corner reliefs.
            assert!((edge / 3.0 + 0.2..edge / 3.0 + 6.0).contains(&slot_wide), "{name}: {slot_wide}");
            assert!((18.2..18.2 + 6.0).contains(&slot_tall), "{name}: {slot_tall}");
            // In the middle of the wall's length, a board and a half in from the open back.
            let xs: Vec<f64> = cut.iter().map(|p| p[0]).collect();
            let ys: Vec<f64> = cut.iter().map(|p| p[1]).collect();
            let middle_x = (xs.iter().cloned().fold(f64::MIN, f64::max) + xs.iter().cloned().fold(f64::MAX, f64::min)) / 2.0;
            let middle_y = (ys.iter().cloned().fold(f64::MIN, f64::max) + ys.iter().cloned().fold(f64::MAX, f64::min)) / 2.0;
            assert!((middle_x - length / 2.0).abs() < 1e-6, "{name}: {middle_x}");
            assert!((middle_y - (7.0 * 18.0 + 30.0 + 0.2 - 27.0)).abs() < 1e-6, "{name}: {middle_y}");
        }
    }

    #[test]
    fn the_back_panel_is_held_behind_every_layer_frame() {
        for layers in [3.0, 7.0, 20.0] {
            let pieces = built(&MAKER, &[("layers", layers), ("extra", 20.0)]).unwrap();
            // The front plate takes the first board, then one board for each layer frame, then the room for the light.
            let frames_end = (layers + 1.0) * 18.0;
            for name in ["Wide Wall", "Tall Wall"] {
                let cut = &named(&pieces, name).cuts()[0];
                let slot_starts = cut.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
                assert!(slot_starts >= frames_end, "{layers} layers, {name}: the panel starts at {slot_starts}");
                let wall_depth = named(&pieces, name).size()[1];
                let slot_ends = cut.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
                assert!(slot_ends < wall_depth, "{layers} layers, {name}: the slot is past the wall's edge");
            }
        }
    }

    #[test]
    fn frames_too_wide_to_leave_a_window_are_refused() {
        let refused = built(&MAKER, &[("width", 100.0), ("frame", 40.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
