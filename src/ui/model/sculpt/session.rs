//! The sculpting in progress: the heights being changed, the brush, and what each dab does.

use super::brush_preset::{BrushPreset, BRUSHES_FILE};
use super::sculpt_tool::{SculptMode, SculptTool};
use super::shaped_brush::ShapedBrush;
use crate::geom::P;
use crate::model3d::relief::Grid;

/// How wide the brush starts: a tenth of the job's smaller side (a share, no unit). Burin's own
/// starting number, as the three after it.
const SCULPT_DIAMETER_SHARE: f64 = 0.1;
/// The strength the brush starts at, from 0 to 1.
const SCULPT_STRENGTH: f64 = 0.5;
/// The smoothness the brush starts at, from 0 to 1.
const SCULPT_SMOOTHNESS: f64 = 0.5;
/// How much each dab of Deposit or Remove adds at full strength: a fiftieth of the brush's width
/// (a share, no unit).
const SCULPT_DAB_SHARE: f64 = 0.02;

/// What one dab of the brush works with, the same for every cell under it.
struct Dab {
    /// The weighted average height under the brush, for smoothing.
    average: f64,
    /// How much Deposit and Remove add or take where the brush is at its fullest.
    amount: f64,
    /// How far the brush has moved since the stroke's last dab, for smudging.
    shift: Option<[f64; 2]>,
    /// Shift with the Undo Brush.
    erase: bool,
    /// The heights as they were before this dab.
    before: Grid,
}

#[derive(Clone, Debug)]
pub(crate) struct Sculpt {
    /// The component being sculpted.
    pub comp: usize,
    pub tool: SculptTool,
    pub diameter: f64,
    pub strength: f64,
    pub smoothness: f64,
    pub preserve: bool,
    pub(super) mode: SculptMode,
    /// The heights now, over the whole job.
    pub grid: Grid,
    /// As they were when sculpting began: for the Undo Brush and the component's own edge.
    pub original: Grid,
    /// As they were at the last Keep: what Discard goes back to.
    pub kept: Grid,
    /// Where the last dab of this stroke was, for smudging.
    pub last: Option<P>,
    /// The brush in the shape of a component; none, it's round.
    pub(super) stamp: Option<ShapedBrush>,
    /// How strongly the pictures show over the model, from 0 to 1.
    pub overlay: f32,
    pub(super) presets: Vec<BrushPreset>,
    /// The name being given to a new preset.
    pub(super) naming: String,
}

impl Sculpt {
    pub(super) fn new(comp: usize, grid: Grid, job_side: f64) -> Sculpt {
        Sculpt {
            comp,
            tool: SculptTool::Smooth,
            diameter: job_side * SCULPT_DIAMETER_SHARE,
            strength: SCULPT_STRENGTH,
            smoothness: SCULPT_SMOOTHNESS,
            preserve: true,
            mode: SculptMode::Normal,
            original: grid.clone(),
            kept: grid.clone(),
            grid,
            last: None,
            stamp: None,
            overlay: 0.0,
            presets: crate::ui::settings::read_json(BRUSHES_FILE).unwrap_or_default(),
            naming: String::new(),
        }
    }

    /// Takes a preset's settings, on a job whose smaller side is `side`.
    pub(super) fn take(&mut self, b: &BrushPreset, side: f64) {
        (self.tool, self.strength, self.smoothness, self.mode) = (b.tool, b.strength, b.smoothness, b.mode);
        self.diameter = b.size * side;
    }

    /// The settings now, as a preset.
    pub(super) fn preset(&self, name: &str, side: f64) -> BrushPreset {
        BrushPreset {
            name: name.into(),
            tool: self.tool,
            size: self.diameter / side.max(crate::geom::SAME),
            strength: self.strength,
            smoothness: self.smoothness,
            mode: self.mode,
        }
    }

    /// One dab of the brush at `p`; `erase` is Shift with the Undo Brush. True if anything changed.
    pub(super) fn dab(&mut self, p: P, erase: bool) -> bool {
        let (nx, cell) = (self.grid.nx, self.grid.cell);
        let r = (self.diameter / 2.0).max(cell);
        // A stamp is put down whole, once at each place.
        let printing = self.stamp.is_some() && matches!(self.tool, SculptTool::Deposit | SculptTool::Remove);
        if printing && self.last.is_some_and(|q| (p[0] - q[0]).hypot(p[1] - q[1]) < self.diameter) {
            return false;
        }
        let Some((x0, x1, y0, y1)) = self.cells_under(p, r) else { return false };
        let dab = Dab {
            average: self.average_under((x0, x1, y0, y1), p, r),
            amount: match self.stamp.as_ref().filter(|_| printing) {
                Some(s) => s.height * (self.diameter / s.side) * self.strength,
                None => self.diameter * SCULPT_DAB_SHARE * self.strength,
            },
            shift: self.last.map(|q| [p[0] - q[0], p[1] - q[1]]),
            erase,
            before: self.grid.clone(),
        };
        let mut changed = false;
        for iy in y0..=y1 {
            for ix in x0..=x1 {
                let w = self.weight_at(p, r, ix, iy);
                if w <= 0.0 {
                    continue;
                }
                let k = iy * nx + ix;
                if self.preserve && self.original.data[k] == 0.0 && !(self.tool == SculptTool::Undo && erase) {
                    continue;
                }
                let h = dab.before.data[k] as f64;
                let new = self.height_after(&dab, ix, iy, w);
                if (new - h).abs() > crate::geom::SAME {
                    self.grid.data[k] = new as f32;
                    changed = true;
                }
            }
        }
        self.last = Some(p);
        changed
    }

    /// The cells a brush of radius `r` at `p` reaches: the first and last across, then down. None
    /// when it is off the grid.
    fn cells_under(&self, p: P, r: f64) -> Option<(usize, usize, usize, usize)> {
        let (nx, ny, cell) = (self.grid.nx, self.grid.ny, self.grid.cell);
        let (x0, x1) = (((p[0] - r) / cell).floor().max(0.0) as usize, (((p[0] + r) / cell).ceil() as usize).min(nx - 1));
        let (y0, y1) = (((p[1] - r) / cell).floor().max(0.0) as usize, (((p[1] + r) / cell).ceil() as usize).min(ny - 1));
        if x0 > x1 || y0 > y1 {
            return None;
        }
        Some((x0, x1, y0, y1))
    }

    /// How much of the brush, of radius `r` at `p`, reaches a cell: the stamp's share there, or the
    /// round brush easing off.
    fn weight_at(&self, p: P, r: f64, ix: usize, iy: usize) -> f64 {
        let cell = self.grid.cell;
        let (dx, dy) = (ix as f64 * cell - p[0], iy as f64 * cell - p[1]);
        match &self.stamp {
            Some(s) => s.share(dx, dy, 2.0 * r),
            None => falloff(dx.hypot(dy) / r, self.smoothness),
        }
    }

    /// The weighted average under the brush, for smoothing, over the cells of `area` (first and
    /// last across, then down).
    fn average_under(&self, area: (usize, usize, usize, usize), p: P, r: f64) -> f64 {
        let (x0, x1, y0, y1) = area;
        let nx = self.grid.nx;
        let (mut sum, mut total) = (0.0, 0.0);
        for iy in y0..=y1 {
            for ix in x0..=x1 {
                let w = self.weight_at(p, r, ix, iy);
                sum += self.grid.data[iy * nx + ix] as f64 * w;
                total += w;
            }
        }
        if total > 0.0 {
            sum / total
        } else {
            0.0
        }
    }

    /// The height a dab gives a cell the brush reaches with weight `w`.
    fn height_after(&self, dab: &Dab, ix: usize, iy: usize, w: f64) -> f64 {
        let (nx, cell) = (self.grid.nx, self.grid.cell);
        let k = iy * nx + ix;
        let h = dab.before.data[k] as f64;
        let mut new = match self.tool {
            SculptTool::Deposit => h + dab.amount * w,
            SculptTool::Remove => (h - dab.amount * w).max(0.0),
            SculptTool::Smooth => h + (dab.average - h) * self.strength * w,
            SculptTool::Smudge => match dab.shift {
                Some(d) => {
                    let from = dab.before.sample(ix as f64 * cell - d[0], iy as f64 * cell - d[1]) as f64;
                    h + (from - h) * self.strength * w
                }
                None => h,
            },
            SculptTool::Undo if dab.erase => {
                if w > 0.5 {
                    0.0
                } else {
                    h
                }
            }
            SculptTool::Undo => h + (self.original.data[k] as f64 - h) * self.strength * w,
            SculptTool::Twiddle => h,
        };
        if matches!(self.tool, SculptTool::Smooth | SculptTool::Smudge) {
            new = match self.mode {
                SculptMode::Normal => new,
                SculptMode::Raise => new.max(h),
                SculptMode::Lower => new.min(h),
            };
        }
        new
    }
}

/// How much of the brush's effect reaches `t` (0 in the middle, 1 at the edge): full inside, then
/// easing off over the outer part, which grows with the smoothness.
pub(super) fn falloff(t: f64, smoothness: f64) -> f64 {
    if t >= 1.0 {
        return 0.0;
    }
    let inner = (1.0 - smoothness).clamp(0.0, 1.0);
    if t <= inner {
        1.0
    } else {
        0.5 * (1.0 + (std::f64::consts::PI * (t - inner) / (1.0 - inner).max(crate::geom::SAME)).cos())
    }
}
