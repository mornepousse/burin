//! What is left uncut between two rings, as pieces of ring and as strokes.

use super::*;

/// What lies past the reach of a ring at `level` (its level and the tool's `radius` in) and out
/// of reach of the next, at `next_level` (its region grown by the radius): each piece's outline
/// and its middle line, out and back. Slivers thinner than a grid cell are left out.
pub(in crate::toolpath) fn leftover_pieces(
    field: &Field,
    loops: &[Vec<P>],
    level: f64,
    next_level: f64,
    radius: f64,
    tolerance: f64,
) -> Vec<(Vec<P>, Vec<P>)> {
    let engine = tolerance * OFFSET_TOLERANCE_SHARE;
    let arc = |l: f64| (8.0 * engine / l.max(field.cell)).sqrt().clamp(0.02, 0.5);
    let beyond = burin_geometry::geom::regions::shrunk(loops, level + radius, arc(level + radius));
    let inner = burin_geometry::geom::regions::shrunk(loops, next_level, arc(next_level));
    if beyond.is_empty() {
        return Vec::new();
    }
    let reached = if inner.is_empty() { Vec::new() } else { burin_geometry::geom::regions::shrunk(&inner, -radius, arc(radius)) };
    let pieces = burin_geometry::geom::regions::overlay(&beyond, &reached, i_overlay::core::overlay_rule::OverlayRule::Difference);
    let mut out = Vec::new();
    for piece in pieces {
        let Some(outline) = piece.first() else { continue };
        let n = outline.len();
        let perimeter: f64 = (0..n).map(|k| (outline[(k + 1) % n][0] - outline[k][0]).hypot(outline[(k + 1) % n][1] - outline[k][1])).sum();
        if n < 3 || signed_area(outline).abs() <= field.cell * perimeter {
            continue;
        }
        // Climbing the field can leave a small piece on its high side: what is outside the piece
        // (by more than a grid cell) is not its middle.
        let around = [Path::closed(outline.clone())];
        let inside = |q: &P| {
            inside_even_odd(around.iter(), *q)
                || (0..n).any(|k| burin_geometry::geom::dist2_seg(*q, outline[k], outline[(k + 1) % n]) <= field.cell * field.cell)
        };
        let middle: Vec<P> = middle_line_of(field, outline, true).into_iter().filter(inside).collect();
        if middle.len() < 2 {
            continue;
        }
        out.push((
            outline.clone(),
            without_repeats(burin_geometry::geom::simplify_loop(&middle, field.cell * STROKE_THIN_CELLS), field.cell),
        ));
    }
    out
}

/// Of the leftover pieces, the middles of those the next ring's path, with its ears, comes within
/// the tool's radius of somewhere but not all round.
pub(in crate::toolpath) fn leftover_strokes(
    field: &Field,
    pieces: &[(Vec<P>, Vec<P>)],
    radius: f64,
    next: &[Vec<P>],
    whole: &[Vec<P>],
) -> Vec<Vec<P>> {
    let segments: Vec<(P, P)> = next.iter().flat_map(|r| (0..r.len()).map(move |k| (r[k], r[(k + 1) % r.len()]))).collect();
    let near_next = |q: P| segments.iter().any(|(a, b)| burin_geometry::geom::dist2_seg(q, *a, *b) <= (radius * 1.02 + field.cell).powi(2));
    // A whole loop the stroke along the middle before already cuts is the same piece again: the
    // same size, round the same place.
    let bounds = |l: &[P]| {
        l.iter()
            .fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), q| ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])]))
    };
    let same = |a: &[P], b: &[P]| {
        let ((la, ha), (lb, hb)) = (bounds(a), bounds(b));
        (0..2).all(|k| (la[k] - lb[k]).abs() <= field.cell * 2.0 && (ha[k] - hb[k]).abs() <= field.cell * 2.0)
    };
    pieces
        .iter()
        .filter(|(outline, _)| !outline.iter().all(|q| near_next(*q)) && !whole.iter().any(|w| same(w, outline)))
        .map(|(_, middle)| middle.clone())
        .collect()
}
