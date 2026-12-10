//! One cut of the 3D model: where the tool's tip can go, within which limits, level by level.

use super::*;

/// What machining the model takes, worked out once: the surface the tool's tip rides on, the
/// limits it stays within, the levels it goes down by and, after larger tools, what they left
/// at each level.
pub(super) struct ModelCut<'a> {
    op: &'a Op,
    job: &'a JobSize,
    tip: Grid,
    field: Field,
    top: f64,
    allow: f64,
    offset: f64,
    step: f64,
    along: f64,
    lo: P,
    hi: P,
    /// The height of each level; `None` for the model's own surface.
    pub(super) levels: Vec<Option<f64>>,
    /// Only what larger tools couldn't reach is cut.
    pub(super) rest: bool,
    rests: Vec<Option<Vec<bool>>>,
    angle: f64,
}

impl<'a> ModelCut<'a> {
    /// `None` when the limits hold nothing.
    pub(super) fn new(op: &'a Op, surface: &Grid, top: f64, job: &'a JobSize) -> Option<Self> {
        let tip = tool_surface(surface, op.tool.kind, op.tool.dia, op.tool.angle);
        let step = step_of(op).max(surface.cell);
        let allow = op.allowance;
        let along = surface.cell;
        let rect = [Path::closed(crate::geom::rect([job.width() / 2.0, job.height() / 2.0], job.width(), job.height(), 0.0))];
        let limits: &[Path] = if op.paths.is_empty() || op.boundary == Boundary::Material { &rect } else { &op.paths };
        let margin = op.boundary_offset.max(0.0) + op.tool.dia;
        let field = Field::build(limits, margin, 800)?;
        let offset = op.boundary_offset;
        // The field was built from these limits, so they have a box.
        let (lo, hi) = bbox(limits).unwrap();
        let lo = [lo[0] - offset, lo[1] - offset];
        let hi = [hi[0] + offset, hi[1] + offset];
        let mut levels: Vec<Option<f64>> = Vec::new();
        if op.kind == OpKind::Rough3D && op.z_level {
            let lowest = tip.data.iter().copied().fold(f32::MAX, f32::min) as f64 - top + allow;
            let n = pass_count(0.0, -lowest, op.tool.pass_depth);
            levels.extend((1..=n).map(|i| Some(lowest * i as f64 / n as f64)));
        } else {
            levels.push(None);
        }
        // After larger tools: only what they couldn't reach, at each level.
        let theirs =
            op.last_clearance().filter(|_| op.rest_only).map(|before| tool_surface(surface, before.kind, before.dia, before.angle));
        let rests: Vec<Option<Vec<bool>>> = levels
            .iter()
            .map(|level| {
                let floor = level.map_or(f32::MIN, |l| (l + top - allow) as f32);
                theirs.as_ref().map(|theirs| rest_cells(theirs, &tip, &op.tool, floor))
            })
            .collect();
        let angle = if op.raster_along_x { op.raster_angle } else { op.raster_angle + 90.0 };
        Some(Self { op, job, tip, field, top, allow, offset, step, along, lo, hi, levels, rest: theirs.is_some(), rests, angle })
    }

    /// How high the tool's tip rides at a place, from the top of the material.
    fn at(&self, x: f64, y: f64) -> f64 {
        self.tip.sample(x, y) as f64 - self.top + self.allow
    }

    /// Whether a place is within the limits and on the material.
    fn inside(&self, x: f64, y: f64) -> bool {
        self.field.sample(x, y) >= -self.offset && (0.0..=self.job.width()).contains(&x) && (0.0..=self.job.height()).contains(&y)
    }

    /// The grid cell a place is in.
    fn cell_of(&self, x: f64, y: f64) -> usize {
        let tip = &self.tip;
        let (ix, iy) = (
            (x / tip.cell).round().clamp(0.0, (tip.nx - 1) as f64) as usize,
            (y / tip.cell).round().clamp(0.0, (tip.ny - 1) as f64) as usize,
        );
        iy * tip.nx + ix
    }

    /// Whether larger tools left something at a place, at level `li`: everywhere when none went before.
    fn in_rest(&self, li: usize, x: f64, y: f64) -> bool {
        let tip = &self.tip;
        self.rests[li].as_ref().is_none_or(|m| {
            let (ix, iy) = (
                (x / tip.cell).round().clamp(0.0, (tip.nx - 1) as f64) as usize,
                (y / tip.cell).round().clamp(0.0, (tip.ny - 1) as f64) as usize,
            );
            m[iy * tip.nx + ix]
        })
    }

    /// Once round the limits, on the model's surface.
    pub(super) fn boundary_ring(&self, e: &mut Emit) {
        for pts in self.field.contours(-self.offset) {
            let (x0, y0) = (pts[0][0], pts[0][1]);
            e.go_to(x0, y0, self.at(x0, y0));
            for p in pts.iter().chain(std::iter::once(&pts[0])) {
                e.feed(p[0], p[1], self.at(p[0], p[1]));
            }
            e.retract();
        }
    }

    /// One level's rows, in a region of the grid when one is given.
    pub(super) fn rows_at(&self, e: &mut Emit, li: usize, above: f64, region: Option<&Vec<bool>>) {
        let along = self.along;
        let level = self.levels[li];
        let mut forward = true;
        for row in scan_rows(self.lo, self.hi, self.angle, self.step) {
            let needed = |x: f64, y: f64| {
                self.inside(x, y)
                    && self.in_rest(li, x, y)
                    && (level.is_none() || self.at(x, y) < above - crate::geom::NEAR)
                    && region.is_none_or(|m| m[self.cell_of(x, y)])
            };
            let mut spans = row_spans(row, along, &needed);
            if spans.is_empty() {
                continue;
            }
            if !forward {
                spans.reverse();
            }
            for (a, b) in spans {
                let (from, to) = if forward { (a, b) } else { (b, a) };
                let z_of = |x: f64, y: f64| level.map_or(self.at(x, y), |l| self.at(x, y).max(l));
                e.go_to(from[0], from[1], z_of(from[0], from[1]));
                let d = (to[0] - from[0]).hypot(to[1] - from[1]);
                let parts = ((d / along).ceil() as usize).max(1);
                for k in 1..=parts {
                    let t = k as f64 / parts as f64;
                    let (x, y) = (from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t);
                    e.feed(x, y, z_of(x, y));
                }
                e.retract();
            }
            forward = !forward;
        }
    }

    /// The separate parts of what level `li` has to cut, within `within` when given: each the
    /// grid cells it holds, joined side by side.
    fn regions(&self, within: Option<&Vec<bool>>, li: usize) -> Vec<Vec<usize>> {
        let tip = &self.tip;
        // From the top of the material: what's already at it needs nothing.
        // Only the last level is None (the model's own surface), so the one above any level is a height.
        let above = if li == 0 { 0.0 } else { self.levels[li - 1].unwrap() };
        let (nx, ny) = (tip.nx, tip.ny);
        let wanted = |c: usize| {
            let (x, y) = ((c % nx) as f64 * tip.cell, (c / nx) as f64 * tip.cell);
            within.is_none_or(|m| m[c]) && self.inside(x, y) && self.in_rest(li, x, y) && self.at(x, y) < above - crate::geom::NEAR
        };
        let mut seen = vec![false; nx * ny];
        let mut out = Vec::new();
        for start in 0..nx * ny {
            if seen[start] || !wanted(start) {
                continue;
            }
            let (mut part, mut queue) = (Vec::new(), vec![start]);
            seen[start] = true;
            while let Some(c) = queue.pop() {
                part.push(c);
                let (x, y) = (c % nx, c / nx);
                let around = [(x > 0).then(|| c - 1), (x + 1 < nx).then(|| c + 1), (y > 0).then(|| c - nx), (y + 1 < ny).then(|| c + nx)];
                for n in around.into_iter().flatten() {
                    if !seen[n] && wanted(n) {
                        seen[n] = true;
                        queue.push(n);
                    }
                }
            }
            out.push(part);
        }
        out
    }

    /// Takes out the region nearest the tool.
    fn nearest_region(&self, e: &Emit, list: &mut Vec<Vec<usize>>) -> Option<Vec<usize>> {
        let tip = &self.tip;
        let last = e.last();
        let near = |part: &Vec<usize>| {
            part.iter()
                .map(|c| ((c % tip.nx) as f64 * tip.cell - last[0]).hypot((c / tip.nx) as f64 * tip.cell - last[1]))
                .fold(f64::MAX, f64::min)
        };
        let k = (0..list.len()).min_by(|a, b| near(&list[*a]).total_cmp(&near(&list[*b])))?;
        Some(list.swap_remove(k))
    }

    /// Ring after ring inwards from the limits, a stepover apart, each on the model's surface.
    pub(super) fn offset_rings(&self, e: &mut Emit) {
        let mut ring_level = -self.offset;
        loop {
            let rings = self.field.contours(ring_level);
            if rings.is_empty() {
                break;
            }
            for pts in rings {
                let pts = oriented(pts, self.op.climb);
                let (x0, y0) = (pts[0][0], pts[0][1]);
                e.go_to(x0, y0, self.at(x0, y0));
                let n = pts.len();
                for i in 1..=n {
                    let (a, b) = (pts[i - 1], pts[i % n]);
                    let d = (b[0] - a[0]).hypot(b[1] - a[1]);
                    let parts = ((d / self.along).ceil() as usize).max(1);
                    for k in 1..=parts {
                        let t = k as f64 / parts as f64;
                        let (x, y) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
                        e.feed(x, y, self.at(x, y));
                    }
                }
                e.retract();
            }
            ring_level += self.step;
        }
    }

    /// Depth first: a region of the first level, then each separate part of it still to cut one
    /// level down, the nearest first, each down to the bottom before the next, and so on.
    pub(super) fn depth_first(&self, e: &mut Emit) {
        let levels = &self.levels;
        let mut frames: Vec<(usize, Vec<Vec<usize>>)> = vec![(0, self.regions(None, 0))];
        let mut member = vec![false; self.tip.nx * self.tip.ny];
        while let Some((li, mut siblings)) = frames.pop() {
            let Some(next) = self.nearest_region(e, &mut siblings) else { continue };
            frames.push((li, siblings));
            for c in &next {
                member[*c] = true;
            }
            // Only the last level is None (the model's own surface), so the one above any level is a height.
            let above = if li == 0 { 0.0 } else { levels[li - 1].unwrap() };
            self.rows_at(e, li, above, Some(&member));
            let below = if li + 1 < levels.len() { self.regions(Some(&member), li + 1) } else { Vec::new() };
            for c in &next {
                member[*c] = false;
            }
            if !below.is_empty() {
                frames.push((li + 1, below));
            }
        }
    }
}
