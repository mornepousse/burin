//! A jigsaw puzzle: a grid of pieces, each with a round knob standing out of some edges and a socket in the
//! others. A round cutter makes every piece with one pass round it, so every curve is rounded to the cutter's
//! radius, and the neck of a knob and the space under its head are wide enough for the cutter to go into: the
//! knobs are big. The pieces are drawn a little in from the grid, by the play, so they fit together.

use super::jigsaw_grid::Grid;
use super::jigsaw_knob::Knob;
use crate::geom::P;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How long the neck of a knob is, as a share of a piece's size.
const NECK_LENGTH_SHARE: f64 = 0.1;

/// The puzzle's settings. The neck and the knob are shares of a piece's size, in hundredths; a piece smaller than
/// a cutter's neck needs is refused, with how narrow the neck would be.
const SETTINGS: &[Setting] = &[
    Setting::count("columns", "Pieces across", 4, 2, 8),
    Setting::count("rows", "Pieces down", 3, 2, 8),
    Setting::length("size", "Size of a piece (the knobs are big: a cutter must go into them)", 80.0, 60.0, 200.0),
    Setting::count("knob", "Size of the head of a knob (% of a piece)", 26, 22, 34),
    Setting::count("neck", "Width of the neck of a knob (% of a piece)", 14, 10, 20),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "jigsaw",
    family: Family::Games,
    name: "Jigsaw Puzzle",
    about: "A puzzle of pieces with big round knobs that a round cutter can cut, each piece cut once round.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// A piece in its place in the puzzle.
struct Placed {
    column: usize,
    row: usize,
    outline: Vec<P>,
}

/// The pieces, each moved to its own origin and called a corner, an edge or an inner piece.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (columns, rows) = (values.count("columns"), values.count("rows"));
    let placed = assembled(values, common)?;
    let pieces = placed.into_iter().map(|piece| {
        let name = kind_of(piece.column, piece.row, columns, rows);
        Piece::new(name, moved_to_origin(&piece.outline))
    });
    Ok(pieces.collect())
}

/// Every piece where it is in the finished puzzle, a corner of the first at the origin.
fn assembled(values: &Values, common: &Common) -> Result<Vec<Placed>, MakerProblem> {
    let (columns, rows, size) = (values.count("columns"), values.count("rows"), values.get("size"));
    let head = values.count("knob") as f64 / 100.0 * size;
    let neck = values.count("neck") as f64 / 100.0 * size;
    let knob = Knob::new(size, neck, head, NECK_LENGTH_SHARE * size, common)?;
    let grid = Grid::new(columns, rows, size, knob, common.play());
    let mut placed = Vec::with_capacity(columns * rows);
    for row in 0..rows {
        for column in 0..columns {
            placed.push(Placed { column, row, outline: grid.piece(column, row)? });
        }
    }
    Ok(placed)
}

/// What a piece in this column and row is called: by where it is in the puzzle.
fn kind_of(column: usize, row: usize, columns: usize, rows: usize) -> &'static str {
    let on_side = [column == 0 || column + 1 == columns, row == 0 || row + 1 == rows];
    match on_side {
        [true, true] => "Corner Piece",
        [false, false] => "Inner Piece",
        _ => "Edge Piece",
    }
}

/// The outline moved so its lowest left corner is at the origin.
fn moved_to_origin(outline: &[P]) -> Vec<P> {
    let left = outline.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
    let low = outline.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    outline.iter().map(|p| [p[0] - left, p[1] - low]).collect()
}

#[cfg(test)]
mod tests {
    use super::super::jigsaw_knob::cutter_reaches_everywhere;
    use super::super::made::{built, built_with_cutter};
    use super::*;
    use crate::geom::regions::{grown, loops_of, overlay};
    use crate::geom::signed_area;
    use i_overlay::core::overlay_rule::OverlayRule;

    /// The values at their start but for these.
    fn values(changes: &[(&str, f64)]) -> Values {
        let mut values = Values::starting(SETTINGS);
        for (key, v) in changes {
            values.set(SETTINGS.iter().find(|s| s.key() == *key).unwrap(), *v);
        }
        values
    }

    fn common() -> Common {
        Common::new(18.0, 6.0, 0.2)
    }

    /// The area of the loops (the sum of their signed areas).
    fn area(loops: &[Vec<P>]) -> f64 {
        loops.iter().map(|l| signed_area(l)).sum()
    }

    #[test]
    fn it_has_a_piece_for_each_place_in_the_grid() {
        let pieces = built(&MAKER, &[("columns", 5.0), ("rows", 3.0)]).unwrap();
        assert_eq!(pieces.len(), 15);
        let of = |name: &str| pieces.iter().filter(|p| p.name() == name).count();
        assert_eq!((of("Corner Piece"), of("Edge Piece"), of("Inner Piece")), (4, 8, 3));
    }

    #[test]
    fn pieces_beside_each_other_do_not_overlap() {
        let placed = assembled(&values(&[]), &common()).unwrap();
        let find = |column: usize, row: usize| placed.iter().find(|p| p.column == column && p.row == row).unwrap();
        for piece in &placed {
            for (column, row) in [(piece.column + 1, piece.row), (piece.column, piece.row + 1)] {
                if column >= 4 || row >= 3 {
                    continue;
                }
                let other = find(column, row);
                let both = overlay(std::slice::from_ref(&piece.outline), std::slice::from_ref(&other.outline), OverlayRule::Intersect);
                assert!(area(&loops_of(&both)) < 1e-3, "({}, {}) and ({column}, {row}) overlap", piece.column, piece.row);
            }
        }
    }

    #[test]
    fn the_gap_between_pieces_is_the_play_and_no_more() {
        let common = common();
        let placed = assembled(&values(&[]), &common).unwrap();
        let reach = common.play() / 2.0 + 0.02;
        let mut covered: Vec<Vec<P>> = Vec::new();
        for piece in &placed {
            let wider = grown(std::slice::from_ref(&piece.outline), reach, false, 0.01);
            covered = loops_of(&overlay(&covered, &wider, OverlayRule::Union));
        }
        let puzzle = vec![[0.0, 0.0], [320.0, 0.0], [320.0, 240.0], [0.0, 240.0]];
        let left_over = overlay(&[puzzle], &covered, OverlayRule::Difference);
        // Only the four outer corners, which are rounded when grown, are not covered.
        assert!(area(&loops_of(&left_over)) < 1.0, "{}", area(&loops_of(&left_over)));
        let all: f64 = placed.iter().map(|p| signed_area(&p.outline)).sum();
        assert!(all < 320.0 * 240.0 && all > 320.0 * 240.0 - 3.0 * 0.2 * 4000.0, "{all}");
    }

    #[test]
    fn a_cutter_goes_everywhere_round_every_piece_it_is_made_for() {
        for cutter in [6.0, 8.0] {
            let placed = assembled(&values(&[]), &Common::new(18.0, cutter, 0.2)).unwrap();
            for piece in &placed {
                assert!(
                    cutter_reaches_everywhere(std::slice::from_ref(&piece.outline), cutter / 2.0),
                    "({}, {}) at {cutter}",
                    piece.column,
                    piece.row
                );
            }
        }
    }

    #[test]
    fn an_inner_piece_has_as_much_knob_as_socket() {
        let placed = assembled(&values(&[]), &common()).unwrap();
        let inner = placed.iter().find(|p| p.column == 1 && p.row == 1).unwrap();
        let square = 80.0 * 80.0;
        let thin_by = square - signed_area(&inner.outline);
        // Two knobs out and two sockets in: it is as big as a square less the play round it.
        assert!(thin_by > 0.0 && thin_by < 4.0 * 80.0 * 0.2, "{thin_by}");
    }

    #[test]
    fn the_knobs_alternate_so_each_has_its_socket() {
        let placed = assembled(&values(&[("columns", 2.0), ("rows", 2.0)]), &common()).unwrap();
        let (a, b) = (&placed[0], &placed[1]);
        // The first piece's right edge has a knob in the second, or the other way round: their areas differ by two knobs.
        assert!((signed_area(&a.outline) - signed_area(&b.outline)).abs() > 1.0);
    }

    #[test]
    fn a_cutter_too_big_for_the_necks_gets_a_problem_with_its_width() {
        let refused = built_with_cutter(&MAKER, &[], 12.0);
        let Err(MakerProblem::NarrowerThanCutter { width, .. }) = refused else { panic!("{refused:?}") };
        assert!(width < 12.0 && width > 5.0, "{width}");
    }

    #[test]
    fn pieces_too_small_for_the_knobs_are_refused() {
        let refused = built(&MAKER, &[("size", 60.0), ("knob", 34.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
