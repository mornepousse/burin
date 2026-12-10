//! Machining the 3D model: roughing, finishing, and what a smaller tool still has to take.

use super::*;

/// Where 3D finishing with `tool` still has something to take after `before`, a larger tool:
/// cells where the smaller tool's tip goes deeper than the larger one's by more than 1% of its
/// diameter, grown by its radius so the passes run into what was finished already. Other CAM
/// programs' rest machining works from the same comparison of the two tools.
///
/// `floor`: how deep both of them go at most, for roughing at that level.
fn rest_cells(theirs: &Grid, tip: &Grid, tool: &Tool, floor: f32) -> Vec<bool> {
    let tol = (tool.dia * 0.01).max(tip.cell * 0.05);
    let left = |mine: f32, theirs: f32| (theirs.max(floor) - mine.max(floor)) as f64 > tol;
    let mark: Vec<bool> = tip.data.iter().zip(&theirs.data).map(|(mine, theirs)| left(*mine, *theirs)).collect();
    grow_marks(&mark, tip.nx, tip.ny, (tool.dia / 2.0 / tip.cell).ceil() as usize)
}

pub(super) fn machine_model(e: &mut Emit, op: &Op, surface: &Grid, top: f64, job: &JobSize) {
    let tip = tool_surface(surface, op.tool.kind, op.tool.dia, op.tool.angle);
    let step = step_of(op).max(surface.cell);
    let allow = op.allowance;
    let along = surface.cell;
    let at = |x: f64, y: f64| tip.sample(x, y) as f64 - top + allow;
    let rect = [Path::closed(crate::geom::rect([job.width / 2.0, job.height / 2.0], job.width, job.height, 0.0))];
    let limits: &[Path] = if op.paths.is_empty() || op.boundary == Boundary::Material { &rect } else { &op.paths };
    let margin = op.boundary_offset.max(0.0) + op.tool.dia;
    let Some(field) = Field::build(limits, margin, 800) else { return };
    let offset = op.boundary_offset;
    let inside = |x: f64, y: f64| field.sample(x, y) >= -offset && (0.0..=job.width).contains(&x) && (0.0..=job.height).contains(&y);
    // The field was built from these limits, so they have a box.
    let (lo, hi) = bbox(limits).unwrap();
    let lo = [lo[0] - offset, lo[1] - offset];
    let hi = [hi[0] + offset, hi[1] + offset];
    let mut levels: Vec<Option<f64>> = Vec::new();
    if op.kind == OpKind::Rough3D && op.z_level {
        let lowest = tip.data.iter().copied().fold(f32::MAX, f32::min) as f64 - top + allow;
        let n = pass_count(0.0, -lowest, op.tool.pass_depth);
        levels.extend((1..=n).map(|i| Some(lowest * i as f64 / n as f64)));
    } else {
        levels.push(None);
    }
    // After larger tools: only what they couldn't reach, at each level.
    let theirs = op.last_clearance().filter(|_| op.rest_only).map(|before| tool_surface(surface, before.kind, before.dia, before.angle));
    let rests: Vec<Option<Vec<bool>>> = levels
        .iter()
        .map(|level| {
            let floor = level.map_or(f32::MIN, |l| (l + top - allow) as f32);
            theirs.as_ref().map(|theirs| rest_cells(theirs, &tip, &op.tool, floor))
        })
        .collect();
    let in_rest = |li: usize, x: f64, y: f64| {
        rests[li].as_ref().is_none_or(|m| {
            let (ix, iy) = (
                (x / tip.cell).round().clamp(0.0, (tip.nx - 1) as f64) as usize,
                (y / tip.cell).round().clamp(0.0, (tip.ny - 1) as f64) as usize,
            );
            m[iy * tip.nx + ix]
        })
    };
    let boundary_ring = |e: &mut Emit| {
        for pts in field.contours(-offset) {
            let (x0, y0) = (pts[0][0], pts[0][1]);
            e.go_to(x0, y0, at(x0, y0));
            for p in pts.iter().chain(std::iter::once(&pts[0])) {
                e.feed(p[0], p[1], at(p[0], p[1]));
            }
            e.retract();
        }
    };
    let angle = if op.raster_along_x { op.raster_angle } else { op.raster_angle + 90.0 };
    // Rest machining works in rows, which can stop and start where there is something left.
    let offset_strategy = op.kind == OpKind::Finish3D && !op.raster && theirs.is_none();
    if op.kind == OpKind::Rough3D && op.profile_pass == ProfilePass::First && theirs.is_none() {
        boundary_ring(e);
    }
    let depth_first = op.kind == OpKind::Rough3D && op.z_level && op.depth_first && levels.len() > 1 && !offset_strategy;
    let cell_of = |x: f64, y: f64| {
        let (ix, iy) = (
            (x / tip.cell).round().clamp(0.0, (tip.nx - 1) as f64) as usize,
            (y / tip.cell).round().clamp(0.0, (tip.ny - 1) as f64) as usize,
        );
        iy * tip.nx + ix
    };
    // One level's rows, in a region of the grid when one is given.
    let rows_at = |e: &mut Emit, li: usize, above: f64, region: Option<&Vec<bool>>| {
        let level = levels[li];
        let mut forward = true;
        for row in scan_rows(lo, hi, angle, step) {
            let needed = |x: f64, y: f64| {
                inside(x, y)
                    && in_rest(li, x, y)
                    && (level.is_none() || at(x, y) < above - crate::geom::NEAR)
                    && region.is_none_or(|m| m[cell_of(x, y)])
            };
            let mut spans = row_spans(row, along, &needed);
            if spans.is_empty() {
                continue;
            }
            if !forward {
                spans.reverse();
            }
            for (a, b) in spans {
                let (from, to) = if forward { (a, b) } else { (b, a) };
                let z_of = |x: f64, y: f64| level.map_or(at(x, y), |l| at(x, y).max(l));
                e.go_to(from[0], from[1], z_of(from[0], from[1]));
                let d = (to[0] - from[0]).hypot(to[1] - from[1]);
                let parts = ((d / along).ceil() as usize).max(1);
                for k in 1..=parts {
                    let t = k as f64 / parts as f64;
                    let (x, y) = (from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t);
                    e.feed(x, y, z_of(x, y));
                }
                e.retract();
            }
            forward = !forward;
        }
    };
    // The separate parts of what level `li` has to cut, within `within` when given: each the
    // grid cells it holds, joined side by side.
    let regions = |within: Option<&Vec<bool>>, li: usize| -> Vec<Vec<usize>> {
        // From the top of the material: what's already at it needs nothing.
        // Only the last level is None (the model's own surface), so the one above any level is a height.
        let above = if li == 0 { 0.0 } else { levels[li - 1].unwrap() };
        let (nx, ny) = (tip.nx, tip.ny);
        let wanted = |c: usize| {
            let (x, y) = ((c % nx) as f64 * tip.cell, (c / nx) as f64 * tip.cell);
            within.is_none_or(|m| m[c]) && inside(x, y) && in_rest(li, x, y) && at(x, y) < above - crate::geom::NEAR
        };
        let mut seen = vec![false; nx * ny];
        let mut out = Vec::new();
        for start in 0..nx * ny {
            if seen[start] || !wanted(start) {
                continue;
            }
            let (mut part, mut queue) = (Vec::new(), vec![start]);
            seen[start] = true;
            while let Some(c) = queue.pop() {
                part.push(c);
                let (x, y) = (c % nx, c / nx);
                let around = [(x > 0).then(|| c - 1), (x + 1 < nx).then(|| c + 1), (y > 0).then(|| c - nx), (y + 1 < ny).then(|| c + nx)];
                for n in around.into_iter().flatten() {
                    if !seen[n] && wanted(n) {
                        seen[n] = true;
                        queue.push(n);
                    }
                }
            }
            out.push(part);
        }
        out
    };
    // Takes out the region nearest the tool.
    let nearest_region = |e: &Emit, list: &mut Vec<Vec<usize>>| -> Option<Vec<usize>> {
        let last = e.last();
        let near = |part: &Vec<usize>| {
            part.iter()
                .map(|c| ((c % tip.nx) as f64 * tip.cell - last[0]).hypot((c / tip.nx) as f64 * tip.cell - last[1]))
                .fold(f64::MAX, f64::min)
        };
        let k = (0..list.len()).min_by(|a, b| near(&list[*a]).total_cmp(&near(&list[*b])))?;
        Some(list.swap_remove(k))
    };
    for li in 0..levels.len() {
        // Only the last level is None, so the one above any level is a height.
        let above = if li == 0 { top.max(0.0) } else { levels[li - 1].unwrap() };
        if offset_strategy {
            let mut ring_level = -offset;
            loop {
                let rings = field.contours(ring_level);
                if rings.is_empty() {
                    break;
                }
                for pts in rings {
                    let pts = oriented(pts, op.climb);
                    let (x0, y0) = (pts[0][0], pts[0][1]);
                    e.go_to(x0, y0, at(x0, y0));
                    let n = pts.len();
                    for i in 1..=n {
                        let (a, b) = (pts[i - 1], pts[i % n]);
                        let d = (b[0] - a[0]).hypot(b[1] - a[1]);
                        let parts = ((d / along).ceil() as usize).max(1);
                        for k in 1..=parts {
                            let t = k as f64 / parts as f64;
                            let (x, y) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
                            e.feed(x, y, at(x, y));
                        }
                    }
                    e.retract();
                }
                ring_level += step;
            }
            continue;
        }
        if depth_first {
            break;
        }
        rows_at(e, li, above, None);
    }
    // Depth first: a region of the first level, then each separate part of it still to cut one
    // level down, the nearest first, each down to the bottom before the next, and so on.
    if depth_first {
        let mut frames: Vec<(usize, Vec<Vec<usize>>)> = vec![(0, regions(None, 0))];
        let mut member = vec![false; tip.nx * tip.ny];
        while let Some((li, mut siblings)) = frames.pop() {
            let Some(next) = nearest_region(e, &mut siblings) else { continue };
            frames.push((li, siblings));
            for c in &next {
                member[*c] = true;
            }
            // Only the last level is None (the model's own surface), so the one above any level is a height.
            let above = if li == 0 { 0.0 } else { levels[li - 1].unwrap() };
            rows_at(e, li, above, Some(&member));
            let below = if li + 1 < levels.len() { regions(Some(&member), li + 1) } else { Vec::new() };
            for c in &next {
                member[*c] = false;
            }
            if !below.is_empty() {
                frames.push((li + 1, below));
            }
        }
    }
    if op.kind == OpKind::Rough3D && op.profile_pass == ProfilePass::Last && theirs.is_none() {
        boundary_ring(e);
    }
}
