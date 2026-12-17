//! The Royal Game of Ur: a board of twenty squares in three rows, with the tokens and the throwing sticks to play
//! it. The squares are shallow pockets, because a round cutter can't draw a fine line but scoops a flat square
//! well; the five rosette squares are left raised and have a star engraved on them, a single line the width of the
//! cutter, which a straight cutter makes without any V bit. A line that wide can't draw fine detail: the star has
//! four points, and its points and hollows are kept a cutter's width apart.

use crate::geom::{circle, rect, star, P};
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How many squares there are along the board, and across it.
const COLUMNS: usize = 8;
const ROWS: usize = 3;
/// The squares of the board, as (column, row): four columns of three, a bridge of two in the middle row, two more
/// columns of three.
const SQUARES: [[usize; 2]; 20] = [
    [0, 0],
    [0, 1],
    [0, 2],
    [1, 0],
    [1, 1],
    [1, 2],
    [2, 0],
    [2, 1],
    [2, 2],
    [3, 0],
    [3, 1],
    [3, 2],
    [4, 1],
    [5, 1],
    [6, 0],
    [6, 1],
    [6, 2],
    [7, 0],
    [7, 1],
    [7, 2],
];
/// The squares with a rosette, as (column, row).
const ROSETTES: [[usize; 2]; 5] = [[0, 0], [0, 2], [3, 1], [7, 0], [7, 2]];
/// How round the corners of the board are, in mm.
const BOARD_CORNER: f64 = 8.0;
/// How many points a rosette's star has: no more than a line as wide as the cutter can keep apart.
const STAR_POINTS: usize = 4;
/// How big a rosette's star is: the points and the hollows between them, as shares of a square. The hollows are
/// pushed out when the cutter's line would fill them in.
const STAR_OUTER: f64 = 0.42;
const STAR_INNER: f64 = 0.17;
/// How wide a token is, as a share of a square, and how big the mark engraved on it is, as a share of the token.
const TOKEN_SHARE: f64 = 0.8;
const MARK_SHARE: f64 = 0.3;
/// How many throwing sticks are made: four, as the game is played with four dice.
const STICKS: usize = 4;
/// How wide a stick is as a share of a square, and how long, in squares.
const STICK_WIDTH_SHARE: f64 = 0.4;
const STICK_LENGTH_SQUARES: f64 = 3.0;

/// The game's settings; lengths in mm. The squares are pockets the depth asked, no more than half the board.
const SETTINGS: &[Setting] = &[
    Setting::length("square", "Side of a square", 45.0, 40.0, 70.0),
    Setting::length("web", "Wood between the squares", 6.0, 4.0, 12.0),
    Setting::length("depth", "Depth of the squares", 2.0, 1.0, 6.0),
    Setting::length("border", "Border of the board", 14.0, 10.0, 40.0),
    Setting::count("tokens", "Tokens for each player", 7, 3, 10),
    Setting::check("sticks", "Throwing sticks to make", true),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "royal_game",
    family: Family::Games,
    name: "Royal Game of Ur",
    about: "The board of an ancient two-player race game, its squares scooped out and its rosettes engraved, with the tokens and sticks.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The board, the two kinds of tokens and the sticks.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (square, depth) = (values.get("square"), values.get("depth"));
    if depth > common.thickness() / 2.0 {
        return Err(MakerProblem::NoRoom { what: "The squares are deeper than half the board" });
    }
    let mut pieces = vec![board(values, common)?];
    let token = TOKEN_SHARE * square;
    let tokens = values.count("tokens");
    pieces.push(ring_token(token).copies(tokens));
    pieces.push(cross_token(token).copies(tokens));
    if values.on("sticks") {
        pieces.push(stick(square).copies(STICKS));
    }
    Ok(pieces)
}

/// The board: a plate with a pocket in each square but the rosettes, which have a star engraved on them. Refused
/// when the cutter's line is too wide for the star.
fn board(values: &Values, common: &Common) -> Result<Piece, MakerProblem> {
    let (square, web, depth, border) = (values.get("square"), values.get("web"), values.get("depth"), values.get("border"));
    let size = [COLUMNS as f64 * square + 2.0 * border, ROWS as f64 * square + 2.0 * border];
    let mut plate = Piece::new("Board", rect([size[0] / 2.0, size[1] / 2.0], size[0], size[1], BOARD_CORNER));
    for place in SQUARES {
        let middle = middle_of_square(place, square, border);
        if ROSETTES.contains(&place) {
            plate = plate.with_engraving(rosette_star(middle, square, common.cutter())?);
        } else {
            plate = plate.with_pocket(rect(middle, square - web, square - web, 0.0), depth);
        }
    }
    Ok(plate)
}

/// The line of the star on a rosette square, closed: its points as far out as the square lets them, its hollows far
/// enough in that two next to each other are a cutter's width apart, so the cutter's line doesn't fill them. Refused
/// when the points then stand out of the hollows by less than a cutter's width.
fn rosette_star(middle: P, square: f64, cutter: f64) -> Result<Vec<P>, MakerProblem> {
    let outer = STAR_OUTER * square;
    let half_turn_between_points = std::f64::consts::PI / STAR_POINTS as f64;
    let inner_apart = cutter / (2.0 * half_turn_between_points.sin());
    let inner = (STAR_INNER * square).max(inner_apart);
    if outer - inner < cutter {
        return Err(MakerProblem::NarrowerThanCutter { what: "An arm of a rosette's star", width: (outer - inner).max(0.0) });
    }
    let mut points = star(middle, outer, inner, STAR_POINTS);
    points.push(points[0]);
    Ok(points)
}

/// The middle of the square in this column and row, on a board with this border.
fn middle_of_square(place: [usize; 2], square: f64, border: f64) -> P {
    [border + (place[0] as f64 + 0.5) * square, border + (place[1] as f64 + 0.5) * square]
}

/// A token with a ring engraved on it.
fn ring_token(width: f64) -> Piece {
    let middle = [width / 2.0, width / 2.0];
    let token = Piece::new("Ring Token", circle(middle, width / 2.0));
    let mut ring = circle(middle, MARK_SHARE * width);
    ring.push(ring[0]);
    token.with_engraving(ring)
}

/// A token with a cross engraved on it.
fn cross_token(width: f64) -> Piece {
    let middle = [width / 2.0, width / 2.0];
    let reach = MARK_SHARE * width;
    let token = Piece::new("Cross Token", circle(middle, width / 2.0));
    let across = vec![[middle[0] - reach, middle[1]], [middle[0] + reach, middle[1]]];
    let up = vec![[middle[0], middle[1] - reach], [middle[0], middle[1] + reach]];
    token.with_engraving(across).with_engraving(up)
}

/// A throwing stick, with a line engraved across its marked end.
fn stick(square: f64) -> Piece {
    let (width, length) = (STICK_WIDTH_SHARE * square, STICK_LENGTH_SQUARES * square);
    let flat = Piece::new("Throwing Stick", rect([width / 2.0, length / 2.0], width, length, 0.0));
    let at = length * 0.85;
    flat.with_engraving(vec![[width * 0.2, at], [width * 0.8, at]])
}

#[cfg(test)]
mod tests {
    use super::super::made::{bounds, built, built_with_cutter, middle_of, named, size_of};
    use super::*;

    #[test]
    fn it_makes_the_board_two_kinds_of_tokens_and_the_sticks() {
        let pieces = built(&MAKER, &[]).unwrap();
        let names: Vec<_> = pieces.iter().map(|p| (p.name(), p.count())).collect();
        assert_eq!(names, [("Board", 1), ("Ring Token", 7), ("Cross Token", 7), ("Throwing Stick", 4)]);
        assert!(built(&MAKER, &[("sticks", 0.0)]).unwrap().iter().all(|p| p.name() != "Throwing Stick"));
    }

    #[test]
    fn the_board_has_twenty_squares_five_of_them_rosettes() {
        let pieces = built(&MAKER, &[]).unwrap();
        let board = named(&pieces, "Board");
        assert_eq!(board.pockets().len(), 15);
        assert_eq!(board.engraved().len(), 5);
        assert_eq!(SQUARES.len(), 20);
    }

    #[test]
    fn the_board_is_eight_squares_long_and_three_wide_with_its_border() {
        let pieces = built(&MAKER, &[("square", 50.0), ("border", 20.0)]).unwrap();
        let [long, wide] = size_of(named(&pieces, "Board").outline());
        assert!((long - (400.0 + 40.0)).abs() < 1e-9 && (wide - (150.0 + 40.0)).abs() < 1e-9, "{long} {wide}");
    }

    #[test]
    fn the_squares_have_the_shape_of_the_game_with_a_bridge_in_the_middle_row() {
        let pieces = built(&MAKER, &[("square", 50.0), ("border", 20.0)]).unwrap();
        let board = named(&pieces, "Board");
        let column = |x: f64| {
            let near = |pocket: &&(Vec<P>, f64)| (middle_of(&pocket.0)[0] - x).abs() < 1e-6;
            board.pockets().iter().filter(near).count()
        };
        // Every pocket of the bridge (columns 4 and 5) is in the middle row; the columns round it have three squares,
        // less the rosettes of the corners.
        assert_eq!(column(20.0 + 4.5 * 50.0), 1);
        assert_eq!(column(20.0 + 5.5 * 50.0), 1);
        assert_eq!(column(20.0 + 1.5 * 50.0), 3);
        assert_eq!(column(20.0 + 0.5 * 50.0), 1, "two of its three squares are rosettes");
        // The rosettes of the small block are on the outer corners, at the far end of the board.
        assert_eq!(column(20.0 + 6.5 * 50.0), 3);
        assert_eq!(column(20.0 + 7.5 * 50.0), 1, "two of its three squares are rosettes");
    }

    #[test]
    fn a_rosette_square_is_left_whole_and_has_its_star_on_it() {
        let pieces = built(&MAKER, &[("square", 50.0), ("border", 20.0)]).unwrap();
        let board = named(&pieces, "Board");
        let middle_of_the_rosette = [20.0 + 3.5 * 50.0, 20.0 + 1.5 * 50.0];
        let pocketed = board.pockets().iter().any(|(pocket, _)| {
            let (low, high) = bounds(pocket);
            low[0] < middle_of_the_rosette[0]
                && high[0] > middle_of_the_rosette[0]
                && low[1] < middle_of_the_rosette[1]
                && high[1] > middle_of_the_rosette[1]
        });
        assert!(!pocketed);
        let star_there = board.engraved().iter().any(|line| {
            let middle = middle_of(line);
            (middle[0] - middle_of_the_rosette[0]).abs() < 1e-6 && (middle[1] - middle_of_the_rosette[1]).abs() < 1e-6
        });
        assert!(star_there);
    }

    /// The points of a star's line without its last, which is the first again, and the distance between each point
    /// and the next but one: from tip to tip, or from hollow to hollow.
    fn gaps_between_like_points(line: &[P]) -> Vec<f64> {
        let points = &line[..line.len() - 1];
        let n = points.len();
        let mut gaps = Vec::new();
        for k in 0..n {
            let (a, b) = (points[k], points[(k + 2) % n]);
            gaps.push((a[0] - b[0]).hypot(a[1] - b[1]));
        }
        gaps
    }

    #[test]
    fn the_arms_of_a_rosette_star_are_a_cutters_width_apart_at_the_default_square_size_and_for_a_big_cutter() {
        for cutter in [6.0, 8.0, 10.0] {
            let pieces = built_with_cutter(&MAKER, &[], cutter).unwrap();
            for line in named(&pieces, "Board").engraved() {
                let gaps = gaps_between_like_points(line);
                let least = gaps.iter().cloned().fold(f64::MAX, f64::min);
                assert!(least >= cutter - 1e-9, "cutter {cutter}: points {least} apart");
            }
        }
    }

    #[test]
    fn the_star_is_scaled_to_the_square_and_has_four_points() {
        let pieces = built(&MAKER, &[("square", 60.0)]).unwrap();
        let line = &named(&pieces, "Board").engraved()[0];
        assert_eq!(line.len(), 2 * STAR_POINTS + 1);
        let [wide, tall] = size_of(line);
        assert!((wide - 2.0 * STAR_OUTER * 60.0).abs() < 1e-6 && (tall - 2.0 * STAR_OUTER * 60.0).abs() < 1e-6, "{wide} {tall}");
        assert!(wide < 60.0, "the star stays inside its square");
    }

    #[test]
    fn a_cutter_too_wide_for_the_star_of_a_small_square_is_refused_with_its_width() {
        let refused = built_with_cutter(&MAKER, &[("square", 40.0)], 12.0);
        assert!(matches!(refused, Err(MakerProblem::NarrowerThanCutter { what: "An arm of a rosette's star", .. })), "{refused:?}");
        assert!(built_with_cutter(&MAKER, &[("square", 70.0)], 12.0).is_ok());
    }

    #[test]
    fn the_pockets_are_as_deep_as_asked_and_a_board_too_thin_for_them_refuses() {
        let pieces = built(&MAKER, &[("depth", 4.0)]).unwrap();
        assert!(named(&pieces, "Board").pockets().iter().all(|(_, depth)| *depth == 4.0));
        let thin = Common::new(6.0, 6.0, 0.1);
        let mut deep = Values::starting(SETTINGS);
        deep.set(&SETTINGS[2], 4.0);
        assert!(matches!(MAKER.pieces(&deep, &thin), Err(MakerProblem::NoRoom { .. })));
    }

    #[test]
    fn a_token_is_smaller_than_a_square_and_every_pocket_is_as_wide_as_the_square_less_the_web() {
        let pieces = built(&MAKER, &[("square", 40.0), ("web", 12.0)]).unwrap();
        let token = size_of(named(&pieces, "Ring Token").outline());
        assert!((token[0] - 32.0).abs() < 0.1 && (token[1] - 32.0).abs() < 0.1, "{token:?}");
        let pocket = size_of(&named(&pieces, "Board").pockets()[0].0);
        assert!((pocket[0] - 28.0).abs() < 1e-9 && (pocket[1] - 28.0).abs() < 1e-9, "{pocket:?}");
    }
}
