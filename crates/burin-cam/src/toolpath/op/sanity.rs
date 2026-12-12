//! Whether a toolpath's settings are numbers something could be cut with.

use super::*;

/// little for rounding): a tool with less was not made here.
const SMALLEST_TOOL_STEPOVER: f64 = 0.005 - 1e-9;
/// A stepover, pass depth or pitch typed for one toolpath can be finer, but under this
/// share of the tool's diameter it is no step: counting by it would never end.
const SMALLEST_STEP_SHARE: f64 = 0.001;
/// More depth passes, or turns of a thread, than anything is cut in.
const MOST_PASSES: f64 = 10_000.0;

impl Op {
    /// Whether its sizes, depths and speeds are numbers something could be cut with. A damaged
    /// file can hold any.
    pub(in crate::toolpath) fn sane_settings(&self) -> bool {
        let settings = Op { paths: Vec::new(), ..self.clone() };
        let Ok(written) = serde_json::to_value(settings) else { return false };
        // A number that isn't one (a division by zero's result) is written as nothing, and nothing
        // can't be read back as a number.
        if !sane(&written) || serde_json::from_value::<Op>(written).is_err() {
            return false;
        }
        // A tool under a thousandth of a millimetre across, or a point wider than flat.
        let finest = if self.tool.metric { SAME_SPOT_MM } else { SAME_SPOT_MM / 25.4 };
        if (self.tool.dia > 0.0 && self.tool.dia < finest) || !(0.0..=180.0).contains(&self.tool.angle) {
            return false;
        }
        let smallest = self.tool.dia * SMALLEST_STEP_SHARE;
        // The distance from one row or ring to the next, where the toolpath counts by it: the
        // toolpath's own, or else the tool's share of its diameter.
        let own_step = self.stepover > 0.0;
        let steps_by_it = match self.kind {
            OpKind::Pocket | OpKind::Texture | OpKind::Moulding => true,
            OpKind::Engrave => self.fill,
            OpKind::Photo => own_step,
            _ => false,
        };
        let too_fine = if own_step { self.stepover < smallest } else { self.tool.stepover < SMALLEST_TOOL_STEPOVER };
        if steps_by_it && too_fine {
            return false;
        }
        // The depth of a pass: none (zero or less) is one pass to the full depth.
        let pass = self.tool.pass_depth;
        let depth = (self.cut_depth - self.start_depth).max(self.flat_depth);
        if pass > 0.0 && (pass < smallest || depth / pass > MOST_PASSES) {
            return false;
        }
        // A thread's turns, a pitch each: none is refused where the thread is made.
        let pitch = self.thread_pitch;
        if self.kind == OpKind::Thread && pitch > 0.0 && (pitch < smallest || depth / pitch > MOST_PASSES) {
            return false;
        }
        true
    }
}

fn sane(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Number(n) => !n.is_f64() || n.as_f64().is_some_and(|x| x.abs() <= 1e9),
        serde_json::Value::Array(list) => list.iter().all(sane),
        serde_json::Value::Object(fields) => fields.values().all(sane),
        _ => true,
    }
}
