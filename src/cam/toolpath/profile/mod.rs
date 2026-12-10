//! Profiles: cutting along, inside or outside shapes, with tabs, leads and passes.

use super::*;
use passes::*;
use starts::*;
use trace::*;
use types::*;

mod descent;
mod passes;
mod starts;
mod trace;
mod types;

pub(super) fn profile_like(e: &mut Emit, op: &Op, side: Side) {
    let radius = op.tool.dia / 2.0 + op.allowance;
    let zs = depths(op);
    // No allowance, or just one pass, means no separate last pass at all.
    let separate_last = op.last_pass && op.last_allowance > 0.0 && side != Side::On && zs.len() >= 2;
    let extra = if separate_last { op.last_allowance } else { 0.0 };
    let margin = radius + extra + op.tool.dia;
    // Each set of shapes on its own grid; a set inside another shape counts its inside the other way round.
    let fields: Vec<(Field, bool, Vec<Vec<P>>)> = if side == Side::On {
        Vec::new()
    } else {
        regions(&op.paths, 2.0 * margin, false)
            .into_iter()
            .filter_map(|set| {
                let shapes: Vec<Path> = set.iter().map(|i| op.paths[*i].clone()).collect();
                let others = op.paths.iter().enumerate().filter(|(i, p)| p.closed && !set.contains(i)).map(|(_, p)| p);
                let flipped = inside_even_odd(others, shapes[0].pts[0]);
                let loops: Vec<Vec<P>> = shapes.iter().map(|p| p.pts.clone()).collect();
                Some((Field::build_to(&shapes, margin, 900, op.tool.dia / 64.0)?, flipped, loops))
            })
            .collect()
    };
    // The offsets worked out exactly: straight
    // stretches stay single lines, so a loop's start falls on the end of one, as a loop
    // starts on a span's start. Grown or shrunk by `inset` (positive inward).
    let exact_offset = |loops: &[Vec<P>], inset: f64| -> Vec<Vec<P>> {
        let engine = toolpath_tolerance(op) * OFFSET_TOLERANCE_SHARE;
        crate::model3d::solid::shrunk(loops, inset, (8.0 * engine / inset.abs().max(1e-3)).sqrt().clamp(0.02, 0.5))
    };
    // Square corners are worked out shape by shape, which only suits shapes not inside each other.
    let closed: Vec<&Path> = op.paths.iter().filter(|p| p.closed).collect();
    let separate = closed
        .iter()
        .enumerate()
        .all(|(i, p)| closed.iter().enumerate().all(|(j, q)| i == j || !inside_even_odd(std::slice::from_ref(*q), p.pts[0])));
    let sharp = op.sharp_corners && side == Side::Outside && separate;
    let keep_click_order = op.order == Order::AsDrawn || op.order_choices.is_some_and(|c| c.selection);
    let source = |l: &[P]| {
        (0..op.paths.len())
            .min_by(|a, b| distance_to_path(l[0], &op.paths[*a]).total_cmp(&distance_to_path(l[0], &op.paths[*b])))
            .unwrap_or(0)
    };
    let loops_at = |off: f64| -> Vec<(Vec<P>, bool)> {
        let mut out = Vec::new();
        // A square corner in a notch narrower than the tool, or by a close neighbour, would cut into the part.
        let square: Option<Vec<Vec<P>>> = sharp
            .then(|| closed.iter().map(|p| sharp_offset(p, off)).collect::<Vec<_>>())
            .filter(|loops| loops.iter().all(|l| stays_clear(l, &op.paths, off)));
        match side {
            Side::Outside if square.is_some() => {
                out.extend(square.unwrap_or_default().into_iter().map(|l| (oriented(l, !op.climb), true)));
            }
            Side::Outside => {
                for (_, flipped, loops) in &fields {
                    let level = if *flipped { off } else { -off };
                    let found = exact_offset(loops, level);
                    out.extend(found.into_iter().map(|l| (oriented(l, !op.climb), true)));
                }
            }
            Side::Inside => {
                for (_, flipped, loops) in &fields {
                    let level = if *flipped { -off } else { off };
                    let found = exact_offset(loops, level);
                    out.extend(found.into_iter().map(|l| (oriented(l, op.climb), true)));
                }
            }
            _ => {}
        }
        // Worked-out outlines come back in no special order, so put them in the order of their shapes.
        if keep_click_order {
            out.sort_by_key(|item: &(Vec<P>, bool)| source(&item.0));
        }
        // Open lines can only be followed.
        for p in &op.paths {
            if !p.closed {
                out.push((p.pts.clone(), false));
            } else if side == Side::On {
                // Around a closed shape, on its line turns the same way as outside it.
                out.push((oriented(p.pts.clone(), !op.climb), true));
            }
        }
        out
    };
    let tab_top = -(op.cut_depth - op.tab_thickness);
    let start = if op.start_at == StartAt::Keep && op.start_mid_span { StartAt::Optimize } else { op.start_at };
    // With leads, the start isn't moved to suit the tool: only a chosen point moves it.
    // Ramps don't stop it: there the starts are moved in a first run that only
    // counts the moves, on the loops themselves, and kept.
    let start = if start == StartAt::Optimize && op.lead { StartAt::Keep } else { start };
    let passes = Passes { op, side, start, tab_top, radius, extra };
    if separate_last {
        // Shape by shape: rough loops down to the depth before the last, then the finish at the last.
        let rough = passes.settle(loops_at(radius + extra), e.last());
        let mut last = loops_at(radius);
        if op.last_reverse {
            for (pts, _) in &mut last {
                pts.reverse();
            }
        }
        // A ramp the whole way round only cuts flat at the last depth, so the rough loop goes there too.
        let spiral = op.ramp && op.ramp_kind == RampKind::Spiral;
        let upper = if spiral { &zs[..] } else { &zs[..zs.len() - 1] };
        let bottom = &zs[zs.len() - 1..];
        let mut shapes: Vec<usize> = Vec::new();
        for item in &rough {
            let shape = source(&item.0);
            if !shapes.contains(&shape) {
                shapes.push(shape);
            }
        }
        for shape in shapes {
            let own: Vec<_> = rough.iter().filter(|item| source(&item.0) == shape).cloned().collect();
            let (finish, others): (Vec<_>, Vec<_>) = last.into_iter().partition(|item: &(Vec<P>, bool)| source(&item.0) == shape);
            last = others;
            let linked = !upper.is_empty() && !op.ramp && !op.lead && own.len() == 1 && finish.len() == 1 && own[0].1 && finish[0].1;
            if !upper.is_empty() {
                passes.run(e, own, upper, Stage::Rough { stay_down: linked });
            }
            passes.run(e, finish, bottom, Stage::Finish { linked });
        }
        // A finish with no rough loop of its own: the offset can close up before reaching the shape.
        passes.run(e, last, bottom, Stage::Finish { linked: false });
    } else {
        passes.run(e, loops_at(radius + extra), &zs, Stage::Whole);
    }
}
