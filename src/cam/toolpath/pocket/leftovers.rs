//! What a pocket's passes leave uncut: where the tool has to go to clear it.

use super::*;

/// Where the tool has to go to clear what the given moves left in a pocket: the middle of a bend or
/// a point, say, too far from any pass. A spot the tool can't reach without cutting into a wall is
/// left: a round tool can't get into a sharp corner.
pub(in crate::cam::toolpath) fn leftovers(field: &Field, tool: f64, centre_at: f64, allowance: f64, moves: &[Move]) -> Vec<P> {
    leftovers_after(field, tool, centre_at, allowance, moves, None)
}

/// The same, after a larger tool has cleared all it could: `cleared` is its radius and how far
/// from the walls its centre may go. Whatever lies within its radius of a place its centre reaches
/// is taken as gone; what's left (corners and slots too narrow for it) is what this tool clears.
pub(super) fn leftovers_after(
    field: &Field,
    tool: f64,
    centre_at: f64,
    allowance: f64,
    moves: &[Move],
    cleared: Option<(f64, f64)>,
) -> Vec<P> {
    let cell = field.cell.max(tool / 24.0);
    let (width, height) = ((field.nx - 1) as f64 * field.cell, (field.ny - 1) as f64 * field.cell);
    let (nx, ny) = ((width / cell) as usize + 1, (height / cell) as usize + 1);
    let at = |ix: usize, iy: usize| [field.x0 + ix as f64 * cell, field.y0 + iy as f64 * cell];
    // A touch of leeway, or the very edge of every pass would count as left behind.
    let reach = tool + cell * 0.15;
    let cells = (reach / cell).ceil() as i64 + 1;
    let disc: Vec<(i64, i64)> = (-cells..=cells)
        .flat_map(|y| (-cells..=cells).map(move |x| (x, y)))
        .filter(|(x, y)| ((x * x + y * y) as f64).sqrt() * cell <= reach + cell * 1.5)
        .collect();
    let mut covered = vec![false; nx * ny];
    if let Some((big, big_at)) = cleared {
        let reached: Vec<bool> = (0..nx * ny)
            .map(|i| {
                let p = at(i % nx, i / nx);
                field.sample(p[0], p[1]) >= big_at
            })
            .collect();
        if reached.iter().any(|r| *r) {
            let d = squared_distances(&reached, nx, ny);
            let limit = (big / cell) * (big / cell);
            for (c, dist) in covered.iter_mut().zip(&d) {
                *c = *dist <= limit;
            }
        }
    }
    let stamp = |covered: &mut Vec<bool>, p: P| {
        // Measured from where the tool really is, not the nearest cell: slivers are smaller than cells.
        let (ox, oy) = ((p[0] - field.x0) / cell, (p[1] - field.y0) / cell);
        let (fx, fy) = (ox.round() as i64, oy.round() as i64);
        let limit = (reach / cell) * (reach / cell);
        for (dx, dy) in &disc {
            let (x, y) = (fx + dx, fy + dy);
            let (ax, ay) = (x as f64 - ox, y as f64 - oy);
            if x >= 0 && y >= 0 && (x as usize) < nx && (y as usize) < ny && ax * ax + ay * ay <= limit {
                covered[y as usize * nx + x as usize] = true;
            }
        }
    };
    let spacing = (tool / 8.0).max(crate::geom::NEAR);
    for w in moves.windows(2) {
        if w[1].rapid {
            continue;
        }
        let (a, b) = ([w[0].p[0], w[0].p[1]], [w[1].p[0], w[1].p[1]]);
        let steps = (((b[0] - a[0]).hypot(b[1] - a[1]) / spacing).ceil() as usize).max(1);
        for k in 0..=steps {
            let t = k as f64 / steps as f64;
            stamp(&mut covered, [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    // Deepest in the pocket first, so that each spot clears as much as it can.
    let wall = allowance + cell;
    let mut left: Vec<(usize, usize, f64)> = Vec::new();
    for iy in 0..ny {
        for ix in 0..nx {
            if !covered[iy * nx + ix] {
                let p = at(ix, iy);
                let inside = field.sample(p[0], p[1]);
                if inside > wall {
                    left.push((ix, iy, inside));
                }
            }
        }
    }
    left.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut spots = Vec::new();
    for (ix, iy, inside) in left {
        if covered[iy * nx + ix] {
            continue;
        }
        let p = at(ix, iy);
        // The nearest place the tool fits, if any is close enough to reach this.
        let spot = if inside >= centre_at {
            Some(p)
        } else {
            let tool_cells = (tool - cell * 0.5) / cell;
            disc.iter()
                .filter(|(dx, dy)| (((dx * dx + dy * dy) as f64).sqrt()) <= tool_cells)
                .map(|(dx, dy)| ([p[0] + *dx as f64 * cell, p[1] + *dy as f64 * cell], dx * dx + dy * dy))
                .filter(|(q, _)| field.sample(q[0], q[1]) >= centre_at)
                .min_by_key(|(_, far)| *far)
                .map(|(q, _)| q)
        };
        if let Some(q) = spot {
            stamp(&mut covered, q);
            spots.push(q);
            if spots.len() >= 5000 {
                break;
            }
        }
    }
    spots
}
