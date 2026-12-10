//! One move of the machine, and what is read from a list of them.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Move {
    pub p: [f64; 3],
    pub rapid: bool,
    /// A join: cutting speed from one cut to the next without lifting, marked
    /// as such (every one in the saved jobs goes across at
    /// one depth between two cuts).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub join: bool,
}

/// How far below the material's top these moves really go.
pub fn deepest_move(moves: &[Move]) -> f64 {
    moves.iter().filter(|m| !m.rapid).map(|m| -m.p[2]).fold(0.0, f64::max)
}

/// The moves that cut and travel, without the trip out from the home position and back to it.
pub fn working_moves(moves: &[Move]) -> &[Move] {
    let Some(home) = moves.first().filter(|m| m.rapid) else { return moves };
    let mut end = moves.len();
    if end > 1 && moves[end - 1].rapid && moves[end - 1].p == home.p {
        end -= 1;
    }
    &moves[1..end]
}

/// The same, for a path whose exact arcs are known.
pub(in crate::cam) fn working_steps(steps: &[Step]) -> &[Step] {
    let home = match steps.first() {
        Some(Step::Straight(m)) if m.rapid => m.p,
        _ => return steps,
    };
    let mut end = steps.len();
    if end > 1 && matches!(steps[end - 1], Step::Straight(m) if m.rapid && m.p == home) {
        end -= 1;
    }
    &steps[1..end]
}

/// A toolpath as a machine file runs it: from the home position only if it's the first in the file,
/// and back to it only if it's the last. Between them the tool goes straight on to the next cut.
pub fn route_in_file(moves: &[Move], steps: Option<&[Step]>, home: [f64; 3], first: bool, last: bool) -> (Vec<Move>, Option<Vec<Step>>) {
    let stop = Move { p: home, rapid: true, join: false };
    let mut route = Vec::with_capacity(moves.len() + 2);
    if first {
        route.push(stop);
    }
    route.extend_from_slice(working_moves(moves));
    if last {
        route.push(stop);
    }
    let exact = steps.map(|steps| {
        let mut exact = Vec::with_capacity(steps.len() + 2);
        if first {
            exact.push(Step::Straight(stop));
        }
        exact.extend_from_slice(working_steps(steps));
        if last {
            exact.push(Step::Straight(stop));
        }
        exact
    });
    (route, exact)
}
