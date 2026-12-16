//! How near the walls a straight way across a pocket's floor may come, read from the pocket's distance field.

use super::*;

/// How much of the toolpath's tolerance a way to a spot the passes missed may come nearer a wall
/// than the tool's radius. Burin's choice: half, as for the cuts of an adaptive pocket.
const SPOT_WALL_SHARE: f64 = 0.5;

/// The pocket's distance field, how far from the walls the tool's middle stays, and how much nearer
/// a sample of the field may say it comes: a tenth of a cell, but never more than its share of the
/// toolpath's tolerance, since the cells grow with the tool.
pub(super) struct Clearance<'a> {
    field: &'a Field,
    centre_at: f64,
    slack: f64,
}

impl<'a> Clearance<'a> {
    pub(super) fn new(field: &'a Field, centre_at: f64, tolerance: f64) -> Self {
        Clearance { field, centre_at, slack: (field.cell * 0.1).min(tolerance * SPOT_WALL_SHARE) }
    }

    pub(super) fn field(&self) -> &'a Field {
        self.field
    }

    /// How far from the walls the tool's middle stays.
    pub(super) fn centre_at(&self) -> f64 {
        self.centre_at
    }

    /// Whether the straight way from `a` to `b` keeps the tool's middle `centre_at` from the walls,
    /// within the slack, checked at every cell along it.
    pub(super) fn keeps_clear(&self, a: P, b: P) -> bool {
        let field = self.field;
        let steps = (((b[0] - a[0]).hypot(b[1] - a[1]) / field.cell).ceil() as usize).max(1);
        (0..=steps).all(|k| {
            let t = k as f64 / steps as f64;
            field.sample(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t) >= self.centre_at - self.slack
        })
    }
}
