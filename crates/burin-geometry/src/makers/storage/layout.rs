//! Where things stand across a stretch of board: evenly spaced dividers, a tab's place along an edge.

/// The centres of the `dividers` boards, each `t` thick, standing evenly between the two walls of a tray
/// `length` long outside: the same distance between every two of them and the walls.
pub(super) fn dividers_at(length: f64, t: f64, dividers: usize) -> Vec<f64> {
    let room = (length - 2.0 * t - dividers as f64 * t) / (dividers + 1) as f64;
    (1..=dividers).map(|k| t + k as f64 * room + (k as f64 - 0.5) * t).collect()
}

/// How wide each of the `dividers + 1` compartments between walls and dividers is.
pub(super) fn compartment(length: f64, t: f64, dividers: usize) -> f64 {
    (length - 2.0 * t - dividers as f64 * t) / (dividers + 1) as f64
}
