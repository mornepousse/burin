//! The case and the frames for a shadow box: layers of paper cut-outs seen one behind another through a window,
//! lit from behind. The front plate and the four walls are jointed with fingers and open at the back. One frame
//! for each layer sits inside the walls, and the back panel closes the case.

use super::carcass::Carcass;
use super::plates::{rectangle, with_window};
use crate::makers::joints::jointed;
use crate::makers::{Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The smallest window the frames leave, across or up, in mm.
const WINDOW_LEAST: f64 = 30.0;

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
    build,
};

/// The front plate, the walls, the frames and the back panel.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (width, height, layers) = (values.get("width"), values.get("height"), values.count("layers"));
    let depth = layers as f64 * t + values.get("extra");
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
    Ok(vec![
        front,
        jointed("Wide Wall", &carcass.wall(), common).copies(2),
        jointed("Tall Wall", &carcass.side(), common).copies(2),
        layer.copies(layers),
        Piece::new("Back Panel", rectangle(inside[0], inside[1])),
    ])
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
        assert_eq!(size_of(named(&pieces, "Wide Wall").outline()), [200.0, 4.0 * 18.0 + 30.0]);
        assert_eq!(size_of(named(&pieces, "Tall Wall").outline()), [260.0, 4.0 * 18.0 + 30.0]);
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
    fn frames_too_wide_to_leave_a_window_are_refused() {
        let refused = built(&MAKER, &[("width", 100.0), ("frame", 40.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
