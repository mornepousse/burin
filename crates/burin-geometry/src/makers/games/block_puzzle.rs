//! Puzzle pieces made of four squares each, in volume: the seven shapes that fit together, each a stack of
//! layers of the board glued into a block. The top and bottom layers are whole; the ones between can be rings, so
//! the block is hollow. Nothing is cut but the outline, flat in the board.

use super::block_shape::{moved_in, BlockShape, SHAPES};
use crate::boxes::outline::finished;
use crate::geom::regions::shrunk;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The choices of what to make: each shape, then all of them.
const CHOICES: &[&str] =
    &["Bar Block", "L Block", "Mirrored L Block", "Square Block", "S Block", "T Block", "Mirrored S Block", "The whole set"];
/// The place of the whole set in [`CHOICES`].
const WHOLE_SET: usize = 7;

/// The thinnest the wall round a hollow may be, in mm.
const THINNEST_WALL: f64 = 6.0;
/// How finely the round corners of a hollow are drawn, as a share of their radius.
const ARC_STEP: f64 = 0.5;

/// The pieces' settings; lengths in mm. A wall of 0 makes every layer whole.
const SETTINGS: &[Setting] = &[
    Setting::choice("shape", "Shape", CHOICES, WHOLE_SET),
    Setting::length("square", "Side of a square", 40.0, 30.0, 100.0),
    Setting::count("layers", "Layers of board in a block", 3, 2, 8),
    Setting::length("wall", "Wall round the hollow (0 for whole layers)", 10.0, 0.0, 30.0),
    Setting::count("sets", "Sets of pieces", 1, 1, 4),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "block_puzzle",
    family: Family::Games,
    name: "Block Puzzle Pieces",
    about: "The seven shapes made of four squares that fit together, as blocks of glued layers, whole or hollow.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The layers of the shape chosen, or of the seven.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let wall = values.get("wall");
    if wall > 0.0 && wall < THINNEST_WALL {
        return Err(MakerProblem::NoRoom { what: "The wall round the hollow is too thin" });
    }
    let chosen = values.count("shape");
    let shapes: Vec<&BlockShape> = if chosen == WHOLE_SET { SHAPES.iter().collect() } else { SHAPES.iter().skip(chosen).take(1).collect() };
    let mut pieces = Vec::new();
    for shape in shapes {
        pieces.extend(layers_of(shape, values, common)?);
    }
    Ok(pieces)
}

/// The layers of one shape: the whole ones, and the rings when there are layers between.
fn layers_of(shape: &BlockShape, values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (layers, sets, wall) = (values.count("layers"), values.count("sets"), values.get("wall"));
    // Each side is a little in, by half the play, so the blocks go side by side.
    let sides = moved_in(&shape.outline(values.get("square")), common.play() / 2.0);
    let outline = finished(&sides, common.relief());
    let whole = Piece::new(shape.solid_name(), outline.clone());
    if wall <= 0.0 {
        return Ok(vec![whole.copies(layers * sets)]);
    }
    let hollows = shrunk(&[sides], wall, ARC_STEP);
    if hollows.is_empty() {
        return Err(MakerProblem::NoRoom { what: "The wall leaves no hollow in the block" });
    }
    let mut pieces = vec![whole.copies(2 * sets)];
    if layers > 2 {
        let ring = hollows.into_iter().fold(Piece::new(shape.ring_name(), outline), |ring, hollow| ring.with_cut(hollow));
        pieces.push(ring.copies((layers - 2) * sets));
    }
    Ok(pieces)
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;
    use crate::geom::signed_area;

    #[test]
    fn it_makes_a_layer_and_a_ring_of_each_of_the_seven_shapes() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(pieces.len(), 14);
        for shape in &SHAPES {
            assert_eq!(named(&pieces, shape.solid_name()).count(), 2);
            assert_eq!(named(&pieces, shape.ring_name()).count(), 1);
        }
    }

    #[test]
    fn a_shape_is_four_squares_in_area_less_what_the_play_takes() {
        let pieces = built(&MAKER, &[("shape", 5.0), ("square", 50.0)]).unwrap();
        assert_eq!(pieces.len(), 2);
        let area = signed_area(named(&pieces, "T Layer").outline());
        assert!(area > 4.0 * 2500.0 - 600.0 && area < 4.0 * 2500.0, "{area}");
        let [wide, high] = size_of(named(&pieces, "T Layer").outline());
        assert!((wide - 149.8).abs() < 1e-9 && (high - 99.8).abs() < 1e-9, "{wide} {high}");
    }

    #[test]
    fn the_layers_make_the_height_asked_and_the_sets_the_number_of_blocks() {
        let pieces = built(&MAKER, &[("shape", 3.0), ("layers", 5.0), ("sets", 2.0)]).unwrap();
        assert_eq!(named(&pieces, "Square Layer").count(), 4);
        assert_eq!(named(&pieces, "Square Ring").count(), 6);
    }

    #[test]
    fn a_ring_has_the_hollow_the_wall_leaves() {
        let pieces = built(&MAKER, &[("shape", 0.0), ("square", 50.0), ("wall", 12.0)]).unwrap();
        let ring = named(&pieces, "Bar Ring");
        assert_eq!(ring.cuts().len(), 1);
        let [wide, high] = size_of(&ring.cuts()[0]);
        assert!((wide - (200.0 - 0.2 - 24.0)).abs() < 0.5 && (high - (50.0 - 0.2 - 24.0)).abs() < 0.5, "{wide} {high}");
        assert!(named(&pieces, "Bar Layer").cuts().is_empty());
    }

    /// Every shape's name, and its layer's and ring's, has its own French wording in the file, found once and with
    /// agreement, and none of them is a word another family already uses ("Straight" is "Droite", a line, there).
    #[test]
    fn every_shape_and_layer_name_has_its_own_french_wording() {
        let po = include_str!("../../../../../lang/fr.po");
        let wording_of = |name: &str| {
            let line = format!("msgid \"{name}\"\n");
            let found: Vec<_> = po.match_indices(&line).collect();
            assert_eq!(found.len(), 1, "{name} has one entry");
            let after = &po[found[0].0 + line.len()..];
            let msgstr = after.lines().next().unwrap_or_default();
            let wording = msgstr.trim_start_matches("msgstr \"").trim_end_matches('"').to_string();
            assert!(!wording.is_empty(), "{name} is translated");
            wording
        };
        let mut names: Vec<&str> = CHOICES.to_vec();
        for shape in &SHAPES {
            names.push(shape.solid_name());
            names.push(shape.ring_name());
        }
        for name in names {
            let wording = wording_of(name);
            for wrong in ["Droit ", "Droite", "Couche Carré", "Anneau Carré"] {
                assert!(!wording.contains(wrong), "{name}: {wording}");
            }
        }
        assert_eq!(wording_of("Bar Block"), "Bloc en barre");
        assert_eq!(wording_of("Bar Layer"), "Couche en barre");
        assert_eq!(wording_of("Square Layer"), "Couche carrée");
        assert_eq!(wording_of("Square Ring"), "Anneau carré");
        assert_eq!(wording_of("Square Block"), "Bloc carré");
        for name in ["Straight", "Square", "L", "S", "T", "Mirrored L", "Mirrored S"] {
            assert!(!CHOICES.contains(&name), "{name} belongs to other families' wording");
        }
    }

    #[test]
    fn without_a_wall_every_layer_is_whole() {
        let pieces = built(&MAKER, &[("shape", 1.0), ("wall", 0.0), ("layers", 4.0)]).unwrap();
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].count(), 4);
        assert!(pieces[0].cuts().is_empty());
    }

    #[test]
    fn with_two_layers_there_are_no_rings() {
        let pieces = built(&MAKER, &[("shape", 1.0), ("layers", 2.0)]).unwrap();
        assert_eq!(pieces.iter().map(Piece::name).collect::<Vec<_>>(), ["L Layer"]);
    }

    #[test]
    fn a_corner_where_the_shape_turns_in_is_cleared_for_the_block_that_fills_it() {
        let pieces = built(&MAKER, &[("shape", 1.0)]).unwrap();
        // An L has six corners; the one that turns in has a dog-bone.
        assert!(named(&pieces, "L Layer").outline().len() > 6);
        assert_eq!(built(&MAKER, &[("shape", 3.0)]).unwrap()[0].outline().len(), 4);
    }

    #[test]
    fn a_wall_too_thin_or_so_thick_it_leaves_no_hollow_is_refused() {
        assert!(matches!(built(&MAKER, &[("wall", 3.0)]), Err(MakerProblem::NoRoom { .. })));
        assert!(matches!(built(&MAKER, &[("wall", 30.0), ("square", 40.0)]), Err(MakerProblem::NoRoom { .. })));
    }
}
