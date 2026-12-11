//! Nesting parts by their true shape.

use super::cells::Rows;
use super::shape_grid::{ShapeGrid, Way};
use super::{ByShape, Settings, Shape, ShapeLaid, ShapePlace, Sheet, NO_TURN};
use crate::geometry::geom::{self, Path};

/// Nests by true shape. The sheet (or the `outline` to nest in) and each part are drawn on a grid
/// of cells, about 200 across the sheet; a part's cells are those its material touches, grown by
/// half the gap between parts, so two parts never come closer than the gap. Biggest parts first,
/// each in every allowed turn (and mirrored, if asked) goes to the first free place from the chosen
/// corner, in rows along the chosen direction; the turn that lands earliest wins. With part in
/// part, holes stay free for smaller parts; without, a part is filled in. A part with no room
/// left starts a new sheet (or, in an outline, is left out).
pub fn by_shape(parts: &[Shape], sheet: &Sheet, outline: Option<&Path>, set: &Settings) -> ByShape {
    let grid = ShapeGrid::new(sheet, outline, set);
    // A part with nothing closed is left alone. What fills the room left comes last, and the
    // biggest first.
    let area = |s: &Shape| geom::bbox(&s.outlines).map_or(0.0, |(l, h)| (h[0] - l[0]) * (h[1] - l[1]));
    let mut order: Vec<(usize, f64)> =
        parts.iter().enumerate().filter(|(_, s)| !s.outlines.is_empty()).map(|(i, s)| (i, area(s))).collect();
    order.sort_by(|a, b| parts[a.0].fills.cmp(&parts[b.0].fills).then(b.1.total_cmp(&a.1)));
    let step = if set.turn_step > 0.0 { set.turn_step } else { NO_TURN };
    let turns: Vec<f64> = (0..).map(|k| k as f64 * step).take_while(|a| *a < NO_TURN - geom::SAME).collect();
    let flips: &[bool] = if set.mirror { &[false, true] } else { &[false] };
    let mut sheets: Vec<Rows> = vec![grid.blank(outline)];
    // What's on the sheet already takes its room first.
    if !sheet.there.is_empty() {
        grid.claim_existing(&mut sheets[0], &sheet.there, set.clear);
    }
    let mut out = ByShape::default();
    let mut copied = 0;
    for (i, _) in order {
        let part = &parts[i];
        // A part with no points takes no room.
        let Some((lo, hi)) = geom::bbox(&part.outlines) else { continue };
        let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let (turns, flips): (&[f64], &[bool]) = if part.may_turn { (&turns, flips) } else { (&[0.0], &[false]) };
        let ways = grid.ways(&part.outlines, centre, turns, flips, set.part_in_part);
        // The first place for it on a sheet; none and it's left out.
        let Some(first) = grid.first_spot(&mut sheets, &ways, outline.is_none()) else {
            out.left_out += 1;
            continue;
        };
        // Each place it takes: the first for itself, the others for its copies if it fills the room left.
        let places = grid.take_places(&mut sheets, &ways, first, part.fills, &mut copied);
        let places = places.into_iter().map(|(sheet, (w, ox, oy))| {
            let Way { turn, flip, origin, .. } = &ways[w];
            let to = [grid.lo[0] + ox as f64 * grid.cell, grid.lo[1] + oy as f64 * grid.cell];
            ShapePlace { sheet, turn: *turn, flip: *flip, shift: [to[0] - origin[0], to[1] - origin[1]] }
        });
        out.laid.push(ShapeLaid { part: i, centre, places: places.collect() });
    }
    out.sheets = sheets.len();
    out
}
