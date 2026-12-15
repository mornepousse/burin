//! How a metafile's numbers become the job's: the drawing's own transform, then its window and
//! viewport (the units it draws in, on the device it was made for), then the device's size. The
//! device counts down, the job up: the drawing is turned the right way up at the end.

use crate::import::affine::{then, Affine, SAME_PLACE};
use burin_geometry::geom::P;

/// The mapping modes: device units as they are, the fixed units of five, and two of the file's
/// own choosing (the same size both ways, or any).
const PLAIN: u32 = 1;
const ISOTROPIC: u32 = 7;
const ANISOTROPIC: u32 = 8;

/// The units of the fixed modes 2 to 6, in millimetres: a tenth and a hundredth of a millimetre,
/// a hundredth and a thousandth of an inch, a twentieth of a typographic point.
const FIXED_UNITS_MM: [f64; 5] = [0.1, 0.01, 0.254, 0.0254, 25.4 / 1440.0];

/// The transforms in force, saved and brought back as a whole.
#[derive(Clone, Debug)]
pub(super) struct Mapping {
    mode: u32,
    window_org: P,
    window_ext: Option<P>,
    viewport_org: P,
    viewport_ext: Option<P>,
    /// The drawing's own transform, before the window.
    world: Affine,
    /// A device unit, in millimetres.
    device_mm: f64,
    /// The job's units in a millimetre.
    per_mm: f64,
}

impl Mapping {
    /// Device units as they are, each `device_mm` millimetres.
    pub(super) fn new(device_mm: f64, per_mm: f64) -> Self {
        Mapping {
            mode: PLAIN,
            window_org: [0.0, 0.0],
            window_ext: None,
            viewport_org: [0.0, 0.0],
            viewport_ext: None,
            world: SAME_PLACE,
            device_mm,
            per_mm,
        }
    }

    /// The units of a drawing spread over a frame, from one corner to the other, until it says
    /// otherwise.
    pub(super) fn framed(frame: [P; 2], device_mm: f64, per_mm: f64) -> Self {
        let size = [frame[1][0] - frame[0][0], frame[1][1] - frame[0][1]];
        let ext = Some(size).filter(|s| s[0] != 0.0 && s[1] != 0.0);
        Mapping {
            mode: ANISOTROPIC,
            window_org: frame[0],
            window_ext: ext,
            viewport_org: frame[0],
            viewport_ext: ext,
            ..Mapping::new(device_mm, per_mm)
        }
    }

    pub(super) fn set_mode(&mut self, mode: u32) {
        self.mode = mode;
    }

    /// Whether the mode in force gives the drawing a size of its own.
    pub(super) fn fixed_size(&self) -> bool {
        self.fixed_unit().is_some()
    }

    pub(super) fn set_window_org(&mut self, p: P) {
        self.window_org = p;
    }

    pub(super) fn set_window_ext(&mut self, p: P) {
        self.window_ext = Some(p);
    }

    pub(super) fn set_viewport_org(&mut self, p: P) {
        self.viewport_org = p;
    }

    pub(super) fn set_viewport_ext(&mut self, p: P) {
        self.viewport_ext = Some(p);
    }

    pub(super) fn set_world(&mut self, m: Affine) {
        self.world = m;
    }

    /// Changes the drawing's own transform: back to none (1), `m` before it (2) or after it (3),
    /// or `m` instead (4).
    pub(super) fn modify_world(&mut self, m: Affine, how: u32) {
        self.world = match how {
            1 => SAME_PLACE,
            2 => then(&m, &self.world),
            3 => then(&self.world, &m),
            4 => m,
            _ => self.world,
        };
    }

    /// From the drawing's numbers to the job's.
    pub(super) fn affine(&self) -> Affine {
        let k = self.device_mm * self.per_mm;
        let to_job = [k, 0.0, 0.0, -k, 0.0, 0.0];
        then(&then(&self.world, &self.page_to_device()), &to_job)
    }

    fn fixed_unit(&self) -> Option<f64> {
        let k = usize::try_from(self.mode).ok()?.checked_sub(2)?;
        FIXED_UNITS_MM.get(k).copied()
    }

    /// From the window to the device: the window's origin goes to the viewport's.
    fn page_to_device(&self) -> Affine {
        let [sx, sy] = match self.fixed_unit() {
            // Fixed units count up, the device down.
            Some(unit) => [unit / self.device_mm, -unit / self.device_mm],
            None if self.mode == ISOTROPIC || self.mode == ANISOTROPIC => self.stretch(),
            None => [1.0, 1.0],
        };
        let [w, v] = [self.window_org, self.viewport_org];
        [sx, 0.0, 0.0, sy, v[0] - sx * w[0], v[1] - sy * w[1]]
    }

    /// The viewport's size over the window's, the same both ways in the isotropic mode.
    fn stretch(&self) -> P {
        let (Some(w), Some(v)) = (self.window_ext, self.viewport_ext) else { return [1.0, 1.0] };
        let s = [v[0] / w[0], v[1] / w[1]];
        if !s.iter().all(|s| s.is_finite() && *s != 0.0) {
            return [1.0, 1.0];
        }
        if self.mode == ISOTROPIC {
            let least = s[0].abs().min(s[1].abs());
            return [least.copysign(s[0]), least.copysign(s[1])];
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::affine::apply;

    #[test]
    fn a_window_spread_over_a_frame_is_scaled_and_turned_up() {
        let mut m = Mapping::framed([[0.0, 0.0], [1000.0, 500.0]], 0.1, 1.0);
        assert_eq!(apply(&m.affine(), [1000.0, 500.0]), [100.0, -50.0]);
        m.set_window_org([0.0, 0.0]);
        m.set_window_ext([100.0, 50.0]);
        assert_eq!(apply(&m.affine(), [100.0, 50.0]), [100.0, -50.0]);
    }

    #[test]
    fn fixed_units_count_up() {
        let mut m = Mapping::new(0.5, 1.0);
        m.set_mode(2);
        assert!(m.fixed_size());
        let p = apply(&m.affine(), [100.0, 30.0]);
        assert!((p[0] - 10.0).abs() < 1e-9 && (p[1] - 3.0).abs() < 1e-9, "{p:?}");
    }
}
