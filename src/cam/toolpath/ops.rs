//! The small operations: drilling, engraving, flutes, chamfers, threads, photos, textures and mouldings.

use super::*;

pub(super) fn drill(e: &mut Emit, op: &Op) {
    let mut centres: Vec<(Vec<P>, bool)> = op
        .paths
        .iter()
        .filter_map(|path| bbox([path]))
        .map(|(lo, hi)| (vec![[(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]], false))
        .collect();
    let from = e.last();
    centres = match op.order_choices {
        Some(choices) => best_order(centres, wanted_order(op, choices), from),
        None => sort_paths(centres, op.order, from),
    };
    for (c, _) in centres {
        let (x, y) = (c[0][0], c[0][1]);
        e.retract();
        let safe = e.m.safe_z();
        e.rapid([x, y, safe]);
        // Down fast to the plunge gap above the material, then drill from there, as the saved jobs
        // do (a fast move to 0.2 or 1 mm above the top before every hole); as `Emit::go_to` does.
        let near = e.z_at(x, y, 0.0) + e.m.plunge_gap();
        let gap = near < safe && near >= e.z_at(x, y, -op.start_depth);
        if gap {
            e.rapid([x, y, near]);
        }
        if op.peck && op.tool.pass_depth > 0.0 {
            let stops = peck_depths(op.start_depth, op.cut_depth, op.tool.pass_depth);
            for (i, z) in stops.iter().enumerate() {
                e.feed(x, y, *z);
                if i + 1 < stops.len() {
                    if op.retract_gap > 0.0 {
                        let lift = if op.retract_to_start { -op.start_depth + op.retract_gap } else { *z + op.retract_gap };
                        e.rapid([x, y, lift]);
                    } else {
                        // Out of the hole altogether, then down fast again.
                        e.rapid([x, y, safe]);
                        if gap {
                            e.rapid([x, y, near]);
                        }
                    }
                }
            }
            e.rapid([x, y, safe]);
        } else {
            e.feed(x, y, -op.cut_depth);
            e.rapid([x, y, safe]);
        }
    }
}

/// Outline and optional fill at one depth, for marking and drag tools.
pub(super) fn engrave(e: &mut Emit, op: &Op) {
    let z = -op.cut_depth;
    let step = step_of(op);
    let lines: Vec<Path> = op.paths.clone();
    if op.fill {
        if let Some(field) = Field::build(&op.paths, op.tool.dia.max(step), 900) {
            // The field was built, so there are closed shapes and a box round them.
            let (lo, hi) = bbox(&op.paths).unwrap();
            if op.hatch {
                let mut angles = vec![op.raster_angle];
                if op.cross_hatch {
                    angles.push(op.raster_angle + 90.0);
                }
                for a in angles {
                    cut_rows(e, scan_rows(lo, hi, a, step), field.cell, z, &[], &|x, y| field.sample(x, y) >= 0.0, false, None);
                }
            } else {
                let mut level = step;
                loop {
                    let rings = field.contours(level);
                    if rings.is_empty() {
                        break;
                    }
                    for pts in rings {
                        e.go_to(pts[0][0], pts[0][1], z);
                        walk(e, &pts, true, z, op, None, None);
                        e.retract();
                    }
                    level += step;
                }
            }
        }
    }
    for p in lines.iter().filter(|p| p.pts.len() >= 2) {
        e.go_to(p.pts[0][0], p.pts[0][1], z);
        walk(e, &p.pts, p.closed, z, op, None, None);
        e.retract();
    }
}

/// Follows each line with the depth easing in and out along its length.
pub(super) fn flute(e: &mut Emit, op: &Op) {
    let start_z = -op.start_depth;
    for p in op.paths.iter().filter(|p| p.pts.len() >= 2) {
        let mut pts = p.pts.clone();
        if p.closed {
            pts.push(pts[0]);
        }
        let total: f64 = pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        if total <= 0.0 {
            continue;
        }
        let share = (op.flute_ramp / 100.0).clamp(0.01, 1.0);
        let ramp = match op.flute_ends {
            // Two ramps meet in the middle at most.
            FluteEnds::Both => total * share / 2.0,
            _ => total * share,
        };
        let eased = |s: f64| -> f64 {
            let from_start = s / ramp;
            let from_end = (total - s) / ramp;
            match op.flute_ends {
                FluteEnds::Both => from_start.min(from_end).clamp(0.0, 1.0),
                FluteEnds::Start => from_start.clamp(0.0, 1.0),
                FluteEnds::End => from_end.clamp(0.0, 1.0),
            }
        };
        // Short steps, so the slope of the ramp is followed closely.
        let step = (ramp / 24.0).max(total / 2000.0);
        for z in depths(op) {
            let depth_at = |s: f64| start_z + (z - start_z) * eased(s);
            e.go_to(pts[0][0], pts[0][1], depth_at(0.0));
            let mut run = 0.0;
            for w in pts.windows(2) {
                let len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                let n = ((len / step).ceil() as usize).max(1);
                for i in 1..=n {
                    let t = i as f64 / n as f64;
                    e.feed(w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t, depth_at(run + len * t));
                }
                run += len;
            }
            e.retract();
        }
    }
}

/// How deep a V-bit goes to cut a chamfer of the chosen width.
pub fn chamfer_depth(op: &Op) -> f64 {
    op.chamfer_width.max(0.0) / (op.tool.angle.to_radians() / 2.0).tan().max(1e-3)
}

/// Runs the tip of a V-bit along each line, deep enough for the chamfer's width.
pub(super) fn chamfer(e: &mut Emit, op: &Op) {
    let mut deep = op.clone();
    deep.cut_depth = op.start_depth + chamfer_depth(op);
    // Each closed edge the chosen way round: an outer edge as a profile outside it, a hole (inside
    // an odd number of the other edges) as one inside it.
    let lines: Vec<Vec<P>> = op
        .paths
        .iter()
        .enumerate()
        .filter(|(_, p)| p.pts.len() >= 2)
        .map(|(i, p)| {
            if !(op.chamfer_direction && p.closed) {
                return p.pts.clone();
            }
            let around = op
                .paths
                .iter()
                .enumerate()
                .filter(|(j, q)| *j != i && q.closed && inside_even_odd(std::slice::from_ref(*q), p.pts[0]))
                .count();
            let hole = around % 2 == 1;
            oriented(p.pts.clone(), if hole { op.climb } else { !op.climb })
        })
        .collect();
    for z in depths(&deep) {
        for (p, pts) in op.paths.iter().filter(|p| p.pts.len() >= 2).zip(&lines) {
            e.go_to(pts[0][0], pts[0][1], z);
            walk(e, pts, p.closed, z, op, None, None);
            e.retract();
        }
    }
}

/// The thread's depth across: as given, or the usual 60 degree thread's for its pitch.
pub fn thread_depth(op: &Op) -> f64 {
    if op.thread_depth > 0.0 {
        op.thread_depth
    } else {
        0.6134 * op.thread_pitch
    }
}

/// Thread milling, round each closed shape taken as the thread's outside diameter: in a hole, the
/// tool goes down the middle, out to the thread, and climbs a helix a pitch a turn to the top; round
/// a post, it comes in from outside the same way. Passes share the thread's depth, the last one
/// at the full depth: out to the outside diameter in a hole, in to the root round a post.
/// Right-hand threads turn counterclockwise going up; left-hand ones the other way.
pub(super) fn thread(e: &mut Emit, op: &Op) -> Result<(), String> {
    if op.thread_pitch <= 0.0 {
        return Err(crate::base::i18n::tr("The thread needs a pitch above zero.").into());
    }
    let r_tool = op.tool.dia / 2.0;
    let depth = thread_depth(op);
    let passes = op.thread_passes.max(1);
    let (top, bottom) = (-op.start_depth, -op.cut_depth);
    if bottom >= top {
        return Err(crate::base::i18n::tr("Cut depth must be deeper than start depth.").into());
    }
    let turn = if op.thread_left { -1.0 } else { 1.0 };
    for p in op.paths.iter().filter(|p| p.closed && p.pts.len() >= 3) {
        let Some((c, r)) = round_of(p) else { continue };
        if op.thread_inside && r - depth - r_tool <= 0.0 {
            return Err(tf!("The tool is too wide for this hole: its thread needs a tool under {} across.", trim(2.0 * (r - depth))));
        }
        for k in 1..=passes {
            let share = k as f64 / passes as f64;
            // The way round the tool's middle takes at this pass.
            let ring = if op.thread_inside { r - depth + depth * share - r_tool } else { r - depth * share + r_tool };
            let turns = ((top - bottom) / op.thread_pitch).ceil().max(1.0);
            let steps = (turns * 72.0) as usize;
            let a0 = 0.0f64;
            let at = |a: f64, rad: f64| [c[0] + rad * a.cos(), c[1] + rad * a.sin()];
            // In: down the middle of a hole, or beside a post; then across to the ring at the bottom.
            let start = at(a0, ring);
            let (enter_x, enter_y) = if op.thread_inside {
                (c[0], c[1])
            } else {
                let q = at(a0, ring + r_tool + op.tool.dia);
                (q[0], q[1])
            };
            e.go_to(enter_x, enter_y, bottom);
            e.feed(start[0], start[1], bottom);
            for s in 1..=steps {
                let t = s as f64 / steps as f64;
                let a = a0 + turn * std::f64::consts::TAU * turns * t;
                let q = at(a, ring);
                e.feed(q[0], q[1], (bottom + (top - bottom) * t).min(top));
            }
            // Out the same way: to the middle, or away from the post.
            let end = e.last();
            if op.thread_inside {
                e.feed(c[0], c[1], end[2]);
            } else {
                let a = (end[1] - c[1]).atan2(end[0] - c[0]);
                let q = at(a, ring + r_tool + op.tool.dia);
                e.feed(q[0], q[1], end[2]);
            }
            e.retract();
        }
    }
    Ok(())
}

/// A shape's middle and its radius: a circle's own, or the mean of its box's half sides.
fn round_of(p: &Path) -> Option<(P, f64)> {
    let (lo, hi) = bbox(std::slice::from_ref(p))?;
    Some(([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0], ((hi[0] - lo[0]) + (hi[1] - lo[1])) / 4.0))
}

/// Photo V-carve: the picture as parallel grooves, deeper and wider where it is darker
/// (crate::cam::photo). Chosen shapes, when there are any, keep the carving inside them.
pub(super) fn photo(e: &mut Emit, op: &Op, model: Option<&Grid>) -> Result<(), String> {
    let Some(src) = &op.photo else {
        return Err(crate::base::i18n::tr("Choose a picture placed on the job to carve.").into());
    };
    if op.tool.kind != ToolKind::VBit || op.tool.angle < FLAT_TOOL_ANGLE {
        return Err(crate::base::i18n::tr("A photo V-carve needs a V-bit: its grooves get wider as they go deeper.").into());
    }
    let depth = op.cut_depth - op.start_depth;
    if depth <= 0.0 {
        return Err(crate::base::i18n::tr("Cut depth must be deeper than start depth.").into());
    }
    let auto = if src.sketch { crate::cam::sketch::spacing_for } else { crate::cam::photo::spacing_for };
    let spacing = if op.stepover > 0.0 { op.stepover } else { auto(depth, op.tool.angle) };
    let mut src = src.clone();
    let shades = if src.from_model {
        let Some(grid) = model else {
            return Err(crate::base::i18n::tr("Create a 3D shape on the Modeling tab first.").into());
        };
        (src.at, src.size) = crate::cam::sketch::model_source(grid);
        std::sync::Arc::new(crate::cam::sketch::shades_of_model(grid))
    } else {
        crate::cam::photo::shades(&src.file)?
    };
    let shapes: Vec<&Path> = op.paths.iter().filter(|p| p.closed).collect();
    // Worked out with the picture upright, then turned as it is on the job.
    let middle = [src.at[0] + src.size[0] / 2.0, src.at[1] + src.size[1] / 2.0];
    let turn = if src.from_model { 0.0 } else { src.angle };
    let place = |p: P| if turn == 0.0 { p } else { crate::cam::photo::turned(p, middle, turn) };
    let inside = |p: P| shapes.is_empty() || inside_even_odd(shapes.iter().copied(), place(p));
    let top = -op.start_depth;
    let along = op.raster_angle - turn;
    let runs = if src.sketch {
        crate::cam::sketch::strokes(&src, &shades, depth, spacing, along, &inside)
    } else {
        crate::cam::photo::grooves(&src, &shades, depth, spacing, along, &inside).concat()
    };
    let runs = runs.into_iter().map(|run| run.into_iter().map(|(p, d)| (place(p), d)).collect::<Vec<_>>());
    for run in runs {
        let (first, d) = run[0];
        e.go_to(first[0], first[1], top - d);
        for &(p, d) in &run[1..] {
            e.feed(p[0], p[1], top - d);
        }
        e.retract();
    }
    Ok(())
}

/// The widest distance from the edge of a shape to its middle.
pub fn widest_inside(paths: &[Path]) -> f64 {
    Field::build(paths, 0.0, 500).map_or(0.0, |f| f.d.iter().copied().fold(0.0f32, f32::max) as f64)
}

/// Short tool marks in rows, of varying depth and length, for a hand-carved surface.
pub(super) fn texture(e: &mut Emit, op: &Op, job: &JobSize) {
    let field = Field::build(&op.paths, op.tool.dia, 700);
    let (lo, hi) = bbox(&op.paths).unwrap_or(([0.0, 0.0], [job.width(), job.height()]));
    let inset = op.boundary_offset;
    let inside = |x: f64, y: f64| match &field {
        Some(f) => f.sample(x, y) >= inset,
        None => x >= inset && y >= inset && x <= job.width() - inset && y <= job.height() - inset,
    };
    let mut seed = 0x2545_F491u64;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % 10_000) as f64 / 10_000.0
    };
    let step = step_of(op).max(1e-3);
    let (cut_lo, cut_hi) = (op.tex_cut[0].min(op.tex_cut[1]), op.tex_cut[0].max(op.tex_cut[1]));
    let (len_lo, len_hi) = (op.tex_length[0].min(op.tex_length[1]).max(step), op.tex_length[0].max(op.tex_length[1]).max(step));
    let sample = (len_lo / 8.0).max(1e-3);
    for (start, dir, len) in scan_rows(lo, hi, op.raster_angle, step) {
        let mut u = random() * len_lo;
        while u < len {
            let stroke = len_lo + (len_hi - len_lo) * random();
            let deep = cut_lo + (cut_hi - cut_lo) * random();
            let n = (stroke / sample).ceil().max(2.0) as usize;
            let point = |t: f64| {
                let v = u + stroke * t;
                [start[0] + dir[0] * v, start[1] + dir[1] * v]
            };
            if (0..=n).all(|i| {
                let p = point(i as f64 / n as f64);
                inside(p[0], p[1])
            }) {
                let first = point(0.0);
                e.go_to(first[0], first[1], -op.start_depth);
                for i in 1..=n {
                    let t = i as f64 / n as f64;
                    let p = point(t);
                    e.feed(p[0], p[1], -op.start_depth - deep * (std::f64::consts::PI * t).sin());
                }
                e.retract();
            }
            u += stroke * (1.0 - op.tex_variation.clamp(0.0, 0.9) * random());
        }
    }
}

/// Sweeps the last selected shape, as a cross-section, along the others.
/// A moulding's profile and its rails. The profile is the last shape picked, or with
/// `moulding_auto` the one most like a cross-section: an open line before a closed one, and of
/// those the smallest across.
pub fn moulding_parts(op: &Op) -> Option<(&Path, Vec<&Path>)> {
    if op.paths.len() < 2 {
        return None;
    }
    let at = if op.moulding_auto {
        let size = |p: &Path| bbox([p]).map_or(f64::MAX, |(lo, hi)| (hi[0] - lo[0]).hypot(hi[1] - lo[1]));
        (0..op.paths.len()).min_by(|a, b| {
            let (pa, pb) = (&op.paths[*a], &op.paths[*b]);
            pa.closed.cmp(&pb.closed).then(size(pa).total_cmp(&size(pb)))
        })?
    } else {
        op.paths.len() - 1
    };
    let rails = op.paths.iter().enumerate().filter(|(i, _)| *i != at).map(|(_, p)| p).collect();
    Some((&op.paths[at], rails))
}

/// The strip each rail of a moulding covers: its two edges, half the profile's width either side.
pub fn moulding_band(op: &Op) -> Vec<[Vec<P>; 2]> {
    let Some((profile, rails)) = moulding_parts(op) else { return Vec::new() };
    let Some((lo, hi)) = bbox([profile]) else { return Vec::new() };
    let half = (hi[0] - lo[0]) / 2.0;
    rails
        .into_iter()
        .filter(|r| r.pts.len() >= 2)
        .map(|rail| {
            let mut route = rail.pts.clone();
            if rail.closed {
                route.push(route[0]);
            }
            [beside_route(&route, rail.closed, half), beside_route(&route, rail.closed, -half)]
        })
        .collect()
}

pub(super) fn moulding(e: &mut Emit, op: &Op) {
    let Some((profile, rails)) = moulding_parts(op) else { return };
    let Some((lo, hi)) = bbox([profile]) else { return };
    let width = (hi[0] - lo[0]).max(crate::geometry::geom::NEAR);
    let step = step_of(op);
    let across = (width / step).ceil().max(1.0) as usize;
    let height_at = |u: f64| -> f64 {
        // The top of the cross-section at this position across it.
        let x = lo[0] + u;
        let mut top: Option<f64> = None;
        for (a, b) in profile.segments() {
            if (a[0] <= x) != (b[0] <= x) {
                let y = a[1] + (x - a[0]) / (b[0] - a[0]) * (b[1] - a[1]);
                top = Some(top.map_or(y, |t: f64| t.max(y)));
            }
        }
        top.unwrap_or(hi[1])
    };
    let surface = |u: f64| -(op.gap + hi[1] - height_at(u.clamp(1e-6, width - crate::geometry::geom::NEAR)));
    for rail in rails.iter().filter(|r| r.pts.len() >= 2) {
        let mut route = rail.pts.clone();
        if rail.closed {
            route.push(route[0]);
        }
        for row in 0..=across {
            let u = width * row as f64 / across as f64;
            let shift = u - width / 2.0;
            let z = surface(u);
            let forward = row % 2 == 0;
            // Each row the rail moved across, its corners mitred.
            let beside = beside_route(&route, rail.closed, shift);
            let order: Vec<usize> = if forward { (0..route.len()).collect() } else { (0..route.len()).rev().collect() };
            for (k, i) in order.into_iter().enumerate() {
                let [x, y] = beside[i];
                if k == 0 {
                    e.go_to(x, y, z);
                } else {
                    e.feed(x, y, z);
                }
            }
            e.retract();
        }
    }
}

/// A route moved `shift` to its left, each corner mitred so both sides keep their distance (a
/// very sharp corner is held to four times the distance). `closed`: the route's last point is its
/// first again, and that corner is mitred too.
fn beside_route(route: &[P], closed: bool, shift: f64) -> Vec<P> {
    let normal = |a: P, b: P| {
        let len = (b[0] - a[0]).hypot(b[1] - a[1]).max(crate::geometry::geom::NIL);
        [-(b[1] - a[1]) / len, (b[0] - a[0]) / len]
    };
    let n = route.len();
    (0..n)
        .map(|i| {
            let before = if i > 0 {
                Some(normal(route[i - 1], route[i]))
            } else if closed && n > 2 {
                Some(normal(route[n - 2], route[0]))
            } else {
                None
            };
            let after = if i + 1 < n {
                Some(normal(route[i], route[i + 1]))
            } else if closed && n > 2 {
                Some(normal(route[0], route[1]))
            } else {
                None
            };
            let m = match (before, after) {
                (Some(a), Some(b)) => {
                    let k = 1.0 / (1.0 + a[0] * b[0] + a[1] * b[1]).max(0.125);
                    [(a[0] + b[0]) * k, (a[1] + b[1]) * k]
                }
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => [0.0, 0.0],
            };
            [route[i][0] + m[0] * shift, route[i][1] + m[1] * shift]
        })
        .collect()
}
