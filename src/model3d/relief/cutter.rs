//! The shape a tool leaves in the carve simulation.

use super::{ToolKind, LEVEL, SHAPED, WALL};

/// The shape a tool leaves, worked out from where it really is rather than the nearest cell.
#[derive(Clone, Debug)]
pub struct Cutter {
    pub(super) cell: f32,
    /// Inside this radius the surface is the tool's own shape.
    inner: f32,
    /// Width of the slope that carries the wall between cells of the grid.
    band: f32,
    pub(super) radius: f32,
    /// How far the tool's surface is above its tip, every `lift_step` out from the centre.
    lifts: Vec<f32>,
    lift_step: f32,
    /// What it was made from, to tell one tool from another.
    pub(super) made_from: (ToolKind, f32, f32),
    /// A flat bottom, so everything it cuts is level.
    pub(super) flat: bool,
}

impl Cutter {
    pub fn new(kind: ToolKind, dia: f64, angle: f64, cell: f64) -> Cutter {
        let band = cell * 2.0;
        // A very thin tool still reaches its depth at the nearest cell.
        let inner = (dia / 2.0 - band / 2.0).max(cell * 0.5);
        let radius = dia / 2.0;
        // Worked out once: this runs millions of times for one carve.
        let lift_step = (cell / 16.0).max(radius / 4096.0);
        let count = (radius / lift_step).ceil() as usize + 2;
        let lifts: Vec<f32> = (0..count).map(|i| tool_lift(kind, dia, angle, (i as f64 * lift_step).min(radius)) as f32).collect();
        let flat = lifts.iter().all(|l| l.abs() < 1e-7);
        Cutter {
            cell: cell as f32,
            inner: inner as f32,
            band: band as f32,
            radius: radius as f32,
            lifts,
            lift_step: lift_step as f32,
            made_from: (kind, dia as f32, angle as f32),
            flat,
        }
    }

    /// How far from its centre this tool cuts anything, with its tip at `z`: a pointed tool only
    /// reaches as far as it is deep.
    pub(super) fn reach_at(&self, z: f32) -> f32 {
        if self.flat {
            return self.radius;
        }
        let i = self.lifts.partition_point(|l| z + *l < 0.0);
        (i as f32 * self.lift_step).min(self.radius)
    }

    pub(super) fn lift(&self, r: f32) -> f32 {
        let at = r.min(self.radius) / self.lift_step;
        let i = (at as usize).min(self.lifts.len() - 2);
        let t = at - i as f32;
        self.lifts[i] * (1.0 - t) + self.lifts[i + 1] * t
    }

    /// The height the tool leaves `r` from its centre, with its tip at `z`, and what kind of place
    /// that makes it for the picture.
    pub(super) fn height(&self, r: f32, z: f32) -> (f32, u8) {
        let shaped = if self.flat { LEVEL } else { SHAPED };
        if r <= self.inner {
            return (z + self.lift(r), shaped);
        }
        let rim = z + self.lift(self.inner);
        if rim >= 0.0 {
            // The sloped side of the tool already comes out of the material.
            return (z + self.lift(r), shaped);
        }
        (rim + (-rim) * ((r - self.inner) / self.band).min(1.0), WALL)
    }

    pub(super) fn outer(&self) -> f32 {
        self.inner + self.band
    }
}

/// How far above the tool's tip its cutting surface is, `r` from its centre.
pub(super) fn tool_lift(kind: ToolKind, dia: f64, angle: f64, r: f64) -> f64 {
    let radius = dia / 2.0;
    match kind {
        ToolKind::EndMill | ToolKind::Drill => 0.0,
        ToolKind::BallNose => radius - (radius * radius - r * r).max(0.0).sqrt(),
        ToolKind::VBit | ToolKind::Engraving => r / (angle.to_radians() / 2.0).tan().max(1e-3),
    }
}
