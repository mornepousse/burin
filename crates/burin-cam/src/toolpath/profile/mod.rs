//! Profiles: cutting along, inside or outside shapes, with tabs, leads and passes.

use super::*;
use loops::*;
use passes::*;
use starts::*;
use trace::*;
use types::*;

mod descent;
mod loops;
mod passes;
mod starts;
mod trace;
mod types;

pub(super) fn profile_like(e: &mut Emit, op: &Op, side: Side, job: &JobSize) {
    let radius = op.tool.dia / 2.0 + op.allowance;
    let zs = depths(op);
    // No allowance, or just one pass, means no separate last pass at all.
    let separate_last = op.last_pass && op.last_allowance > 0.0 && side != Side::On && zs.len() >= 2;
    let extra = if separate_last { op.last_allowance } else { 0.0 };
    let margin = radius + extra + op.tool.dia;
    let loops = Loops::new(op, side, margin);
    let tab_top = -(op.cut_depth - op.tab_thickness);
    let held = ends_where_held(op, job.thickness()).then(|| Held::new(job));
    let mut passes = Passes { op, side, start: start_wanted(op), tab_top, radius, extra, held };
    if separate_last {
        passes.rough_then_finish(e, &loops, &zs);
    } else {
        passes.run(e, loops.at(radius + extra), &zs, Stage::Whole);
    }
}

/// Where each loop starts: as chosen, but for what a start in the middle of a span and leads change.
fn start_wanted(op: &Op) -> StartAt {
    let start = if op.start_at == StartAt::Keep && op.start_mid_span { StartAt::Optimize } else { op.start_at };
    // With leads, the start isn't moved to suit the tool: only a chosen point moves it.
    // Ramps don't stop it: there the starts are moved in a first run that only
    // counts the moves, on the loops themselves, and kept.
    if start == StartAt::Optimize && op.lead {
        StartAt::Keep
    } else {
        start
    }
}
