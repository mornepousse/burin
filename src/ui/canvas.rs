//! The 2D view: rulers, material sheet, shapes and the mouse tools.

use crate::app::{App, DrawKind, LeftForm, Prim, Tool2, Xform};
use crate::geom::{self, Path, P};
use crate::theme;
use crate::turnedbox::{spun, TurnedBox};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};

pub const MAGENTA: Color32 = crate::theme::PICK;

/// A press-and-sweep with the Trim tool: everything it passes over is trimmed, as one undo.
#[derive(Clone, Debug)]
pub struct TrimStroke {
    pub last: Pos2,
    pub undo_mark: usize,
    pub trail: Vec<Pos2>,
    pub trimmed: usize,
}

#[derive(Clone, Debug, Default)]
pub enum Drag {
    #[default]
    None,
    Box(Pos2),
    Move {
        last: P,
        start: P,
    },
    /// `corner` by which handle it is (corners are types 6 to 9).
    /// `out`: how far the handle is drawn from its own place, taken off the pointer while dragging.
    Scale {
        anchor: P,
        middle: P,
        start: P,
        corner: bool,
        out: Vec2,
        /// How far the box it's a handle of is turned: the three places are as if it wasn't.
        angle: f64,
        orig: Vec<(u64, Vec<Path>)>,
    },
    Rotate {
        centre: P,
        start: P,
        /// How far it has been turned yet, in degrees.
        so_far: f64,
        orig: Vec<(u64, Vec<Path>)>,
    },
    RotateCentre,
    /// `start`: where the point was when the drag began, for values typed during it.
    Node {
        id: u64,
        path: usize,
        index: usize,
        start: P,
    },
    /// An anchor (`part` 0) or one of its handles (1 back, 2 on) of a curve being dragged.
    Handle {
        id: u64,
        anchor: usize,
        part: u8,
    },
    Draw {
        start: P,
    },
    /// A rectangle's corner being rounded: `radius` it had at `start`; `changed` once it has moved.
    Corner {
        id: u64,
        corner: usize,
        start: P,
        radius: f64,
        changed: bool,
    },
    /// A handle of a dimension.
    Dimension(Box<crate::dimhandle::Pull>),
    /// A text slid along its curve.
    CurveText(u64),
    Measure {
        start: P,
    },
    Zoom(Pos2),
    DimLabel {
        index: usize,
        last: Pos2,
    },
    Envelope(usize),
    Guide(usize),
    Sketch {
        elem: crate::constraints::Elem,
        last: P,
    },
    /// A tab of the toolpath form being slid along its shape.
    Tab(usize),
    /// A stretch of line dragged whole with the node tool, from `start`; `from` is the shape as it was.
    Stretch {
        stretch: crate::nodes::Stretch,
        start: P,
        from: Box<(Prim, Vec<Path>)>,
    },
    /// A box drawn with the node tool to pick the curve points inside it.
    NodeBox(Pos2),
}

/// A corner's new place when the shape keeps its proportions: the shorter way wins.
pub(crate) fn keep_proportions(start: P, now: P, anchor: P) -> P {
    let (x0, y0) = (start[0] - anchor[0], start[1] - anchor[1]);
    let aspect = (x0 / y0).abs();
    let nudge = |d: f64| if d == 0.0 { 0.001 } else { d };
    let (dx, dy) = (nudge(now[0] - anchor[0]), nudge(now[1] - anchor[1]));
    let (mut w, mut h) = (dx.abs(), dy.abs());
    if h <= w {
        w = h * aspect;
    } else {
        h = w / aspect;
    }
    [anchor[0] + w.copysign(dx), anchor[1] + h.copysign(dy)]
}

/// A dashed line, drawn only where it crosses `clip` (with a little room). A shape scaled up hugely, or with
/// points that aren't numbers, would otherwise ask for billions of dashes and stop the program.
pub(crate) fn dashed_within(points: &[Pos2], stroke: Stroke, dash: f32, gap: f32, clip: Rect) -> Vec<Shape> {
    let room = clip.expand(dash + gap + 4.0);
    let mut out = Vec::new();
    let mut run: Vec<Pos2> = Vec::new();
    let flush = |run: &mut Vec<Pos2>, out: &mut Vec<Shape>| {
        if run.len() >= 2 {
            out.extend(Shape::dashed_line(run, stroke, dash, gap));
        }
        run.clear();
    };
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        if !(a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite()) {
            flush(&mut run, &mut out);
            continue;
        }
        match clip_segment(a, b, room) {
            Some((p, q)) => {
                if run.last().is_none_or(|l| (*l - p).length() > 0.01) {
                    flush(&mut run, &mut out);
                    run.push(p);
                }
                run.push(q);
                if q != b {
                    flush(&mut run, &mut out);
                }
            }
            None => flush(&mut run, &mut out),
        }
    }
    flush(&mut run, &mut out);
    out
}

/// The part of a segment inside a rectangle (Liang-Barsky), if any. Worked out in double precision, as a
/// segment can run a long way off screen.
fn clip_segment(a: Pos2, b: Pos2, r: Rect) -> Option<(Pos2, Pos2)> {
    let (ax, ay, dx, dy) = (a.x as f64, a.y as f64, b.x as f64 - a.x as f64, b.y as f64 - a.y as f64);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, ax - r.min.x as f64), (dx, r.max.x as f64 - ax), (-dy, ay - r.min.y as f64), (dy, r.max.y as f64 - ay)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
            if t0 > t1 {
                return None;
            }
        }
    }
    let at = |t: f64| pos2((ax + dx * t) as f32, (ay + dy * t) as f32);
    Some((at(t0), if t1 >= 1.0 { b } else { at(t1) }))
}

/// How far a point has gone round the centre, in degrees. With `steps`, to the nearest 15.
pub(crate) fn turned_degrees(centre: P, start: P, now: P, steps: bool) -> f64 {
    let (ax, ay) = (start[0] - centre[0], start[1] - centre[1]);
    let (bx, by) = (now[0] - centre[0], now[1] - centre[1]);
    let degrees = (ax * by - ay * bx).atan2(ax * bx + ay * by).to_degrees();
    if steps {
        (degrees / 15.0).round() * 15.0
    } else {
        degrees
    }
}

/// A selection box drawn from right to left also takes what it touches.
fn box_touches(start: Pos2, now: Pos2) -> bool {
    now.x < start.x
}

/// Whether any part of a straight line lies in a box, even with both its ends outside.
fn segment_meets_box(a: P, b: P, lo: P, hi: P) -> bool {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for axis in 0..2 {
        let d = b[axis] - a[axis];
        if d.abs() < crate::geom::NIL {
            if a[axis] < lo[axis] || a[axis] > hi[axis] {
                return false;
            }
            continue;
        }
        let (p, q) = ((lo[axis] - a[axis]) / d, (hi[axis] - a[axis]) / d);
        let (near, far) = if p < q { (p, q) } else { (q, p) };
        t0 = t0.max(near);
        t1 = t1.min(far);
        if t0 > t1 {
            return false;
        }
    }
    true
}

const RULER: f32 = 24.0;
const SCROLL: f32 = 16.0;

/// The 2D view: where it looks, its grid, and what the pointer does and catches on.
pub struct View2dState {
    /// The pointer catches on what is drawn.
    pub snap_shapes: bool,
    /// Alt is held: nothing catches for now.
    pub snap_held_off: bool,
    pub snap_hit: std::cell::Cell<Option<crate::snap::SnapHit>>,
    pub scale: f32,
    pub origin: egui::Pos2,
    pub auto_fit: bool,
    pub rect: egui::Rect,
    pub snap: bool,
    /// The grid's spacing in job units, as a project file can set it; 0 follows the zoom.
    pub grid_spacing: f64,
    pub grid: bool,
    pub drag: crate::canvas::Drag,
    pub cursor: Option<P>,
    pub guides_locked: bool,
    /// The 3D view the drawing is being worked on through (draw3d.rs), none in the 2D view.
    pub lens: Option<crate::view3d::Projection>,
    /// A drag in the 3D view is the drawing's, rather than turning the view.
    pub lens_held: bool,
}

impl Default for View2dState {
    fn default() -> Self {
        View2dState {
            snap_shapes: true,
            snap_held_off: false,
            snap_hit: std::cell::Cell::new(None),
            scale: 80.0,
            origin: egui::pos2(0.0, 0.0),
            auto_fit: true,
            rect: egui::Rect::NOTHING,
            snap: false,
            grid_spacing: 0.0,
            grid: false,
            drag: crate::canvas::Drag::None,
            cursor: None,
            guides_locked: false,
            lens: None,
            lens_held: false,
        }
    }
}

/// How one path of a shape is drawn.
#[derive(Clone, Copy)]
enum PathLook {
    Chosen,
    PieceMate,
    Construction,
    Plain,
}

/// Where the pointer is in this frame, shared by the steps of `handle_pointer`.
struct PointerNow {
    hover: Option<Pos2>,
    pointer: Option<Pos2>,
    press: Option<Pos2>,
}

impl App {
    pub fn to_screen(&self, p: P) -> Pos2 {
        if let Some(lens) = &self.view2d.lens {
            return lens.project(p[0] as f32, p[1] as f32, 0.0);
        }
        pos2(self.view2d.origin.x + p[0] as f32 * self.view2d.scale, self.view2d.origin.y - p[1] as f32 * self.view2d.scale)
    }

    /// A path's points on the screen, less those that fall on the same spot as the one before.
    fn on_screen(&self, path: &Path) -> Vec<Pos2> {
        let mut out: Vec<Pos2> = Vec::with_capacity(path.pts.len());
        let last = path.pts.len().saturating_sub(1);
        for (k, q) in path.pts.iter().enumerate() {
            let at = self.to_screen(*q);
            if k == last || out.last().is_none_or(|o| (o.x - at.x).abs() > 0.4 || (o.y - at.y).abs() > 0.4) {
                out.push(at);
            }
        }
        out
    }

    pub fn to_world(&self, p: Pos2) -> P {
        if let Some(lens) = &self.view2d.lens {
            return lens.unproject(p);
        }
        [((p.x - self.view2d.origin.x) / self.view2d.scale) as f64, ((self.view2d.origin.y - p.y) / self.view2d.scale) as f64]
    }

    /// How far a moved selection goes when the pointer has gone `wanted` from where it was grabbed:
    /// its nine points (corners, middles of the sides and its centre) are each tried against what
    /// is around, and the one caught nearest decides; so its centre catches on another shape's
    /// centre, or lines up with it, wherever it was grabbed. Without a catch, the grid if it's on.
    /// `applied` is how far it has gone already.
    /// Also what caught: which point of the selection on what ("Centre on Point").
    pub(crate) fn move_snapped_saying(&self, wanted: P, applied: P) -> (P, Option<String>) {
        let Some((lo, hi)) = self.moving_bbox() else { return (wanted, None) };
        // The box where it was before the move.
        let (lo, hi) = ([lo[0] - applied[0], lo[1] - applied[1]], [hi[0] - applied[0], hi[1] - applied[1]]);
        let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let points = [mid, lo, hi, [lo[0], hi[1]], [hi[0], lo[1]], [mid[0], lo[1]], [mid[0], hi[1]], [lo[0], mid[1]], [hi[0], mid[1]]];
        let names = [
            crate::i18n::tr("Centre"),
            crate::i18n::tr("Corner"),
            crate::i18n::tr("Corner"),
            crate::i18n::tr("Corner"),
            crate::i18n::tr("Corner"),
            crate::i18n::tr("Middle of a side"),
            crate::i18n::tr("Middle of a side"),
            crate::i18n::tr("Middle of a side"),
            crate::i18n::tr("Middle of a side"),
        ];
        // A point, centre or crossing caught beats a line followed or a line-up.
        let rank = |k: crate::snap::SnapKind| match k {
            crate::snap::SnapKind::Point
            | crate::snap::SnapKind::Center
            | crate::snap::SnapKind::Middle
            | crate::snap::SnapKind::Crossing => 0,
            _ => 1,
        };
        let mut best: Option<(usize, f64, P, crate::snap::SnapHit, &str)> = None;
        // A little wider than the pointer's own reach: the shape's points are what's aimed with.
        for (p, name) in points.iter().zip(names) {
            let moved = [p[0] + wanted[0], p[1] + wanted[1]];
            let Some(hit) = self.smart_snap_within(moved, 12.0) else { continue };
            let fix = [hit.at[0] - moved[0], hit.at[1] - moved[1]];
            let d = fix[0].hypot(fix[1]);
            let r = rank(hit.kind);
            if best.as_ref().is_none_or(|b| (r, d) < (b.0, b.1)) {
                best = Some((r, d, fix, hit, name));
            }
        }
        if let Some((_, _, fix, hit, name)) = best {
            self.view2d.snap_hit.set(Some(hit));
            return ([wanted[0] + fix[0], wanted[1] + fix[1]], Some(tf!("{} on {}", name, hit.kind.label())));
        }
        self.view2d.snap_hit.set(None);
        if self.view2d.snap {
            // On the grid: its bottom left corner on a grid point.
            let corner = [lo[0] + wanted[0], lo[1] + wanted[1]];
            let on = self.snapped(corner);
            return ([on[0] - lo[0], on[1] - lo[1]], None);
        }
        (wanted, None)
    }

    /// Fits the whole sheet in `rect`, with the same small margin as the pictures.
    pub fn fit_view(&mut self, rect: Rect) {
        // Never from a size of nothing or less (a value being typed): the view would have no scale.
        let sane = |v: f64| if v.is_finite() && v > 0.0 { v as f32 } else { 1.0 };
        let (w, h) = (sane(self.doc.job.width), sane(self.doc.job.height));
        // For pictures of a whole drawing that runs past its sheet: BURIN_FIT_ALL=1.
        if std::env::var_os("BURIN_FIT_ALL").is_some() {
            if let Some((lo, hi)) = geom::bbox(self.doc.vectors.iter().flat_map(|v| v.paths.iter())) {
                let (lo, hi) = ([lo[0].min(0.0), lo[1].min(0.0)], [hi[0].max(w as f64), hi[1].max(h as f64)]);
                let (dw, dh) = ((hi[0] - lo[0]) as f32, (hi[1] - lo[1]) as f32);
                self.view2d.scale = (rect.width() * 0.953 / dw).min(rect.height() * 0.953 / dh);
                let c = rect.center();
                self.view2d.origin =
                    pos2(c.x - (lo[0] as f32 + dw / 2.0) * self.view2d.scale, c.y + (lo[1] as f32 + dh / 2.0) * self.view2d.scale);
                return;
            }
        }
        // Several sheets: all of them side by side, with room above for their names.
        let count = self.doc.sheet_count();
        let (left, w, h) = if count > 1 {
            let left = self.doc.sheet_shift(0);
            let right = (0..count).map(|k| self.doc.sheet_shift(k) + self.doc.sheet_job(k).width).fold(f64::MIN, f64::max);
            let tall = (0..count).map(|k| self.doc.sheet_job(k).height).fold(0.0, f64::max);
            (left as f32, sane(right - left), sane(tall) * 1.08)
        } else {
            (0.0, w, h)
        };
        self.view2d.scale = (rect.width() * 0.953 / w).min(rect.height() * 0.953 / h);
        if !self.view2d.scale.is_finite() || self.view2d.scale <= 0.0 {
            self.view2d.scale = 1.0;
        }
        let c = rect.center();
        self.view2d.origin = pos2(c.x - (left + w / 2.0) * self.view2d.scale, c.y + h * self.view2d.scale / 2.0);
    }

    /// The furthest out the view zooms: a tenth of the size that fits the whole sheet (or the
    /// old 0.2 pixel per unit, when that is further), so a sheet of two metres or more can still
    /// be seen whole with room around it in a small window.
    // min then max rather than clamp: a NaN gives 0.2 here, where clamp would pass it on.
    #[allow(clippy::manual_clamp)]
    fn least_scale(&self) -> f32 {
        let (w, h) = (self.doc.job.width.max(1.0) as f32, self.doc.job.height.max(1.0) as f32);
        let r = if self.view2d.rect.is_positive() { self.view2d.rect } else { Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0)) };
        let fits = (r.width() / w).min(r.height() / h);
        (fits / 10.0).min(0.2).max(1e-4)
    }

    fn zoom_about(&mut self, at: Pos2, factor: f32) {
        let world = self.to_world(at);
        self.view2d.scale = (self.view2d.scale * factor).clamp(self.least_scale(), 100_000.0);
        let now = self.to_screen(world);
        self.view2d.origin += at - now;
    }

    /// Trims under the pointer: the moment the button goes down, then all along the sweep.
    fn continue_trim_stroke(&mut self, at: Pos2, shift: bool) {
        let Some(stroke) = &self.trim_stroke else {
            self.trim_stroke = Some(TrimStroke { last: at, undo_mark: self.undo.len(), trail: vec![at], trimmed: 0 });
            let world = self.to_world(at);
            let hit = self.trim_at(world, (8.0 / self.view2d.scale) as f64, shift);
            if let Some(s) = &mut self.trim_stroke {
                s.trimmed += usize::from(hit);
            }
            return;
        };
        let last = stroke.last;
        let gap = (at - last).length();
        if gap < 1.0 {
            return;
        }
        // A sweep takes only the lines it really crosses, each where it crosses: passing close to a
        // line (or along the one just cut, near where it was crossed) takes nothing.
        let (from, to) = (self.to_world(last), self.to_world(at));
        let mut crossed: Vec<(f64, P)> = Vec::new();
        for v in self.doc.vectors.iter().filter(|v| self.doc.can_pick(v)) {
            for path in &v.paths {
                for (a, b) in path.segments() {
                    if let Some(t) = crate::edit::segment_cross(from, to, a, b) {
                        crossed.push((t, [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t]));
                    }
                }
            }
        }
        crossed.sort_by(|x, y| x.0.total_cmp(&y.0));
        let reach = (0.5 / self.view2d.scale) as f64;
        let mut hits = 0;
        for (_, world) in crossed {
            hits += usize::from(self.trim_at(world, reach, shift));
        }
        if let Some(s) = &mut self.trim_stroke {
            s.last = at;
            s.trail.push(at);
            s.trimmed += hits;
        }
    }

    fn finish_trim_stroke(&mut self) {
        let Some(stroke) = self.trim_stroke.take() else { return };
        // However many pieces went, one undo brings them all back.
        self.undo.truncate(stroke.undo_mark + usize::from(stroke.trimmed > 0));
        if stroke.trimmed > 1 && !self.status.contains(crate::i18n::tr("rule")) {
            self.status = tf!("Trimmed {} sections.", stroke.trimmed);
        } else if stroke.trimmed > 0
            && self.status == crate::i18n::tr("That line doesn't cross anything. Hold Shift and click to delete it.")
        {
            self.status = crate::i18n::tr("Ready").into();
        }
    }

    /// The grid's fine and bold spacings at this zoom, in job units.
    pub fn grid_steps(&self) -> (f64, f64) {
        if self.view2d.grid_spacing > 0.0 {
            return (self.view2d.grid_spacing, self.view2d.grid_spacing * 5.0);
        }
        let fine = nice_step(16.0 / self.view2d.scale as f64);
        (fine, fine * 5.0)
    }

    /// The spacing the grid is drawn at: a set spacing, five times over as often as needed so the
    /// lines stay at least 6 pixels apart when zoomed out.
    fn grid_drawn_steps(&self) -> (f64, f64) {
        let (mut fine, _) = self.grid_steps();
        while fine * (self.view2d.scale as f64) < 6.0 && fine > 0.0 {
            fine *= 5.0;
        }
        (fine, fine * 5.0)
    }

    pub(crate) fn visible_vectors(&self) -> impl Iterator<Item = &crate::app::Vector> {
        self.doc.vectors.iter().filter(|v| self.doc.shows(v))
    }

    fn pickable(&self, v: &crate::app::Vector) -> bool {
        self.doc.can_pick(v)
    }

    /// The shape whose outline is under the pointer.
    pub(crate) fn pick_edge(&self, at: Pos2) -> Option<u64> {
        let w = self.to_world(at);
        let reach = (6.0 / self.view2d.scale) as f64;
        let mut best: Option<(f64, u64)> = None;
        for v in self.visible_vectors().filter(|v| self.pickable(v)) {
            for (a, b) in v.paths.iter().flat_map(|p| p.segments()) {
                let d = geom::dist2_seg(w, a, b);
                if d <= reach * reach && best.is_none_or(|(old, id)| self.picks_over(d, v.id, old, id)) {
                    best = Some((d, v.id));
                }
            }
        }
        best.map(|(_, id)| id)
    }

    /// Whether a shape `near` away beats the one found so far. Shapes lying on each other (a copy
    /// pasted in place) are equally near: then the selected one wins, else the one drawn last (on top).
    fn picks_over(&self, near: f64, id: u64, old_near: f64, old_id: u64) -> bool {
        let tie = (near - old_near).abs() <= crate::geom::NIL + 1e-9 * old_near.abs();
        if !tie {
            return near < old_near;
        }
        let (new_sel, old_sel) = (self.selected.contains(&id), self.selected.contains(&old_id));
        new_sel || !old_sel
    }

    /// The shape under the pointer: nearest edge first, then the smallest shape around it.
    pub(crate) fn pick(&self, at: Pos2) -> Option<u64> {
        if let Some(id) = self.pick_edge(at) {
            return Some(id);
        }
        let w = self.to_world(at);
        let mut inside: Option<(f64, u64)> = None;
        for v in self.visible_vectors().filter(|v| self.pickable(v)) {
            if geom::inside_even_odd(&v.paths, w) {
                let (lo, hi) = geom::bbox(&v.paths)?;
                let area = (hi[0] - lo[0]) * (hi[1] - lo[1]);
                if inside.is_none_or(|(old, old_id)| self.picks_over(area, v.id, old, old_id)) {
                    inside = Some((area, v.id));
                }
            }
        }
        inside.map(|(_, id)| id)
    }

    /// The shapes a selection box takes: those wholly inside it, and those it `touches` as well.
    /// A box lying entirely within a large shape doesn't touch its outline, so doesn't take it.
    fn box_picks(&self, a: P, b: P, touches: bool) -> Vec<u64> {
        let lo = [a[0].min(b[0]), a[1].min(b[1])];
        let hi = [a[0].max(b[0]), a[1].max(b[1])];
        self.visible_vectors()
            .filter(|v| self.pickable(v))
            .filter(|v| {
                let Some((low, high)) = geom::bbox(&v.paths) else { return false };
                if low[0] >= lo[0] && low[1] >= lo[1] && high[0] <= hi[0] && high[1] <= hi[1] {
                    return true;
                }
                touches && v.paths.iter().any(|p| p.segments().any(|(s, e)| segment_meets_box(s, e, lo, hi)))
            })
            .map(|v| v.id)
            .collect()
    }

    /// The handles for resizing, each with the point that stays put: the corners, then the middles
    /// of the sides. Only once a click on the selection has asked for them.
    pub(crate) fn handle_rects(&self) -> Vec<(Pos2, P)> {
        self.handle_points().into_iter().map(|h| (self.to_screen(h.place) + h.out, h.anchor)).collect()
    }

    /// The box the handles are on: turned, when the chosen shapes are.
    fn handle_box(&self) -> Option<TurnedBox> {
        if self.handles_on.as_deref() != Some(self.selected.as_slice()) {
            return None;
        }
        self.turned_box()
    }

    /// The same handles in the drawing's own units.
    fn handle_points(&self) -> Vec<BoxHandle> {
        let Some(b) = self.handle_box() else { return Vec::new() };
        let (lo, hi) = (b.lo, b.hi);
        let [mx, my] = b.middle();
        let ends = [
            ([lo[0], lo[1]], [hi[0], hi[1]]),
            ([hi[0], lo[1]], [lo[0], hi[1]]),
            ([hi[0], hi[1]], [lo[0], lo[1]]),
            ([lo[0], hi[1]], [hi[0], lo[1]]),
            ([mx, lo[1]], [mx, hi[1]]),
            ([hi[0], my], [lo[0], my]),
            ([mx, hi[1]], [mx, lo[1]]),
            ([lo[0], my], [hi[0], my]),
        ];
        let seen = |(i, (start, anchor)): (usize, (P, P))| BoxHandle {
            start,
            anchor,
            place: b.on_sheet(start),
            out: spun_out(HANDLE_OUT[i], b.angle),
        };
        ends.into_iter().enumerate().map(seen).collect()
    }

    /// With one text chosen, the gap between its letters or lines under the pointer.
    pub(crate) fn text_gap_under(&self, p: Pos2) -> Option<(u64, crate::fonts::TextGap)> {
        let [only] = self.selected.as_slice() else { return None };
        let v = self.doc.vectors.iter().find(|v| v.id == *only)?;
        let Prim::Text { at, height, text, style } = &v.prim else { return None };
        if style.vertical {
            return None;
        }
        let reach = (TEXT_GAP_REACH / self.view2d.scale) as f64;
        crate::fonts::gap_at(text, *height, *at, style, self.to_world(p), reach).map(|g| (v.id, g))
    }

    /// Text spacing clicks: letters or lines closer, apart with
    /// Shift, by a bigger step with Ctrl. One undo step each.
    /// `line`: every letter of the line the gap is in (Alt).
    pub(crate) fn move_text_gap(&mut self, id: u64, gap: crate::fonts::TextGap, apart: bool, coarse: bool, line: bool) {
        let Some(i) = self.doc.vectors.iter().position(|v| v.id == id) else { return };
        let Prim::Text { at, height, text, mut style } = self.doc.vectors[i].prim.clone() else { return };
        let changed = match gap {
            crate::fonts::TextGap::Letter(index) if line => crate::fonts::adjust_line(&text, height, at, &mut style, index, apart, coarse),
            _ => crate::fonts::adjust_gap(&text, height, at, &mut style, gap, apart, coarse),
        };
        if !changed {
            return;
        }
        self.checkpoint();
        let prim = Prim::Text { at, height, text, style };
        self.doc.vectors[i].paths = prim.paths();
        self.doc.vectors[i].prim = prim;
        self.dirty = true;
    }

    /// The handles for turning, a little beyond the corners.
    pub(crate) fn rotate_handles(&self) -> Vec<Pos2> {
        let Some(b) = self.handle_box() else { return Vec::new() };
        let beyond = 17.0;
        let aways = [vec2(-beyond, beyond), vec2(beyond, beyond), vec2(beyond, -beyond), vec2(-beyond, -beyond)];
        b.corners().into_iter().zip(aways).map(|(corner, away)| self.to_screen(corner) + spun_out(away, b.angle)).collect()
    }

    /// What the selection turns about: the middle of what moves with it, unless it has been moved.
    pub(crate) fn rotation_centre(&self) -> Option<P> {
        if let Some(c) = self.rotate_centres.get(&self.centre_key()) {
            return Some(*c);
        }
        let (lo, hi) = self.moving_bbox()?;
        Some([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0])
    }

    pub fn fit_selection(&mut self, rect: Rect) {
        let Some((lo, hi)) = self.selected_bbox() else {
            self.fit_view(rect);
            return;
        };
        let (w, h) = (((hi[0] - lo[0]) as f32).max(0.01), ((hi[1] - lo[1]) as f32).max(0.01));
        self.view2d.scale = (rect.width() * 0.7 / w).min(rect.height() * 0.7 / h);
        let c = rect.center();
        self.view2d.origin =
            pos2(c.x - ((lo[0] + hi[0]) / 2.0) as f32 * self.view2d.scale, c.y + ((lo[1] + hi[1]) / 2.0) as f32 * self.view2d.scale);
        self.view2d.auto_fit = false;
    }

    pub fn view_2d(&mut self, ui: &mut egui::Ui, full: Rect) {
        let sheet_rect = Rect::from_min_max(
            pos2(full.left() + RULER + 1.0, full.top() + RULER + 1.0),
            pos2(full.right() - SCROLL, full.bottom() - SCROLL),
        );
        if self.view2d.auto_fit && sheet_rect != self.view2d.rect {
            self.fit_view(sheet_rect);
        }
        self.view2d.rect = sheet_rect;
        self.view_rect = sheet_rect;

        let response = ui.allocate_rect(sheet_rect, Sense::click_and_drag());
        self.view2d.snap_held_off = ui.input(|i| i.modifiers.alt);
        self.point_at_drawing(ui, &response, sheet_rect);
        // For a picture of a menu: BURIN_MENU_SHOT=1 shows the right-click menu open in the
        // middle of the view, BURIN_MENU_SHOT=edit or file a menu of the top bar.
        if let Some(which) = std::env::var_os("BURIN_MENU_SHOT") {
            let at = sheet_rect.center();
            egui::Area::new(egui::Id::unique("menu-shot")).fixed_pos(at).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    // Laid out as a menu of the top bar: entries the menu's width.
                    ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                        ui.set_max_width(320.0);
                        match which.to_str() {
                            Some("edit") => self.edit_menu(ui),
                            Some("file") => self.file_menu(ui, true),
                            Some("help") => self.help_menu(ui),
                            _ => self.canvas_menu(ui),
                        }
                    });
                });
            });
        }
        // Guides are pulled out of the rulers.
        let top = Rect::from_min_max(pos2(sheet_rect.left(), full.top()), pos2(sheet_rect.right(), sheet_rect.top()));
        let side = Rect::from_min_max(pos2(full.left(), sheet_rect.top()), pos2(sheet_rect.left(), sheet_rect.bottom()));
        for (rect, vertical, name) in [(top, false, crate::i18n::tr("Top ruler")), (side, true, crate::i18n::tr("Side ruler"))] {
            let ruler = ui
                .interact(rect, ui.scope_id().with(name), Sense::drag())
                .on_hover_text(crate::i18n::tr("Drag onto the sheet to add a guide line"));
            crate::ui::label_widget(&ruler, name);
            if ruler.drag_started() {
                self.checkpoint();
                self.shown.guides = true;
                self.doc.guides.push(crate::snap::Guide::straight(vertical, -1e6));
                self.view2d.drag = Drag::Guide(self.doc.guides.len() - 1);
            }
        }
        if let Drag::Guide(index) = self.view2d.drag {
            let (at, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
            self.drag_guide(index, at, down, sheet_rect);
        }
        self.paint_sheet(ui, sheet_rect);
        self.sheet_tabs(ui, sheet_rect);
        self.paint_rulers(ui, full, sheet_rect);
        self.scrollbars(ui, sheet_rect);
    }

    /// What the pointer does to the drawing, its right clicks too.
    pub(crate) fn point_at_drawing(&mut self, ui: &mut egui::Ui, response: &egui::Response, rect: Rect) {
        // A right click ends a line being drawn; otherwise it opens the menu below.
        let drawing_line = matches!(&self.left, LeftForm::Draw(f) if matches!(f.kind, DrawKind::Polyline | DrawKind::Curve));
        // A right click leaves a shape's form (circle, rectangle...), as Escape does.
        let shape_form = matches!(&self.left, LeftForm::Draw(f) if !matches!(f.kind, DrawKind::Polyline | DrawKind::Curve));
        self.handle_pointer(ui, response, rect);
        if shape_form && response.secondary_clicked() {
            self.close_left_form();
            self.tool = Tool2::Select;
            self.status = crate::i18n::tr("Form closed.").into();
        }
        if !drawing_line && !shape_form && self.tool != Tool2::Pan {
            // The shape under the pointer is what the menu is about, unless it is already among
            // the chosen ones.
            if response.secondary_clicked() {
                let at = response.interact_pointer_pos();
                let shape = at.and_then(|p| self.pick(p));
                if let Some(id) = shape {
                    if !self.selected.contains(&id) {
                        self.selected = vec![id];
                    }
                }
                // On a dimension, or a guide with no shape under it: their own menus.
                self.dim.menu = at.and_then(|p| self.dim_at(p));
                self.menu_guide = if shape.is_none() && self.dim.menu.is_none() { at.and_then(|p| self.any_guide_at(p)) } else { None };
            }
            response.context_menu(|ui| match (self.dim.menu, self.menu_guide) {
                (Some(i), _) => self.dimension_menu(ui, i),
                (None, Some(i)) => self.guide_menu(ui, i),
                (None, None) => self.canvas_menu(ui),
            });
        }
    }

    fn handle_pointer(&mut self, ui: &mut egui::Ui, response: &egui::Response, rect: Rect) {
        let (modifiers, scroll) = ui.input(|i| (i.modifiers, i.smooth_scroll_delta.y));
        let hover = response.hover_pos();
        self.view2d.cursor = hover.map(|p| self.to_world(p));
        self.zoom_with_wheel(hover, scroll);
        if self.pan_with_drag(response) {
            return;
        }
        if self.tool == Tool2::Pan {
            return;
        }
        // A drag is only recognised after some movement, so its start is where the button went down.
        let press = response.drag_started_by(egui::PointerButton::Primary).then(|| ui.input(|i| i.pointer.press_origin())).flatten();
        let pointer = response.interact_pointer_pos().or(hover);
        let now = PointerNow { hover, pointer, press };

        if matches!(self.view2d.drag, Drag::Guide(_)) {
            return;
        }
        if self.tp_list.placing_tabs && matches!(&self.right, crate::app::RightMode::Op { op, .. } if op.tabs) {
            self.place_tabs(response, press, pointer);
            return;
        }
        if self.open_guide_on_double_click(response, &now) {
            return;
        }
        if self.drag_dimension(response, pointer, press)
            || self.drag_curve_text(response, pointer, press)
            || self.drag_picture(response, pointer, press)
        {
            return;
        }
        if self.pick_up_guide(&now) {
            return;
        }
        if self.handle_dimension_label(response, &now) {
            return;
        }
        // Line tools add a point per click and finish on a double click.
        if matches!(&self.left, LeftForm::Draw(f) if matches!(f.kind, DrawKind::Polyline | DrawKind::Curve)) {
            self.handle_line_tool(ui, response, &now);
            return;
        }
        if self.handle_xform_tool(ui, response, &now) {
            return;
        }
        if self.drag_corners(response, pointer, press) {
            return;
        }
        if matches!(&self.left, LeftForm::Draw(_)) {
            self.handle_draw(response, pointer, press, modifiers.shift);
            return;
        }
        if self.click_other_sheet(response, &now) {
            return;
        }
        match self.tool {
            Tool2::Measure => self.handle_measure(response, pointer, press),
            Tool2::Pencil => self.handle_pencil(response, pointer, modifiers.alt),
            Tool2::ZoomBox => self.handle_zoom_box(response, pointer, press, rect),
            Tool2::Nodes => self.handle_nodes(response, pointer, press),
            Tool2::Select | Tool2::Pan => self.handle_select(response, pointer, press, modifiers.shift),
        }
    }

    fn zoom_with_wheel(&mut self, hover: Option<Pos2>, scroll: f32) {
        if let Some(p) = hover {
            if scroll != 0.0 && self.view2d.lens.is_none() {
                self.zoom_about(p, (scroll * 0.002).exp());
                self.view2d.auto_fit = false;
            }
        }
    }

    /// The middle or right button (or the Pan tool's left one) drags the view. True when it did.
    fn pan_with_drag(&mut self, response: &egui::Response) -> bool {
        if response.dragged_by(egui::PointerButton::Middle)
            || response.dragged_by(egui::PointerButton::Secondary)
            || (self.tool == Tool2::Pan && response.dragged_by(egui::PointerButton::Primary))
        {
            if self.view2d.lens.is_none() {
                self.view2d.origin += response.drag_delta();
                self.view2d.auto_fit = false;
            }
            return true;
        }
        false
    }

    /// A double click on a guide opens its window, unless a tool or a shape comes first.
    fn open_guide_on_double_click(&mut self, response: &egui::Response, now: &PointerNow) -> bool {
        if response.double_clicked() && matches!(self.left, LeftForm::None) && self.tool == Tool2::Select {
            if let Some(i) = now.pointer.filter(|p| self.pick(*p).is_none()).and_then(|p| self.any_guide_at(p)) {
                self.open_guide(i);
                return true;
            }
        }
        false
    }

    /// An existing guide can be picked up, unless a tool or a shape comes first.
    fn pick_up_guide(&mut self, now: &PointerNow) -> bool {
        if let Some(p) = now.press {
            let free = matches!(self.left, LeftForm::None) && self.tool == Tool2::Select && self.pick(p).is_none();
            if let Some(i) = self.guide_at(p).filter(|_| free) {
                self.checkpoint();
                self.view2d.drag = Drag::Guide(i);
                return true;
            }
        }
        false
    }

    /// Dimension labels: drag to place, click to change the value.
    fn handle_dimension_label(&mut self, response: &egui::Response, now: &PointerNow) -> bool {
        if let Drag::DimLabel { index, last } = self.view2d.drag {
            if let Some(p) = now.pointer {
                let d = (p - last) / self.view2d.scale;
                if let Some(c) = self.doc.constraints.get_mut(index) {
                    c.place[0] += d.x as f64;
                    c.place[1] -= d.y as f64;
                }
                self.view2d.drag = Drag::DimLabel { index, last: p };
            }
            if response.drag_stopped() {
                self.view2d.drag = Drag::None;
            }
            return true;
        }
        let trimming = matches!(&self.left, LeftForm::Xform(f) if f.kind == Xform::Trim);
        if let Some(i) = now.press.filter(|_| !trimming).and_then(|p| self.dim_at(p)) {
            // `i` was found from the press, so there is one.
            self.view2d.drag = Drag::DimLabel { index: i, last: now.press.unwrap() };
            return true;
        }
        // A click on a dimension opens its value to change it.
        if (response.clicked() || response.double_clicked()) && !trimming {
            if let Some(i) = now.pointer.and_then(|p| self.dim_at(p)) {
                self.open_dimension(i);
                return true;
            }
        }
        false
    }

    /// Polyline and curve tools: a point per click, a double click or Enter-like key finishes.
    fn handle_line_tool(&mut self, ui: &egui::Ui, response: &egui::Response, now: &PointerNow) {
        let (press, pointer) = (now.press, now.pointer);
        if response.secondary_clicked() {
            self.finish_line(false);
            self.left = LeftForm::None;
            return;
        }
        if ui.input(|i| i.key_pressed(egui::Key::Space)) && !ui.ctx().egui_wants_keyboard_input() {
            self.finish_line(false);
            return;
        }
        let let_go = response.drag_stopped() || !ui.input(|i| i.pointer.primary_down());
        if self.pull_line_point(press, pointer, let_go) {
            return;
        }
        if response.double_clicked() {
            self.finish_line(false);
        } else if response.clicked() {
            if let Some(p) = pointer {
                let last = match &self.left {
                    LeftForm::Draw(f) => f.points.last().copied(),
                    _ => None,
                };
                let world = self.line_point(self.to_world(p), last).0;
                let first = match &self.left {
                    LeftForm::Draw(f) => f.points.first().copied(),
                    _ => None,
                };
                let count = match &self.left {
                    LeftForm::Draw(f) => f.points.len(),
                    _ => 0,
                };
                let closes = first.is_some_and(|f| count >= 3 && (self.to_screen(f) - p).length() < 8.0);
                if closes {
                    self.finish_line(true);
                } else {
                    self.add_line_point(world);
                }
            }
        }
    }

    /// The transform forms that work on the drawing area (fillet, trim, distort, rules, dimension).
    /// True when one of them took the pointer.
    fn handle_xform_tool(&mut self, ui: &egui::Ui, response: &egui::Response, now: &PointerNow) -> bool {
        let LeftForm::Xform(f) = &self.left else { return false };
        let f = f.clone();
        let reach = (8.0 / self.view2d.scale) as f64;
        match f.kind {
            Xform::Fillet => {
                self.handle_fillet(response, now, &f, reach);
                true
            }
            Xform::Trim => {
                self.handle_trim(ui, response, now, reach);
                true
            }
            Xform::Distort if self.envelope.as_ref().is_some_and(|e| e.has_handles()) => {
                self.handle_distort(response, now);
                true
            }
            Xform::Constraints => {
                self.handle_rules(response, now, &f, reach);
                true
            }
            Xform::Dimension => {
                self.handle_dimension_tool(response, now, &f);
                true
            }
            _ => false,
        }
    }

    fn handle_fillet(&mut self, response: &egui::Response, now: &PointerNow, f: &crate::app::XformForm, reach: f64) {
        if response.clicked() {
            if let Some(p) = now.pointer {
                let at = self.to_world(p);
                // A corner rounded before: put back as it was, or rounded the new way.
                if !self.refillet_at(at, reach, f.distance, f.fillet) {
                    self.fillet_at(at, reach, f.distance, f.fillet);
                }
            }
        }
    }

    fn handle_trim(&mut self, ui: &egui::Ui, response: &egui::Response, now: &PointerNow, reach: f64) {
        let (down, shift) = ui.input(|i| (i.pointer.primary_down(), i.modifiers.shift));
        if down && (self.trim_stroke.is_some() || response.is_pointer_button_down_on()) {
            if let Some(p) = now.pointer {
                self.continue_trim_stroke(p, shift);
            }
        } else if self.trim_stroke.is_some() {
            self.finish_trim_stroke();
        } else if response.clicked() {
            // Pressed and released within one frame.
            if let Some(p) = now.pointer {
                let at = self.to_world(p);
                self.trim_at(at, reach, shift);
            }
        }
    }

    fn handle_distort(&mut self, response: &egui::Response, now: &PointerNow) {
        if let Some(p) = now.press {
            let Some(corners) = self.envelope.as_ref().map(|e| e.corners) else { return };
            let hit = (0..4).find(|i| (self.to_screen(corners[*i]) - p).length() < 10.0);
            if let Some(i) = hit {
                self.view2d.drag = Drag::Envelope(i);
            }
        }
        if let (Drag::Envelope(i), Some(p)) = (&self.view2d.drag, now.pointer) {
            let (i, to) = (*i, self.snapped(self.to_world(p)));
            self.move_envelope_corner(i, to);
        }
        if response.drag_stopped() {
            self.view2d.drag = Drag::None;
        }
    }

    fn handle_rules(&mut self, response: &egui::Response, now: &PointerNow, f: &crate::app::XformForm, reach: f64) {
        use crate::constraints::Want;
        let (hover, press, pointer) = (now.hover, now.press, now.pointer);
        let want = match (f.smart, f.constraint) {
            (false, Some(kind)) => kind.want(&self.rules.picks),
            _ => Some(Want::Any),
        };
        self.rules.hover_elem = match (want, hover) {
            (Some(w), Some(p)) => self.pick_element(self.to_world(p), reach, w),
            _ => None,
        };
        // The rules' badges answer to the pointer first.
        let chip_at = |app: &App, at: Pos2| app.rule_chips().into_iter().find(|(_, r)| r.contains(at)).map(|(i, _)| i);
        if self.rules.shown {
            if let Some(i) = hover.and_then(|p| chip_at(self, p)) {
                self.rules.hover = Some(i);
                self.rules.hover_elem = None;
            }
        }
        // Drag anything to see how the rules let it move.
        if let Some(p) = press {
            let at = self.to_world(p);
            if let Some(e) = self.pick_element(at, reach, Want::Any) {
                self.rules.selected = None;
                self.begin_sketch_drag(e, self.snapped(at));
            }
        }
        if let (Drag::Sketch { elem, last }, Some(p)) = (self.view2d.drag.clone(), pointer) {
            let to = self.snapped(self.to_world(p));
            if to != last {
                self.sketch_drag(elem, last, to);
                self.view2d.drag = Drag::Sketch { elem, last: to };
            }
            if response.drag_stopped() {
                self.end_sketch_drag();
            }
            return;
        }
        if response.clicked() {
            if let Some(p) = pointer.filter(|p| self.dim_at(*p).is_none()) {
                if let Some(i) = chip_at(self, p).filter(|_| self.rules.shown) {
                    self.rules.selected = if self.rules.selected == Some(i) { None } else { Some(i) };
                    return;
                }
                self.rules.selected = None;
                self.rules.note = None;
                let at = self.to_world(p);
                self.sketch_click(f, at, reach);
            }
        }
    }

    fn handle_dimension_tool(&mut self, response: &egui::Response, now: &PointerNow, f: &crate::app::XformForm) {
        if let Some(p) = now.press {
            self.view2d.drag = Drag::Measure { start: self.snapped(self.to_world(p)) };
        }
        if response.drag_stopped() {
            if let (Drag::Measure { start }, Some(p)) = (self.view2d.drag.clone(), now.pointer) {
                let end = self.snapped(self.to_world(p));
                self.add_dimension(start, end, f.dim, f);
            }
            self.view2d.drag = Drag::None;
        }
    }

    /// A click on a greyed sheet works on that sheet; the pointer shows it can be clicked.
    fn click_other_sheet(&mut self, response: &egui::Response, now: &PointerNow) -> bool {
        if self.tool == Tool2::Select {
            if let Some(k) = now.pointer.and_then(|p| self.sheet_at(p)) {
                if self.pick(now.pointer.unwrap_or_default()).is_none() {
                    response.ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    if response.clicked() {
                        self.show_sheet(k);
                        self.status = tf!("Working on sheet {}.", k + 1);
                        return true;
                    }
                }
            }
        }
        false
    }

    fn handle_draw(&mut self, response: &egui::Response, pointer: Option<Pos2>, press: Option<Pos2>, shift: bool) {
        // Shift + click loads an existing shape into the form.
        if shift && response.clicked() {
            if let Some(id) = pointer.and_then(|p| self.pick(p)) {
                let shape = self.doc.vectors.iter().find(|v| v.id == id).cloned();
                if let (Some(shape), LeftForm::Draw(f)) = (shape, &mut self.left) {
                    if f.load_shape(&shape) {
                        f.formulas.clear();
                        self.doc.formulas_into_form(f);
                        self.selected = vec![id];
                    } else {
                        self.status = crate::i18n::tr("That shape is a different kind, so this form can't edit it.").into();
                    }
                }
            }
            return;
        }
        if response.clicked() {
            // A click places a new shape of the form's size there, held by the form's chosen point
            // (its middle unless another is chosen): holes on a square's corners take one click each.
            if let (Some(p), LeftForm::Draw(f)) = (pointer, &self.left) {
                let world = self.snapped(self.to_world(p));
                let off = if f.kind == DrawKind::Text {
                    [0.0, 0.0]
                } else {
                    f.prim().and_then(|q| geom::bbox(&q.paths())).map_or([0.0, 0.0], |(lo, hi)| {
                        let a = crate::edit::anchor_point(lo, hi, f.anchor);
                        [a[0] - f.c[0], a[1] - f.c[1]]
                    })
                };
                if let LeftForm::Draw(f) = &mut self.left {
                    f.c = [world[0] - off[0], world[1] - off[1]];
                    f.editing = None;
                    // Placed by the click, not by a sum.
                    f.formulas.remove("x");
                    f.formulas.remove("y");
                }
                self.apply_draw();
            }
            return;
        }
        if let Some(p) = press {
            let start = self.snapped(self.to_world(p));
            self.view2d.drag = Drag::Draw { start };
            if let LeftForm::Draw(f) = &mut self.left {
                f.editing = None;
                // Drawn by hand: its size and place come from the drag, not from sums.
                f.formulas.clear();
            }
        }
        if let (Drag::Draw { start }, Some(p)) = (&self.view2d.drag, pointer) {
            let start = *start;
            let now = self.snapped(self.to_world(p));
            // Sizes dragged go by whole millimetres (sixteenths of an inch), so no 4.973 comes of a
            // drag; Alt, which lets the pointer go free of snapping, lets the size go free too.
            let step = if self.view2d.snap_held_off {
                0.0
            } else if self.doc.job.units == crate::app::Units::Mm {
                1.0
            } else {
                0.0625
            };
            let whole = |v: f64| if step > 0.0 { ((v / step).round() * step).max(step) } else { v };
            let use_dia = matches!(&self.left, LeftForm::Draw(f) if f.use_dia);
            if let LeftForm::Draw(f) = &mut self.left {
                let radius = (now[0] - start[0]).hypot(now[1] - start[1]);
                // A circle's size goes by whole diameters when it is given as a diameter.
                let radius = if use_dia && f.kind == DrawKind::Circle { whole(radius * 2.0) / 2.0 } else { whole(radius) };
                let now = [
                    start[0] + whole((now[0] - start[0]).abs()) * (now[0] - start[0]).signum(),
                    start[1] + whole((now[1] - start[1]).abs()) * (now[1] - start[1]).signum(),
                ];
                match f.kind {
                    DrawKind::Rect => {
                        f.c = [(start[0] + now[0]) / 2.0, (start[1] + now[1]) / 2.0];
                        f.w = (now[0] - start[0]).abs();
                        f.h = (now[1] - start[1]).abs();
                    }
                    DrawKind::Ellipse => {
                        f.c = start;
                        f.rx = (now[0] - start[0]).abs();
                        f.ry = (now[1] - start[1]).abs();
                    }
                    DrawKind::Star => {
                        f.c = start;
                        f.r = radius;
                        f.inner = radius * 0.45;
                    }
                    DrawKind::Arc => {
                        f.c = start;
                        f.r = radius;
                        f.start = (now[1] - start[1]).atan2(now[0] - start[0]).to_degrees();
                    }
                    DrawKind::Text => {}
                    _ => {
                        f.c = start;
                        f.r = radius;
                    }
                }
            }
            if response.drag_stopped() {
                self.view2d.drag = Drag::None;
                let valid = match &self.left {
                    LeftForm::Draw(f) => match f.kind {
                        DrawKind::Rect => f.w > 0.0 && f.h > 0.0,
                        DrawKind::Ellipse => f.rx > 0.0 && f.ry > 0.0,
                        DrawKind::Text => false,
                        _ => f.r > 0.0,
                    },
                    _ => false,
                };
                if valid {
                    self.apply_draw();
                }
            }
        }
    }

    fn handle_zoom_box(&mut self, response: &egui::Response, pointer: Option<Pos2>, press: Option<Pos2>, rect: Rect) {
        if let Some(p) = press {
            self.view2d.drag = Drag::Zoom(p);
        }
        if response.drag_stopped() {
            if let (Drag::Zoom(start), Some(p)) = (&self.view2d.drag, pointer) {
                let bounds = Rect::from_two_pos(*start, p);
                if bounds.width() > 4.0 && bounds.height() > 4.0 {
                    let factor = (rect.width() / bounds.width()).min(rect.height() / bounds.height());
                    let world = self.to_world(bounds.center());
                    self.view2d.scale = (self.view2d.scale * factor).clamp(self.least_scale(), 100_000.0);
                    let now = self.to_screen(world);
                    self.view2d.origin += rect.center() - now;
                    self.view2d.auto_fit = false;
                }
            }
            self.view2d.drag = Drag::None;
            self.tool = Tool2::Select;
        }
    }

    /// The anchor or handle of a selected curve under `p`: (shape, anchor, part).
    fn curve_part_at(&self, p: Pos2) -> Option<(u64, usize, u8)> {
        let mut best: Option<(f32, u64, usize, u8)> = None;
        for v in self.chosen_vectors() {
            let Prim::Bezier { anchors, .. } = &v.prim else { continue };
            for (k, a) in anchors.iter().enumerate() {
                for (part, q) in [(0u8, a.at), (1, a.back), (2, a.on)] {
                    if part > 0 && q == a.at {
                        continue;
                    }
                    let d = (self.to_screen(q) - p).length();
                    // Anchors win a tie with their own handles.
                    let d = if part == 0 { d - 0.5 } else { d };
                    if d < 8.0 && best.is_none_or(|b| d < b.0) {
                        best = Some((d, v.id, k, part));
                    }
                }
            }
        }
        best.map(|(_, id, k, part)| (id, k, part))
    }

    /// Picks a curve point: alone, or with Shift added to those picked (or taken out). A point
    /// already picked stays with the others, so they can be dragged together.
    fn pick_node(&mut self, id: u64, anchor: usize, shift: bool) {
        let at = self.picked_nodes.iter().position(|n| *n == (id, anchor));
        match (shift, at) {
            (true, Some(i)) => {
                self.picked_nodes.remove(i);
            }
            (true, None) => self.picked_nodes.push((id, anchor)),
            (false, None) => self.picked_nodes = vec![(id, anchor)],
            (false, Some(_)) => {}
        }
    }

    fn handle_nodes(&mut self, response: &egui::Response, pointer: Option<Pos2>, press: Option<Pos2>) {
        // A double click on a curve's anchor makes it smooth, or a corner again; on the line, adds a point.
        if response.double_clicked() {
            let on_part = pointer.and_then(|p| self.curve_part_at(p));
            if on_part.is_none() {
                if let Some(p) = pointer {
                    let reach = (8.0 / self.view2d.scale) as f64;
                    if self.add_node_at(self.to_world(p), reach) {
                        return;
                    }
                }
            }
            if let Some((id, k, 0)) = on_part {
                self.checkpoint();
                if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == id) {
                    if let Prim::Bezier { anchors, closed } = &mut v.prim {
                        crate::bezier::toggle_smooth(anchors, *closed, k);
                        crate::bezier::refresh_smart(anchors, *closed);
                    }
                    v.paths = v.prim.paths();
                }
                return;
            }
        }
        if response.clicked() {
            if let Some((id, anchor, part)) = pointer.and_then(|p| self.curve_part_at(p)) {
                if part == 0 {
                    let shift = response.ctx.input(|i| i.modifiers.shift);
                    self.pick_node(id, anchor, shift);
                }
                return;
            }
            let hit = pointer.and_then(|p| self.pick(p));
            // Shift adds a shape to those being edited, so its points can be picked with theirs.
            if response.ctx.input(|i| i.modifiers.shift) {
                if let Some(id) = hit.filter(|id| !self.selected.contains(id)) {
                    self.selected.push(id);
                }
                return;
            }
            self.selected = hit.into_iter().collect();
            self.picked_nodes.clear();
            return;
        }
        if let Some(p) = press {
            if let Some((id, anchor, part)) = self.curve_part_at(p) {
                // Pressing on a point picks it (Shift adds it to those picked, or takes it out).
                if part == 0 {
                    let shift = response.ctx.input(|i| i.modifiers.shift);
                    self.pick_node(id, anchor, shift);
                }
                self.checkpoint();
                self.view2d.drag = Drag::Handle { id, anchor, part };
            }
        }
        if let (Drag::Handle { id, anchor, part }, Some(p)) = (&self.view2d.drag, pointer) {
            let (id, k, part) = (*id, *anchor, *part);
            let world = self.snapped(self.to_world(p));
            // Alt breaks a smooth anchor's handles apart.
            let alt = response.ctx.input(|i| i.modifiers.alt);
            // The other points picked on the same curve move along with the one held.
            let along: Vec<usize> = if part == 0 && self.picked_nodes.contains(&(id, k)) {
                self.picked_nodes.iter().filter(|n| n.0 == id && n.1 != k).map(|n| n.1).collect()
            } else {
                Vec::new()
            };
            if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == id) {
                if let Prim::Bezier { anchors, closed } = &mut v.prim {
                    if let Some(a) = anchors.get_mut(k) {
                        let d = [world[0] - a.at[0], world[1] - a.at[1]];
                        crate::bezier::drag(a, part, world, alt);
                        for j in along {
                            if let Some(b) = anchors.get_mut(j) {
                                let to = [b.at[0] + d[0], b.at[1] + d[1]];
                                crate::bezier::drag(b, 0, to, false);
                            }
                        }
                    }
                    crate::bezier::refresh_smart(anchors, *closed);
                }
                v.paths = v.prim.paths();
            }
            if response.drag_stopped() {
                self.view2d.drag = Drag::None;
            }
            return;
        }
        // A box drawn from an empty place picks the curve points inside it (Shift adds to them).
        if let Drag::NodeBox(start) = self.view2d.drag {
            if response.drag_stopped() {
                if let Some(end) = pointer {
                    let shift = response.ctx.input(|i| i.modifiers.shift);
                    self.pick_nodes_in(Rect::from_two_pos(start, end), shift);
                }
                self.view2d.drag = Drag::None;
            }
            return;
        }
        // A stretch of line dragged whole; Alt bends it, Shift keeps it going straight across or up.
        if let (Drag::Stretch { stretch, start, from }, Some(p)) = (self.view2d.drag.clone(), pointer) {
            let keys = response.ctx.input(|i| i.modifiers);
            let now = self.to_world(p);
            let mut d = [now[0] - start[0], now[1] - start[1]];
            if keys.shift {
                d[if d[0].abs() > d[1].abs() { 1 } else { 0 }] = 0.0;
            }
            self.drag_stretch(stretch, &from, d, keys.alt);
            if response.drag_stopped() {
                self.view2d.drag = Drag::None;
            }
            return;
        }
        let point_near = |app: &App, p: Pos2| {
            app.chosen_vectors()
                .filter(|v| !matches!(v.prim, Prim::Bezier { .. }))
                .any(|v| v.paths.iter().flat_map(|q| &q.pts).any(|q| (app.to_screen(*q) - p).length() < 8.0))
        };
        if let Some((p, stretch)) = press.filter(|p| !point_near(self, *p)).and_then(|p| Some((p, self.stretch_under(p)?))) {
            let from = self.chosen_vectors().find(|v| v.id == stretch.id).map(|v| (v.prim.clone(), v.paths.clone()));
            if let Some(from) = from {
                self.checkpoint();
                self.view2d.drag = Drag::Stretch { stretch, start: self.to_world(p), from: Box::new(from) };
                return;
            }
        }
        if response.hover_pos().is_some_and(|p| self.curve_part_at(p).is_none() && !point_near(self, p) && self.stretch_under(p).is_some())
        {
            response.ctx.set_cursor_icon(egui::CursorIcon::Move);
        }
        if let Some(p) = press {
            let on_shape = self.chosen_vectors().any(|v| matches!(v.prim, Prim::Bezier { .. }))
                && self.chosen_vectors().all(|v| matches!(v.prim, Prim::Bezier { .. }));
            if on_shape {
                self.view2d.drag = Drag::NodeBox(p);
                return;
            }
        }
        if let Some(p) = press {
            let mut best: Option<(f32, u64, usize, usize)> = None;
            // Curves are edited by their anchors and handles, not the points drawn along them.
            for v in self.chosen_vectors().filter(|v| !matches!(v.prim, Prim::Bezier { .. })) {
                for (pi, path) in v.paths.iter().enumerate() {
                    for (ni, n) in path.pts.iter().enumerate() {
                        let d = (self.to_screen(*n) - p).length();
                        if d < 8.0 && best.is_none_or(|b| d < b.0) {
                            best = Some((d, v.id, pi, ni));
                        }
                    }
                }
            }
            if let Some((_, id, path, index)) = best {
                self.checkpoint();
                let start = self.doc.vectors.iter().find(|v| v.id == id).map_or([0.0, 0.0], |v| v.paths[path].pts[index]);
                self.view2d.drag = Drag::Node { id, path, index, start };
            }
        }
        // Values typed while dragging a point place it.
        if self.typed_value(&response.ctx) {
            return;
        }
        if let (Drag::Node { id, path, index, .. }, Some(p)) = (&self.view2d.drag, pointer) {
            let (id, path, index) = (*id, *path, *index);
            let world = self.snapped(self.to_world(p));
            if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == id) {
                v.paths[path].pts[index] = world;
                v.prim = Prim::Free;
            }
            if response.drag_stopped() {
                self.view2d.drag = Drag::None;
            }
        }
    }

    fn handle_select(&mut self, response: &egui::Response, pointer: Option<Pos2>, press: Option<Pos2>, shift: bool) {
        if let Some(p) = response.hover_pos() {
            use egui::CursorIcon::{ResizeHorizontal, ResizeNeSw, ResizeNwSe, ResizeVertical};
            // By the way the handle goes: across, up to the right, up, up to the left.
            let icons = [ResizeHorizontal, ResizeNeSw, ResizeVertical, ResizeNwSe];
            if let Some(h) = self.handle_points().iter().find(|h| (self.to_screen(h.place) + h.out - p).length() < 7.0) {
                let way = (-h.out.y).atan2(h.out.x).to_degrees().rem_euclid(180.0);
                response.ctx.set_cursor_icon(icons[(way / 45.0).round() as usize % 4]);
            } else if self.rotate_handles().iter().any(|h| (*h - p).length() < 7.0) {
                response.ctx.set_cursor_icon(egui::CursorIcon::Alias);
            } else if !self.rotate_handles().is_empty() && self.rotation_centre().is_some_and(|c| (self.to_screen(c) - p).length() < 7.0) {
                response.ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            } else if let Some((_, gap)) = self.text_gap_under(p) {
                // Between letters or lines of the chosen text: a click there moves them.
                self.status = crate::i18n::tr("Click: closer. Shift: apart. Ctrl: a bigger step. Alt: all the letters of the line.").into();
                response.ctx.set_cursor_icon(if matches!(gap, crate::fonts::TextGap::Letter(_)) {
                    ResizeHorizontal
                } else {
                    ResizeVertical
                });
            }
        }
        // A double click on a text on a curve opens its settings.
        if response.double_clicked() && !shift {
            let hit = pointer.and_then(|p| self.pick(p));
            if let Some(id) = hit.filter(|id| self.doc.vectors.iter().any(|v| v.id == *id && v.on_curve.is_some())) {
                self.open_curve_text(id);
                return;
            }
        }
        // A double click takes in the whole of a piece, without choosing it from the buttons.
        if response.double_clicked() && !shift && !self.adjust_piece {
            let hit = pointer.and_then(|p| self.pick(p)).filter(|id| self.doc.vectors.iter().any(|v| v.id == *id && v.piece.is_some()));
            if let Some(id) = hit {
                self.selected = vec![id];
                self.select_piece();
                self.handles_on = None;
                return;
            }
        }
        if response.clicked() {
            if let Some((id, gap)) = pointer.and_then(|p| self.text_gap_under(p)) {
                let keys = response.ctx.input(|i| i.modifiers);
                self.move_text_gap(id, gap, shift, keys.command, keys.alt);
                return;
            }
            let hit = pointer.and_then(|p| self.pick(p));
            match (hit, shift) {
                (Some(id), true) => {
                    self.handles_on = None;
                    if let Some(i) = self.selected.iter().position(|s| *s == id) {
                        self.selected.remove(i);
                    } else {
                        self.selected.push(id);
                    }
                }
                // A click on what's already selected changes between just moving it and resizing it.
                (Some(id), false) if self.selected.contains(&id) => {
                    let shown = self.handles_on.as_deref() == Some(self.selected.as_slice());
                    self.handles_on = (!shown).then(|| self.selected.clone());
                    if !self.keep_rotate_centre {
                        self.set_rotation_centre(None);
                    }
                }
                (Some(id), false) => {
                    self.handles_on = None;
                    self.selected = vec![id];
                }
                (None, false) => {
                    self.handles_on = None;
                    self.selected.clear();
                }
                (None, true) => {}
            }
            return;
        }
        if let Some(p) = press {
            // The handle's own place, not its place on screen turned back: the screen rounds it, and a side
            // handle a hair off its anchor would be taken for a corner and stretch the shape a million times.
            let handle = self.handle_points().into_iter().enumerate().find(|(_, h)| (self.to_screen(h.place) + h.out - p).length() < 7.0);
            if let Some((index, BoxHandle { start, anchor, out, .. })) = handle {
                self.checkpoint();
                let orig = self.chosen_vectors().map(|v| (v.id, v.paths.clone())).collect();
                let (middle, angle) = self.turned_box().map_or((anchor, 0.0), |b| (b.middle(), b.angle));
                // The first four handles are the corners.
                self.view2d.drag = Drag::Scale { anchor, middle, start, corner: index < 4, out, angle, orig };
            } else if let (Some(centre), true) = (self.rotation_centre(), self.rotate_handles().iter().any(|h| (*h - p).length() < 7.0)) {
                self.checkpoint();
                let moving = self.moving_ids();
                let orig = self.doc.vectors.iter().filter(|v| moving.contains(&v.id)).map(|v| (v.id, v.paths.clone())).collect();
                self.view2d.drag = Drag::Rotate { centre, start: self.to_world(p), so_far: 0.0, orig };
            } else if !self.rotate_handles().is_empty() && self.rotation_centre().is_some_and(|c| (self.to_screen(c) - p).length() < 7.0) {
                self.view2d.drag = Drag::RotateCentre;
            } else {
                // Dragging from inside a shape that isn't selected draws a box, so the shapes
                // within a panel can be selected without moving the panel.
                let hit = self.pick_edge(p).or_else(|| self.pick(p).filter(|id| self.selected.contains(id)));
                match hit {
                    // A shape not selected yet is only selected by the first press, even if the
                    // pointer then moves: it takes a second press to move it, so a shape isn't
                    // moved by mistake while choosing it (seen by the person).
                    Some(id) if !self.selected.contains(&id) => {
                        self.handles_on = None;
                        self.selected = vec![id];
                        self.view2d.drag = Drag::None;
                    }
                    // Selected but without its handles (the first mode): no move either. The
                    // inside of the selection is offered to drag only with the select
                    // tool's handles on.
                    Some(_) if self.handles_on.as_deref() != Some(self.selected.as_slice()) => {
                        self.view2d.drag = Drag::None;
                    }
                    Some(_) => {
                        self.checkpoint();
                        // Where it was grabbed, as it is: the selection's own points do the catching.
                        let at = self.to_world(p);
                        self.view2d.drag = Drag::Move { last: at, start: at };
                    }
                    None => self.view2d.drag = Drag::Box(p),
                }
            }
        }
        if self.typed_value(&response.ctx) {
            return;
        }
        let Some(p) = pointer else { return };
        match self.view2d.drag.clone() {
            Drag::Move { last, start } => {
                let raw = self.to_world(p);
                let wanted = [raw[0] - start[0], raw[1] - start[1]];
                let applied = [last[0] - start[0], last[1] - start[1]];
                let (delta, caught) = self.move_snapped_saying(wanted, applied);
                if let Some(said) = caught {
                    self.status = said;
                }
                self.translate_selected(delta[0] - applied[0], delta[1] - applied[1]);
                self.view2d.drag = Drag::Move { last: [start[0] + delta[0], start[1] + delta[1]], start };
            }
            Drag::Scale { anchor, middle, start, corner, out, angle, orig } => {
                let alt = response.ctx.input(|i| i.modifiers.alt);
                // With Shift it grows from its middle.
                let anchor = if shift { middle } else { anchor };
                let now = spun(self.snapped(self.to_world(p - out)), -angle);
                let now = if corner && !alt { keep_proportions(start, now, anchor) } else { now };
                // Each way stretches by how far the handle has gone from what stays put; a handle level with it
                // (exactly: both are the drawing's own numbers) leaves that way alone.
                let ratio = |n: f64, s: f64, a: f64| if s == a { 1.0 } else { (n - a) / (s - a) };
                let (sx, sy) = (ratio(now[0], start[0], anchor[0]), ratio(now[1], start[1], anchor[1]));
                self.stretch_from(&orig, anchor, [sx, sy], angle);
            }
            Drag::Rotate { centre, start, so_far, orig } => {
                let alt = response.ctx.input(|i| i.modifiers.alt);
                let now = self.to_world(p);
                let degrees = turned_degrees(centre, start, now, alt);
                self.turn_from(&orig, centre, degrees, so_far);
                self.view2d.drag = Drag::Rotate { centre, start, so_far: degrees, orig };
                self.status = tf!("Turned {:.1} degrees", degrees);
            }
            Drag::RotateCentre => {
                let at = self.snapped(self.to_world(p));
                self.set_rotation_centre(Some(at));
            }
            _ => {}
        }
        if response.drag_stopped() {
            if let Drag::Box(start) = self.view2d.drag {
                self.handles_on = None;
                let ids = self.box_picks(self.to_world(start), self.to_world(p), box_touches(start, p));
                if !shift {
                    self.selected.clear();
                }
                for id in ids {
                    if !self.selected.contains(&id) {
                        self.selected.push(id);
                    }
                }
            }
            self.view2d.drag = Drag::None;
        }
    }

    fn paint_sheet(&mut self, ui: &egui::Ui, rect: Rect) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::WORKSPACE());
        let (w, h) = (self.doc.job.width, self.doc.job.height);
        let sheet = Rect::from_two_pos(self.to_screen([0.0, 0.0]), self.to_screen([w, h]));
        // Faint lines through the origin, as in the pictures.
        let axis = Stroke::new(1.0, theme::CARD());
        let zero = self.to_screen([0.0, 0.0]);
        painter.line_segment([pos2(rect.left(), zero.y), pos2(rect.right(), zero.y)], axis);
        painter.line_segment([pos2(zero.x, rect.top()), pos2(zero.x, rect.bottom())], axis);
        // The other sheets, greyed beside it.
        let hovered = ui.ctx().pointer_hover_pos().filter(|p| rect.contains(*p)).and_then(|p| self.sheet_at(p));
        self.paint_other_sheets(&painter, hovered);
        // The sheet lies on the bench.
        painter.rect_filled(sheet.translate(vec2(4.0, 5.0)).expand(1.0), 2.0, Color32::from_rgba_unmultiplied(0, 0, 0, 110));
        painter.rect_filled(sheet, 0.0, theme::SHEET);

        self.paint_bitmaps(ui, &painter);
        if self.view2d.grid {
            self.paint_grid(&painter, rect, sheet);
        }
        if self.shown.model2d {
            if let Some(model) = &self.model {
                self.paint_model_outline(&painter, model);
            }
        }

        // The machine's zero: Burin's own mark, a ring on two short axes, X along and Y up, in the
        // orange of its other zero marks.
        let origin = self.doc.job.origin();
        let datum = self.to_screen(origin);
        let ink = Stroke::new(1.8, crate::theme::ACCENT);
        let halo = Stroke::new(4.0, Color32::from_white_alpha(200));
        for stroke in [halo, ink] {
            painter.line_segment([datum, datum + vec2(14.0, 0.0)], stroke);
            painter.line_segment([datum, datum - vec2(0.0, 14.0)], stroke);
            painter.circle_stroke(datum, 4.5, stroke);
        }
        painter.circle_filled(datum, 1.6, crate::theme::ACCENT);

        if self.shown.toolpaths {
            self.paint_toolpaths_2d(&painter);
        }

        self.paint_drawing(ui, &painter, rect, sheet);
        self.paint_picture_handles(&painter);
    }

    /// The shapes drawn, and everything that goes over them: their handles, what's being drawn or
    /// measured. `sheet` is where the sheet is in the view, `rect`.
    pub(crate) fn paint_drawing(&self, ui: &egui::Ui, painter: &egui::Painter, rect: Rect, sheet: Rect) {
        if self.shown.vectors {
            self.paint_vectors(painter, sheet);
            self.paint_piece_frames(painter);
        }
        self.paint_issues(painter);
        self.paint_constraints(painter);
        self.paint_guides(painter, rect);
        self.paint_zones(painter);
        self.paint_snap(painter);
        self.paint_tool_previews(painter);

        // Handles of the current tool.
        self.paint_corner_handles(painter);
        self.paint_dimension_handles(painter);
        self.paint_nest_parts(painter);
        self.paint_curve_text_handle(painter);
        let draw_open = matches!(self.left, LeftForm::Draw(_));
        if !draw_open && self.tool == Tool2::Select {
            self.paint_selection_handles(ui, painter);
        }
        if self.tool == Tool2::Nodes {
            self.paint_node_handles(painter);
        }

        // What is being drawn right now.
        if let LeftForm::Draw(f) = &self.left {
            self.paint_shape_in_progress(painter, f);
        }
        self.paint_drag_box(ui, painter);
        self.paint_measure(painter);
        self.paint_pencil(painter);
        self.paint_array_preview(painter);
        self.paint_edit_reticle(painter);
        self.paint_curve_fit_preview(painter);
    }

    /// Every visible shape in its own look: chosen ones dashed, the rest by layer colour.
    fn paint_vectors(&self, painter: &egui::Painter, sheet: Rect) {
        let in_selected_piece: std::collections::HashSet<u64> = self.doc.with_their_pieces(&self.selected).into_iter().collect();
        let all_chosen = self.chosen();
        for v in self.visible_vectors() {
            let chosen = all_chosen.has(v.id);
            let piece_mate = !chosen && in_selected_piece.contains(&v.id);
            let colour = self.doc.layers.get(v.layer).map_or([24, 26, 30], |l| l.color);
            // Lines under rules show how settled they are: blue can still move, red disagrees.
            let colour = match (self.rules.conflict, self.rules.defined.get(&v.id)) {
                (true, Some(_)) => [200, 50, 40],
                (_, Some(false)) => [28, 92, 196],
                _ => colour,
            };
            let line = Stroke::new(1.0, Color32::from_rgb(colour[0], colour[1], colour[2]));
            let look = if chosen {
                PathLook::Chosen
            } else if piece_mate {
                PathLook::PieceMate
            } else if v.construction {
                PathLook::Construction
            } else {
                PathLook::Plain
            };
            for p in &v.paths {
                self.paint_vector_path(painter, sheet, p, look, line);
            }
        }
    }

    fn paint_vector_path(&self, painter: &egui::Painter, sheet: Rect, p: &Path, look: PathLook, line: Stroke) {
        let mut pts = self.on_screen(p);
        match look {
            PathLook::Chosen => {
                let dash = Stroke::new(1.2, MAGENTA);
                if p.closed && !pts.is_empty() {
                    pts.push(pts[0]);
                }
                // Too small for dashes to show.
                let reach = Rect::from_points(&pts);
                if reach.width().max(reach.height()) < 12.0 {
                    painter.add(Shape::line(pts, dash));
                    return;
                }
                painter.extend(dashed_within(&pts, dash, 4.0, 3.0, painter.clip_rect()));
            }
            PathLook::PieceMate => {
                if p.closed && !pts.is_empty() {
                    pts.push(pts[0]);
                }
                painter.add(Shape::line(pts, Stroke::new(1.6, theme::PIECE)));
            }
            PathLook::Construction => {
                if p.closed && !pts.is_empty() {
                    pts.push(pts[0]);
                }
                painter.extend(dashed_within(&pts, Stroke::new(1.0, theme::CONSTRUCTION), 9.0, 4.0, painter.clip_rect()));
            }
            PathLook::Plain => {
                // On the sheet a line keeps its layer's colour (the ground is white
                // all round). Off the sheet the ground is the bench's, dark
                // in the dark look: a black or dark blue layer vanished there (a big job
                // of the person's drawn over 17 m). There the line is drawn in its colour
                // made readable on that ground, then again in its own colour within the sheet.
                let reach = pts.iter().fold(Rect::NOTHING, |r, q| r.union(Rect::from_min_max(*q, *q)));
                let shape = |stroke: Stroke| {
                    if p.closed {
                        Shape::closed_line(pts.clone(), stroke)
                    } else {
                        Shape::line(pts.clone(), stroke)
                    }
                };
                if sheet.contains_rect(reach) {
                    painter.add(shape(line));
                } else {
                    painter.add(shape(Stroke::new(1.0, readable_on(line.color, theme::WORKSPACE()))));
                    painter.with_clip_rect(painter.clip_rect().intersect(sheet)).add(shape(line));
                }
            }
        }
    }

    /// A frame around each piece with something selected in it.
    fn paint_piece_frames(&self, painter: &egui::Painter) {
        let mut pieces: Vec<u64> = self.chosen_vectors().filter_map(|v| v.piece).collect();
        pieces.sort_unstable();
        pieces.dedup();
        for piece in pieces {
            let lines = self.doc.vectors.iter().filter(|v| v.piece == Some(piece)).flat_map(|v| v.paths.iter());
            let Some((lo, hi)) = geom::bbox(lines) else { continue };
            let (a, b) = (self.to_screen(lo), self.to_screen(hi));
            let frame = Rect::from_two_pos(a, b).expand(7.0);
            let corners = [frame.left_top(), frame.right_top(), frame.right_bottom(), frame.left_bottom(), frame.left_top()];
            painter.extend(dashed_within(&corners, Stroke::new(1.2, theme::PIECE), 7.0, 4.0, painter.clip_rect()));
            let name = self.doc.piece_name(piece);
            let label = if self.adjust_piece { tf!("{}: adjusting", name) } else { name };
            painter.text(frame.left_top() + vec2(2.0, -3.0), Align2::LEFT_BOTTOM, label, FontId::proportional(12.0), theme::PIECE);
        }
    }

    /// What the vector validator found.
    fn paint_issues(&self, painter: &egui::Painter) {
        for issue in &self.issues {
            let colour = match issue.kind {
                crate::edit::IssueKind::ZeroLength => theme::RAPID,
                crate::edit::IssueKind::Overlap => theme::WARNING,
                crate::edit::IssueKind::Intersection => Color32::from_rgb(30, 120, 220),
            };
            let at = self.to_screen(issue.at);
            painter.rect_stroke(Rect::from_center_size(at, vec2(9.0, 9.0)), 1.0, Stroke::new(1.6, colour), StrokeKind::Inside);
        }
    }

    /// What a tool will make, shown over the shapes before it is applied: an imported relief's
    /// place, the traced outlines, a distortion's corners, the trim stroke.
    fn paint_tool_previews(&self, painter: &egui::Painter) {
        // Where an imported relief will land.
        if let LeftForm::Relief(f) = &self.left {
            let far = [f.at[0] + f.width, f.at[1] + f.width * f.h as f64 / f.w as f64];
            let (lo, hi) = (self.to_screen(f.at), self.to_screen(far));
            let outline = [lo, pos2(hi.x, lo.y), hi, pos2(lo.x, hi.y), lo];
            painter.extend(dashed_within(&outline, Stroke::new(1.5, Color32::from_rgb(30, 80, 200)), 6.0, 4.0, painter.clip_rect()));
        }
        // What Trace Bitmap would make.
        for p in self.pictures.trace_preview.iter() {
            let mut pts: Vec<Pos2> = p.pts.iter().map(|q| self.to_screen(*q)).collect();
            if let Some(first) = pts.first().copied() {
                pts.push(first);
            }
            painter.add(Shape::line(pts, Stroke::new(1.5, Color32::from_rgb(30, 110, 230))));
        }
        // The corners of a distortion.
        if let Some(env) = self.envelope.as_ref().filter(|e| e.has_handles()) {
            let mut outline: Vec<Pos2> = env.corners.iter().map(|c| self.to_screen(*c)).collect();
            outline.push(outline[0]);
            painter.extend(dashed_within(&outline, Stroke::new(1.0, Color32::from_rgb(30, 80, 200)), 5.0, 4.0, painter.clip_rect()));
            for c in &env.corners {
                let r = Rect::from_center_size(self.to_screen(*c), vec2(9.0, 9.0));
                painter.rect_filled(r, 0.0, Color32::from_rgb(30, 80, 200));
                painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
            }
        }
        if let Some(stroke) = &self.trim_stroke {
            painter.add(Shape::line(stroke.trail.clone(), Stroke::new(1.5, theme::PICK)));
        }
    }

    /// The Select tool's frame, resize and turn handles, and the box where a typed value shows.
    fn paint_selection_handles(&self, ui: &egui::Ui, painter: &egui::Painter) {
        // A turned box is drawn, as its handles alone don't tell how far it's turned.
        if let Some(b) = self.handle_box().filter(TurnedBox::is_turned) {
            let mut edge = b.corners().map(|c| self.to_screen(c)).to_vec();
            edge.push(edge[0]);
            painter.extend(Shape::dashed_line(&edge, Stroke::new(1.0, theme::PICK.gamma_multiply(0.6)), 3.0, 4.0));
        }
        for (h, _) in self.handle_rects() {
            let r = Rect::from_center_size(h, vec2(8.0, 8.0));
            painter.rect_filled(r, 0.0, Color32::WHITE);
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, theme::SHEET_INK), StrokeKind::Inside);
        }
        if matches!(self.view2d.drag, Drag::Move { .. } | Drag::Rotate { .. } | Drag::Scale { .. }) {
            if let Some(at) = ui.ctx().pointer_latest_pos() {
                let shown =
                    if self.typed.is_empty() { crate::i18n::tr("Type a value, then Enter").to_string() } else { self.typed.clone() };
                let r = painter.text(at + vec2(16.0, 18.0), egui::Align2::LEFT_TOP, shown, egui::FontId::proportional(12.5), theme::TEXT());
                painter.rect_filled(r.expand(4.0), 4.0, theme::CARD());
                painter.text(
                    at + vec2(16.0, 18.0),
                    egui::Align2::LEFT_TOP,
                    if self.typed.is_empty() { crate::i18n::tr("Type a value, then Enter").to_string() } else { self.typed.clone() },
                    egui::FontId::proportional(12.5),
                    theme::TEXT(),
                );
            }
        }
        let turning = self.rotate_handles();
        for h in &turning {
            painter.circle(*h, 4.5, Color32::WHITE, Stroke::new(1.0, theme::PICK));
        }
        if let (false, Some(c)) = (turning.is_empty(), self.rotation_centre()) {
            let c = self.to_screen(c);
            let line = Stroke::new(1.5, theme::PICK);
            painter.circle_stroke(c, 5.0, line);
            painter.line_segment([c - vec2(8.0, 0.0), c + vec2(8.0, 0.0)], line);
            painter.line_segment([c - vec2(0.0, 8.0), c + vec2(0.0, 8.0)], line);
        }
    }

    /// The Nodes tool: the points of the chosen shapes, a curve's with their handles.
    fn paint_node_handles(&self, painter: &egui::Painter) {
        let blue = Color32::from_rgb(40, 80, 220);
        for v in self.chosen_vectors() {
            if let Prim::Bezier { anchors, .. } = &v.prim {
                // A curve: its anchors, each with its handles on thin lines.
                for a in anchors {
                    let at = self.to_screen(a.at);
                    for h in [a.back, a.on] {
                        if h != a.at {
                            let hs = self.to_screen(h);
                            painter.line_segment([at, hs], Stroke::new(1.0, Color32::from_rgb(120, 130, 150)));
                            painter.circle_filled(hs, 3.5, Color32::WHITE);
                            painter.circle_stroke(hs, 3.5, Stroke::new(1.2, blue));
                        }
                    }
                }
                for (k, a) in anchors.iter().enumerate() {
                    let picked = self.picked_nodes.contains(&(v.id, k));
                    self.paint_anchor(painter, a, picked, blue);
                }
                continue;
            }
            for n in v.paths.iter().flat_map(|p| p.pts.iter()) {
                let r = Rect::from_center_size(self.to_screen(*n), vec2(6.0, 6.0));
                painter.rect_filled(r, CornerRadius::ZERO, blue);
            }
        }
    }

    fn paint_anchor(&self, painter: &egui::Painter, a: &crate::bezier::Anchor, picked: bool, blue: Color32) {
        let at = self.to_screen(a.at);
        // Picked points are drawn hollow and larger, in the accent colour.
        let (size, colour) = if picked { (5.5, theme::ACCENT) } else { (4.0, blue) };
        let ring = Stroke::new(2.0, colour);
        match a.kind() {
            crate::bezier::Kind::Smooth => {
                painter.circle_filled(at, size, if picked { Color32::WHITE } else { colour });
                if picked {
                    painter.circle_stroke(at, size, ring);
                }
            }
            crate::bezier::Kind::Smart => {
                let d = size + 1.0;
                let diamond = vec![at + vec2(0.0, -d), at + vec2(d, 0.0), at + vec2(0.0, d), at + vec2(-d, 0.0)];
                painter.add(Shape::convex_polygon(
                    diamond,
                    if picked { Color32::WHITE } else { colour },
                    if picked { ring } else { Stroke::NONE },
                ));
            }
            crate::bezier::Kind::Sharp => {
                let r = Rect::from_center_size(at, vec2(size * 1.75, size * 1.75));
                painter.rect_filled(r, CornerRadius::ZERO, if picked { Color32::WHITE } else { colour });
                if picked {
                    painter.rect_stroke(r, CornerRadius::ZERO, ring, egui::StrokeKind::Middle);
                }
            }
        }
    }

    /// The shape the Draw form is making: its outline, the points of a line so far, the cursor's place.
    fn paint_shape_in_progress(&self, painter: &egui::Painter, f: &crate::app::DrawForm) {
        let preview = Stroke::new(1.0, Color32::from_rgb(0, 110, 230));
        // A text shows as it will be while its form is open: its font, size and place change it.
        if matches!(self.view2d.drag, Drag::Draw { .. }) || (f.kind == DrawKind::Text && !f.text.trim().is_empty()) {
            if let Some(prim) = f.prim() {
                for p in prim.paths() {
                    let mut pts: Vec<Pos2> = p.pts.iter().map(|q| self.to_screen(*q)).collect();
                    if p.closed && !pts.is_empty() {
                        pts.push(pts[0]);
                    }
                    painter.add(Shape::line(pts, preview));
                }
            }
        }
        if !f.points.is_empty() {
            self.paint_line_so_far(painter, f, preview);
        }
        if let Some(c) = self.view2d.cursor {
            let at = self.to_screen(c) + vec2(14.0, 14.0);
            let zero = self.doc.job.origin();
            let ink = if self.view2d.lens.is_some() { theme::TEXT() } else { Color32::BLACK };
            let text = format!("X:{:.4}\nY:{:.4}", c[0] - zero[0], c[1] - zero[1]);
            painter.text(at, Align2::LEFT_TOP, text, FontId::proportional(12.0), ink);
        }
        self.paint_line_tool(painter);
    }

    /// A polyline or curve's points so far, with where the next click would put one.
    fn paint_line_so_far(&self, painter: &egui::Painter, f: &crate::app::DrawForm, preview: Stroke) {
        let bent = self.bent_line(&f.points).filter(|_| f.kind == DrawKind::Polyline);
        let mut pts: Vec<P> = if f.kind == DrawKind::Curve { geom::smooth_curve(&f.points) } else { f.points.clone() };
        if let Some(c) = self.view2d.cursor.filter(|_| !self.line_tool.pulling) {
            // Where the click would put the next point, its angle said when it is held.
            let (at, held) = self.line_point(c, f.points.last().copied());
            pts.push(at);
            if let Some(a) = held {
                let label = self.to_screen(at) + vec2(14.0, -18.0);
                painter.text(
                    label,
                    Align2::LEFT_BOTTOM,
                    format!("{}°", crate::toolpath::trim(a)),
                    FontId::proportional(12.0),
                    theme::ACCENT,
                );
            }
        }
        // Bent: the same points, the last one the pointer's, with their handles.
        if let Some(mut anchors) = bent {
            anchors.extend(pts.iter().skip(f.points.len()).map(|p| crate::bezier::Anchor::corner(*p)));
            pts = crate::bezier::sample(&anchors, false);
        }
        painter.add(Shape::line(pts.iter().map(|q| self.to_screen(*q)).collect(), preview));
        for q in &f.points {
            painter.circle_filled(self.to_screen(*q), 3.0, Color32::from_rgb(0, 110, 230));
        }
    }

    /// The rubber band of a box drag (node box, selection box, zoom box).
    fn paint_drag_box(&self, ui: &egui::Ui, painter: &egui::Painter) {
        match &self.view2d.drag {
            Drag::NodeBox(start) => {
                if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                    let r = Rect::from_two_pos(*start, p);
                    painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(255, 138, 40, 24));
                    painter.rect_stroke(r, 0.0, Stroke::new(1.0, theme::ACCENT), StrokeKind::Inside);
                }
            }
            Drag::Box(start) => {
                if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                    // Blue and solid takes what is inside; green and dashed also takes what it touches.
                    let r = Rect::from_two_pos(*start, p);
                    if box_touches(*start, p) {
                        let green = Color32::from_rgb(20, 150, 70);
                        painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(20, 150, 70, 28));
                        let outline = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
                        painter.extend(dashed_within(&outline, Stroke::new(1.0, green), 5.0, 4.0, painter.clip_rect()));
                    } else {
                        painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(0, 110, 230, 28));
                        painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_rgb(0, 110, 230)), StrokeKind::Inside);
                    }
                }
            }
            Drag::Zoom(start) => {
                if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                    painter.rect_stroke(Rect::from_two_pos(*start, p), 0.0, Stroke::new(1.0, Color32::BLACK), StrokeKind::Inside);
                }
            }
            _ => {}
        }
    }

    /// What Curve Fit Vectors would make, over the shapes, before it's applied.
    fn paint_curve_fit_preview(&self, painter: &egui::Painter) {
        if let Some((_, paths)) = self.curve_fit.preview.as_ref().filter(|_| self.curve_fit.open) {
            let ink = Stroke::new(1.4, Color32::from_rgb(220, 0, 200));
            for p in paths {
                let mut pts: Vec<Pos2> = p.pts.iter().map(|q| self.to_screen(*q)).collect();
                if p.closed {
                    if let Some(first) = pts.first().copied() {
                        pts.push(first);
                    }
                }
                painter.add(egui::Shape::line(pts, ink));
            }
        }
    }

    /// The tools that act on a line under a click (trim, fillet) show beforehand what they will take:
    /// a reticle caught on the line or corner, and the stretch or corner itself lit.
    fn paint_edit_reticle(&self, painter: &egui::Painter) {
        let LeftForm::Xform(f) = &self.left else { return };
        if f.kind == Xform::WaveTexture {
            if let Some((_, lines)) = &self.wave_preview {
                let ink = Stroke::new(1.0, Color32::from_rgb(40, 130, 210));
                for l in lines {
                    painter.add(egui::Shape::line(l.pts.iter().map(|q| self.to_screen(*q)).collect(), ink));
                }
            }
            return;
        }
        let Some(w) = self.view2d.cursor else { return };
        let reach = (8.0 / self.view2d.scale) as f64;
        let red = Color32::from_rgb(210, 40, 40);
        let reticle = |at: Pos2, ink: Color32| {
            let s = Stroke::new(1.3, ink);
            painter.circle_stroke(at, 6.0, s);
            painter.line_segment([at - vec2(11.0, 0.0), at - vec2(3.0, 0.0)], s);
            painter.line_segment([at + vec2(3.0, 0.0), at + vec2(11.0, 0.0)], s);
            painter.line_segment([at - vec2(0.0, 11.0), at - vec2(0.0, 3.0)], s);
            painter.line_segment([at + vec2(0.0, 3.0), at + vec2(0.0, 11.0)], s);
        };
        match f.kind {
            Xform::Trim => {
                if let Some((stretch, on, crossed)) = self.trim_preview(w, reach) {
                    let pts: Vec<Pos2> = stretch.iter().map(|q| self.to_screen(*q)).collect();
                    let ink = if crossed { red } else { red.gamma_multiply(0.45) };
                    painter.add(egui::Shape::line(pts, Stroke::new(3.0, ink)));
                    reticle(self.to_screen(on), red);
                }
            }
            Xform::Fillet => {
                if let Some((corner, arc)) = self.fillet_preview(w, reach, f.distance, f.fillet) {
                    if let Some(arc) = arc {
                        let pts: Vec<Pos2> = arc.iter().map(|q| self.to_screen(*q)).collect();
                        painter.add(egui::Shape::line(pts, Stroke::new(2.5, crate::theme::ACCENT)));
                    }
                    reticle(self.to_screen(corner), crate::theme::ACCENT);
                }
            }
            _ => {}
        }
    }

    /// Fine and bold grid lines across the whole view, tuned to read on the sheet and around it.
    fn paint_grid(&self, painter: &egui::Painter, rect: Rect, sheet: Rect) {
        let (fine, _) = self.grid_drawn_steps();
        let (lo, hi) = (self.to_world(rect.left_bottom()), self.to_world(rect.right_top()));
        // The grid counts from the X/Y zero, like the rulers.
        let zero = self.doc.job.origin();
        let on_sheet = painter.with_clip_rect(sheet.intersect(rect));
        let colours = |bold: bool, paper: bool| match (bold, paper) {
            (false, true) => theme::GRID_FINE,
            (true, true) => theme::GRID_BOLD,
            (false, false) => theme::GRID_FINE_DARK(),
            (true, false) => theme::GRID_BOLD_DARK(),
        };
        for paper in [false, true] {
            let target = if paper { &on_sheet } else { painter };
            for bold in [false, true] {
                let stroke = Stroke::new(1.0, colours(bold, paper));
                let mut i = ((lo[0] - zero[0]) / fine).floor() as i64;
                while zero[0] + i as f64 * fine <= hi[0] {
                    if (i.rem_euclid(5) == 0) == bold {
                        let x = self.to_screen([zero[0] + i as f64 * fine, 0.0]).x.round() + 0.5;
                        target.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], stroke);
                    }
                    i += 1;
                }
                let mut j = ((lo[1] - zero[1]) / fine).floor() as i64;
                while zero[1] + j as f64 * fine <= hi[1] {
                    if (j.rem_euclid(5) == 0) == bold {
                        let y = self.to_screen([0.0, zero[1] + j as f64 * fine]).y.round() + 0.5;
                        target.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], stroke);
                    }
                    j += 1;
                }
            }
        }
    }

    /// Each visible path as a thin line, with arrows for its direction and a mark where it starts.
    /// Putting tabs on the toolpath form's shapes by hand: a click on a shape puts a tab there, or takes off the tab
    /// nearest the click when one is close enough; a tab pressed and moved slides
    /// along its shape, to the place on it nearest the pointer. A press counts as a click when it
    /// moves no more than 4 pixels, as egui tells clicks from drags.
    fn place_tabs(&mut self, response: &egui::Response, press: Option<Pos2>, pointer: Option<Pos2>) {
        let reach = (TAB_PICK_PIXELS / self.view2d.scale) as f64;
        let (press, pointer) = (press.map(|p| self.to_world(p)), pointer.map(|p| self.to_world(p)));
        let drag = std::mem::take(&mut self.view2d.drag);
        let crate::app::RightMode::Op { op, .. } = &mut self.right else {
            self.view2d.drag = drag;
            return;
        };
        let nearest_tab = |spots: &[P], at: P| {
            spots
                .iter()
                .enumerate()
                .map(|(i, s)| (i, (s[0] - at[0]).hypot(s[1] - at[1])))
                .filter(|(_, d)| *d <= reach)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        };
        if let Some(at) = press {
            if let Some(i) = nearest_tab(&op.tab_spots, at) {
                self.view2d.drag = Drag::Tab(i);
            }
            return;
        }
        if let Drag::Tab(i) = drag {
            if let Some(at) = pointer {
                if let (Some((q, _)), Some(spot)) = (crate::toolpath::nearest_on_paths(&op.paths, at), op.tab_spots.get_mut(i)) {
                    *spot = q;
                }
            }
            if !response.drag_stopped() {
                self.view2d.drag = Drag::Tab(i);
            }
            return;
        }
        self.view2d.drag = drag;
        if response.clicked() {
            let Some(at) = pointer else { return };
            if let Some(i) = nearest_tab(&op.tab_spots, at) {
                op.tab_spots.remove(i);
            } else if let Some((q, d)) = crate::toolpath::nearest_on_paths(&op.paths, at) {
                if d <= reach {
                    op.tab_spots.push(q);
                }
            }
        }
    }

    /// The tabs put on the drawing, as small bars across the shape where each one stands, its
    /// length along the shape there.
    fn paint_tabs(&self, painter: &egui::Painter, op: &crate::toolpath::Op, view: Rect) {
        let half = (op.tab_length / 2.0) as f32 * self.view2d.scale;
        for spot in &op.tab_spots {
            let c = self.to_screen(*spot);
            if !view.contains(c) {
                continue;
            }
            let along = op
                .paths
                .iter()
                .filter_map(|path| tab_direction(path, *spot))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map_or(vec2(1.0, 0.0), |d| vec2(d.1[0] as f32, -d.1[1] as f32));
            let across = vec2(-along.y, along.x);
            let size = half.max(3.0);
            let corners = [
                c - along * size - across * 3.0,
                c + along * size - across * 3.0,
                c + along * size + across * 3.0,
                c - along * size + across * 3.0,
            ];
            painter.add(egui::Shape::convex_polygon(corners.to_vec(), TAB_FILL, Stroke::new(1.0, theme::SHEET_INK)));
        }
    }

    fn paint_toolpaths_2d(&self, painter: &egui::Painter) {
        const SPACING: f32 = 72.0;
        let line = Stroke::new(1.0, Color32::from_rgb(196, 96, 96));
        let arrow = Stroke::new(1.0, theme::SHEET_INK);
        let view = painter.clip_rect().expand(12.0);
        // Filled: each cut as wide as its tool, to see what will be taken away.
        if self.shown.solid_previews {
            for tp in self.doc.toolpaths.iter().filter(|t| t.visible && self.doc.toolpath_on_side(t)) {
                let width = (tp.op.tool.dia as f32 * self.view2d.scale).max(1.0);
                let fill = Color32::from_rgba_unmultiplied(196, 96, 96, 70);
                let mut run: Vec<Pos2> = Vec::new();
                for m in crate::toolpath::working_moves(&tp.moves) {
                    let q = self.to_screen([m.p[0], m.p[1]]);
                    if m.rapid {
                        if run.len() >= 2 {
                            painter.add(egui::Shape::line(std::mem::take(&mut run), Stroke::new(width, fill)));
                        }
                        run.clear();
                    }
                    if run.last().is_none_or(|l| (*l - q).length() >= MOST_UNSEEN_PIXELS) {
                        run.push(q);
                    }
                }
                if run.len() >= 2 {
                    painter.add(egui::Shape::line(run, Stroke::new(width, fill)));
                }
            }
        }
        // The tabs of the toolpath being set up, while they are put by hand.
        if let crate::app::RightMode::Op { op, .. } = &self.right {
            if op.tabs && self.tp_list.placing_tabs {
                self.paint_tabs(painter, op, view);
            }
            // A moulding being set up: the strip each rail carves, and its profile picked out.
            if op.kind == crate::toolpath::OpKind::Moulding {
                let mut shaped = (**op).clone();
                shaped.paths = self.op_paths(op);
                let edge = egui::Stroke::new(1.2, crate::theme::HUE_AMBER());
                for band in crate::toolpath::moulding_band(&shaped) {
                    for side in band {
                        let pts: Vec<Pos2> = side.iter().map(|q| self.to_screen(*q)).collect();
                        painter.add(egui::Shape::dashed_line(&pts, edge, 6.0, 4.0));
                    }
                }
                if let Some((profile, _)) = crate::toolpath::moulding_parts(&shaped) {
                    let mut pts: Vec<Pos2> = profile.pts.iter().map(|q| self.to_screen(*q)).collect();
                    if profile.closed {
                        pts.extend(pts.first().copied());
                    }
                    painter.add(egui::Shape::line(pts, egui::Stroke::new(2.5, crate::theme::HUE_AMBER())));
                }
            }
        }
        for tp in self.doc.toolpaths.iter().filter(|t| t.visible && self.doc.toolpath_on_side(t)) {
            let mut drawn = std::collections::HashSet::new();
            let mut line_points: Vec<Pos2> = Vec::new();
            let mut at_screen: Option<Pos2> = None;
            let mut run = SPACING / 2.0;
            let flush = |points: &mut Vec<Pos2>| {
                if points.len() >= 2 {
                    painter.add(egui::Shape::line(std::mem::take(points), line));
                } else {
                    points.clear();
                }
            };
            for m in crate::toolpath::working_moves(&tp.moves) {
                let q = self.to_screen([m.p[0], m.p[1]]);
                if m.rapid {
                    flush(&mut line_points);
                    run = SPACING / 2.0;
                    at_screen = Some(q);
                    continue;
                }
                let Some(p) = at_screen else {
                    at_screen = Some(q);
                    continue;
                };
                // What can't be seen isn't drawn: moves too small to show, and those off the screen.
                let d = q - p;
                let len = d.length();
                if len < MOST_UNSEEN_PIXELS {
                    continue;
                }
                at_screen = Some(q);
                if off_to_one_side(p, q, view) {
                    flush(&mut line_points);
                    continue;
                }
                if line_points.is_empty() {
                    line_points.push(p);
                }
                line_points.push(q);
                let dir = d / len;
                let side = vec2(-dir.y, dir.x);
                let mut along = run;
                while along <= len {
                    let at = p + dir * along;
                    // Passes stacked at the same place share their arrows.
                    if drawn.insert(((at.x / (SPACING * 0.6)) as i32, (at.y / (SPACING * 0.6)) as i32)) {
                        painter.line_segment([at - dir * 5.0 + side * 3.5, at], arrow);
                        painter.line_segment([at - dir * 5.0 - side * 3.5, at], arrow);
                    }
                    along += SPACING;
                }
                run = along - len;
            }
            flush(&mut line_points);
            if tp.op.tabs {
                self.paint_tabs(painter, &tp.op, view);
            }
            if let Some(i) = tp.moves.iter().position(|m| !m.rapid) {
                let start = tp.moves[i.saturating_sub(1)].p;
                let r = Rect::from_center_size(self.to_screen([start[0], start[1]]), vec2(8.0, 8.0));
                painter.rect_filled(r, 0.0, Color32::from_rgb(46, 160, 72));
                painter.rect_stroke(r, 0.0, Stroke::new(1.0, theme::SHEET_INK), StrokeKind::Inside);
            }
        }
    }

    fn paint_model_outline(&self, painter: &egui::Painter, _model: &crate::relief::Grid) {
        let line = Stroke::new(1.0, Color32::from_rgb(120, 160, 110));
        for c in self.doc.components.iter().filter(|c| self.doc.is_in_model(c)) {
            for p in &c.paths {
                let mut pts: Vec<Pos2> = p.pts.iter().map(|q| self.to_screen(*q)).collect();
                if p.closed && !pts.is_empty() {
                    pts.push(pts[0]);
                }
                painter.add(Shape::line(pts, line));
            }
        }
    }

    fn paint_rulers(&self, ui: &egui::Ui, full: Rect, sheet: Rect) {
        let painter = ui.painter_at(full);
        // On the bottom side of a two-sided job the rulers turn orange.
        let bottom = self.doc.job.two_sided && self.doc.active_face == 1;
        let bg = if bottom { theme::BOTTOM_RULER } else { theme::CHROME() };
        let top = Rect::from_min_max(pos2(sheet.left(), full.top()), pos2(sheet.right(), sheet.top()));
        let left = Rect::from_min_max(pos2(full.left(), sheet.top()), pos2(sheet.left(), sheet.bottom()));
        painter.rect_filled(top, 0.0, bg);
        painter.rect_filled(left, 0.0, bg);
        let corner = Rect::from_min_max(full.min, sheet.min);
        painter.rect_filled(corner, 0.0, theme::CHROME());
        painter.rect_stroke(corner.shrink(4.0), 0.0, Stroke::new(1.0, theme::LINE()), StrokeKind::Inside);
        let edge = Stroke::new(1.0, theme::LINE());
        painter.line_segment([top.left_bottom(), top.right_bottom()], edge);
        painter.line_segment([left.right_top(), left.right_bottom()], edge);

        let major = nice_step(170.0 / self.view2d.scale as f64);
        let minor = major / 16.0;
        let tick = Stroke::new(1.0, if bottom { theme::SHEET_INK } else { theme::FAINT() });
        let font = FontId::proportional(12.0);
        let text_c = if bottom { theme::SHEET_INK } else { theme::MUTED() };
        let tick_len = |i: i64| -> f32 {
            if i % 16 == 0 {
                10.0
            } else if i % 8 == 0 {
                8.0
            } else if i % 4 == 0 {
                6.0
            } else if i % 2 == 0 {
                4.0
            } else {
                2.5
            }
        };

        // The numbers count from the job's origin.
        let zero = self.doc.job.origin();
        let (x0, x1) = (self.to_world(top.left_bottom())[0] - zero[0], self.to_world(top.right_bottom())[0] - zero[0]);
        let mut i = (x0 / minor).floor() as i64;
        while i as f64 * minor <= x1 {
            let x = i as f64 * minor;
            let sx = self.to_screen([x + zero[0], 0.0]).x;
            if self.view2d.scale as f64 * minor >= 3.0 || i % 16 == 0 {
                painter.line_segment([pos2(sx, top.bottom() - tick_len(i)), pos2(sx, top.bottom())], tick);
            }
            if i % 16 == 0 {
                painter.text(pos2(sx + 2.0, top.top() + 1.0), Align2::LEFT_TOP, format!("{x:.1}"), font.clone(), text_c);
            }
            i += 1;
        }
        let (y0, y1) = (self.to_world(left.right_bottom())[1] - zero[1], self.to_world(left.right_top())[1] - zero[1]);
        let mut i = (y0 / minor).floor() as i64;
        while i as f64 * minor <= y1 {
            let y = i as f64 * minor;
            let sy = self.to_screen([0.0, y + zero[1]]).y;
            if self.view2d.scale as f64 * minor >= 3.0 || i % 16 == 0 {
                painter.line_segment([pos2(left.right() - tick_len(i), sy), pos2(left.right(), sy)], tick);
            }
            if i % 16 == 0 {
                let galley = painter.layout_no_wrap(format!("{y:.1}"), font.clone(), text_c);
                let at = pos2(left.left() + 2.0, sy - 2.0);
                painter.add(egui::epaint::TextShape::new(at, galley, text_c).with_angle(-std::f32::consts::FRAC_PI_2));
            }
            i += 1;
        }
        if let Some(c) = self.view2d.cursor {
            let p = self.to_screen(c);
            let mark = Stroke::new(1.0, theme::ACCENT);
            painter.line_segment([pos2(p.x, top.top()), pos2(p.x, top.bottom())], mark);
            painter.line_segment([pos2(left.left(), p.y), pos2(left.right(), p.y)], mark);
        }
    }

    fn scrollbars(&mut self, ui: &mut egui::Ui, sheet: Rect) {
        let (w, h) = (self.doc.job.width as f32 * self.view2d.scale, self.doc.job.height as f32 * self.view2d.scale);
        // The scrollable range: the sheet plus one view on each side.
        let bar_h = Rect::from_min_max(pos2(sheet.left(), sheet.bottom()), pos2(sheet.right(), sheet.bottom() + SCROLL));
        let total_x = w + 2.0 * sheet.width();
        // A view not yet given its size (the first frame) may have none: the thumbs then stay 30 long.
        let thumb_w = (sheet.width() / total_x * bar_h.width() * 1.6).clamp(30.0, bar_h.width().max(30.0));
        let pos_x = (sheet.left() - self.view2d.origin.x + sheet.width()) / total_x;
        let bar_v = Rect::from_min_max(pos2(sheet.right(), sheet.top()), pos2(sheet.right() + SCROLL, sheet.bottom()));
        let total_y = h + 2.0 * sheet.height();
        let thumb_h = (sheet.height() / total_y * bar_v.height() * 1.6).clamp(30.0, bar_v.height().max(30.0));
        let pos_y = (self.view2d.origin.y - h - sheet.top() + sheet.height()) / total_y;

        let painter = ui.painter();
        let trough = theme::CHROME();
        let thumb_fill = theme::BUTTON();
        let thumb_line = Stroke::NONE;
        for bar in [bar_h, bar_v] {
            painter.rect_filled(bar, 0.0, trough);
        }
        let h_thumb = Rect::from_min_size(
            pos2(bar_h.left() + 16.0 + (bar_h.width() - 32.0 - thumb_w) * pos_x.clamp(0.0, 1.0), bar_h.top() + 1.0),
            vec2(thumb_w, SCROLL - 2.0),
        );
        let v_thumb = Rect::from_min_size(
            pos2(bar_v.left() + 1.0, bar_v.top() + 16.0 + (bar_v.height() - 32.0 - thumb_h) * (1.0 - pos_y.clamp(0.0, 1.0))),
            vec2(SCROLL - 2.0, thumb_h),
        );
        for t in [h_thumb, v_thumb] {
            painter.rect(t, 4.0, thumb_fill, thumb_line, StrokeKind::Inside);
        }
        let arrow = theme::MUTED();
        let tri = |c: Pos2, dir: egui::Vec2| {
            let side = vec2(-dir.y, dir.x);
            Shape::convex_polygon(vec![c + dir * 3.0, c - dir * 2.0 + side * 3.0, c - dir * 2.0 - side * 3.0], arrow, Stroke::NONE)
        };
        let arrows = [
            (Rect::from_min_size(bar_h.left_top(), vec2(16.0, SCROLL)), vec2(-1.0, 0.0)),
            (Rect::from_min_size(bar_h.right_top() - vec2(16.0, 0.0), vec2(16.0, SCROLL)), vec2(1.0, 0.0)),
            (Rect::from_min_size(bar_v.left_top(), vec2(SCROLL, 16.0)), vec2(0.0, -1.0)),
            (Rect::from_min_size(bar_v.left_bottom() - vec2(0.0, 16.0), vec2(SCROLL, 16.0)), vec2(0.0, 1.0)),
        ];
        let mut shift = egui::Vec2::ZERO;
        for (i, (r, dir)) in arrows.iter().enumerate() {
            painter.add(tri(r.center(), *dir));
            if ui.interact(*r, ui.scope_id().with(("arrow", i)), Sense::click()).clicked() {
                shift -= *dir * 40.0;
            }
        }
        let h_resp = ui.interact(bar_h.shrink2(vec2(16.0, 0.0)), ui.scope_id().with("hbar"), Sense::drag());
        if h_resp.dragged() {
            shift.x -= h_resp.drag_delta().x * total_x / (bar_h.width() - 32.0 - thumb_w).max(1.0);
        }
        let v_resp = ui.interact(bar_v.shrink2(vec2(0.0, 16.0)), ui.scope_id().with("vbar"), Sense::drag());
        if v_resp.dragged() {
            shift.y -= v_resp.drag_delta().y * total_y / (bar_v.height() - 32.0 - thumb_h).max(1.0);
        }
        if shift != egui::Vec2::ZERO {
            self.view2d.origin += shift;
            self.view2d.auto_fit = false;
        }
    }
}

/// The next round number (1, 2 or 5 times a power of ten) at or above `v`.
pub fn nice_step(v: f64) -> f64 {
    let p = 10f64.powf(v.max(crate::geom::SAME).log10().floor());
    for m in [1.0, 2.0, 5.0, 10.0] {
        if m * p >= v {
            return m * p;
        }
    }
    10.0 * p
}

/// Moves shorter than this on the screen don't show: they are joined to the next.
pub(crate) const MOST_UNSEEN_PIXELS: f32 = 1.5;

/// Whether a line can't cross the view, both its ends being beyond the same edge.
pub(crate) fn off_to_one_side(p: Pos2, q: Pos2, view: Rect) -> bool {
    (p.x < view.left() && q.x < view.left())
        || (p.x > view.right() && q.x > view.right())
        || (p.y < view.top() && q.y < view.top())
        || (p.y > view.bottom() && q.y > view.bottom())
}

#[cfg(test)]
mod line_tests {
    /// A tab is drawn along the shape it stands on: its direction is the nearest side's.
    #[test]
    fn a_tab_lies_along_its_shape() {
        let square = crate::geom::Path::closed(vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]);
        let (_, d) = super::tab_direction(&square, [10.0, 4.0]).unwrap();
        assert!(d[0].abs() < crate::geom::SAME && (d[1] - 1.0).abs() < crate::geom::SAME, "{d:?}");
        let (_, d) = super::tab_direction(&square, [5.0, 0.1]).unwrap();
        assert!((d[0] - 1.0).abs() < crate::geom::SAME, "{d:?}");
    }

    use super::*;

    #[test]
    fn a_line_is_only_left_out_when_it_cannot_cross_the_view() {
        let view = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0));
        assert!(off_to_one_side(pos2(-5.0, 10.0), pos2(-1.0, 90.0), view));
        assert!(off_to_one_side(pos2(110.0, 10.0), pos2(120.0, 90.0), view));
        assert!(off_to_one_side(pos2(10.0, -5.0), pos2(90.0, -1.0), view));
        assert!(off_to_one_side(pos2(10.0, 105.0), pos2(90.0, 101.0), view));
        assert!(!off_to_one_side(pos2(10.0, 10.0), pos2(20.0, 20.0), view), "inside");
        assert!(!off_to_one_side(pos2(-50.0, 50.0), pos2(150.0, 50.0), view), "right across, with both ends outside");
    }
}

/// What can be typed while dragging: a number, or two separated by a comma.
pub(crate) fn typed_numbers(text: &str) -> Option<Vec<f64>> {
    let values: Option<Vec<f64>> = text.split([',', ';']).map(crate::ui::typed_value).collect();
    values.filter(|v| (1..=2).contains(&v.len()))
}

impl App {
    /// Puts the shapes back as they were, then turns them about `centre`.
    pub(crate) fn turn_from(&mut self, orig: &[(u64, Vec<Path>)], centre: P, degrees: f64, so_far: f64) {
        let (s, k) = degrees.to_radians().sin_cos();
        for (id, paths) in orig {
            if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == *id) {
                v.paths = paths.clone();
                for q in v.paths.iter_mut().flat_map(|q| q.pts.iter_mut()) {
                    let (x, y) = (q[0] - centre[0], q[1] - centre[1]);
                    *q = [centre[0] + x * k - y * s, centre[1] + x * s + y * k];
                }
                v.turn = crate::turnedbox::squared(v.turned() + degrees - so_far);
                v.prim = Prim::Free;
            }
        }
    }

    /// Stretches shapes from how they were, each way of a box turned by `angle`; `anchor` is as if
    /// the box stood straight.
    fn stretch_from(&mut self, orig: &[(u64, Vec<Path>)], anchor: P, by: [f64; 2], angle: f64) {
        let stretched = |p: P| {
            let q = spun(p, -angle);
            spun([anchor[0] + (q[0] - anchor[0]) * by[0], anchor[1] + (q[1] - anchor[1]) * by[1]], angle)
        };
        for (id, paths) in orig {
            if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == *id) {
                v.paths = paths.clone();
                v.carry_turn(&stretched);
                for q in v.paths.iter_mut().flat_map(|q| q.pts.iter_mut()) {
                    *q = stretched(*q);
                }
                v.prim = Prim::Free;
            }
        }
    }

    /// While dragging with the select tool, a value can be typed and Enter makes it exact: a distance along the drag or `x,y` for a move, an angle for a
    /// turn, a percentage for a resize. Escape forgets what was typed. True when Enter finished the drag.
    pub(crate) fn typed_value(&mut self, ctx: &egui::Context) -> bool {
        if !matches!(self.view2d.drag, Drag::Move { .. } | Drag::Rotate { .. } | Drag::Scale { .. } | Drag::Node { .. }) {
            self.typed.clear();
            return false;
        }
        let (text, enter, escape, back) = ctx.input(|i| {
            let text: String = i.events.iter().filter_map(|e| if let egui::Event::Text(t) = e { Some(t.clone()) } else { None }).collect();
            (text, i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape), i.key_pressed(egui::Key::Backspace))
        });
        // Sums too ("8*3" is 24): the signs of arithmetic and brackets come in with the digits.
        self.typed.extend(text.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | ',' | ';' | '+' | '*' | '/' | '(' | ')')));
        if back {
            self.typed.pop();
        }
        if escape {
            self.typed.clear();
        }
        if !enter || self.typed.is_empty() {
            return false;
        }
        let Some(values) = typed_numbers(&self.typed) else {
            self.status = tf!("Can't read {} as a value.", self.typed);
            self.typed.clear();
            return false;
        };
        match self.view2d.drag.clone() {
            Drag::Move { last, start } => {
                let so_far = [last[0] - start[0], last[1] - start[1]];
                let wanted = match values.as_slice() {
                    [x, y] => [*x, *y],
                    [d] => {
                        let len = so_far[0].hypot(so_far[1]);
                        if len > crate::geom::NIL {
                            [so_far[0] / len * d, so_far[1] / len * d]
                        } else {
                            [*d, 0.0]
                        }
                    }
                    _ => so_far,
                };
                self.translate_selected(wanted[0] - so_far[0], wanted[1] - so_far[1]);
                self.status = tf!("Moved {}, {}", crate::toolpath::trim(wanted[0]), crate::toolpath::trim(wanted[1]));
            }
            Drag::Rotate { centre, so_far, orig, .. } => {
                self.turn_from(&orig, centre, values[0], so_far);
                self.status = tf!("Turned {:.1} degrees", values[0]);
            }
            Drag::Node { id, path, index, start } => {
                // One value: that far from where it was, towards the mouse; two: by that much each way.
                let now = self.doc.vectors.iter().find(|v| v.id == id).map_or(start, |v| v.paths[path].pts[index]);
                let wanted = match values.as_slice() {
                    [x, y] => [start[0] + x, start[1] + y],
                    [d] => {
                        let (dx, dy) = (now[0] - start[0], now[1] - start[1]);
                        let len = dx.hypot(dy);
                        if len > crate::geom::NIL {
                            [start[0] + dx / len * d, start[1] + dy / len * d]
                        } else {
                            [start[0] + d, start[1]]
                        }
                    }
                    _ => now,
                };
                if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == id) {
                    v.paths[path].pts[index] = wanted;
                    v.prim = Prim::Free;
                }
                self.status = tf!("Moved the point to {}, {}", crate::toolpath::trim(wanted[0]), crate::toolpath::trim(wanted[1]));
            }
            Drag::Scale { anchor, angle, orig, .. } => {
                let (sx, sy) = match values.as_slice() {
                    [x, y] => (x / 100.0, y / 100.0),
                    [p] => (p / 100.0, p / 100.0),
                    _ => (1.0, 1.0),
                };
                self.stretch_from(&orig, anchor, [sx, sy], angle);
                self.status = tf!("Resized to {}%", crate::toolpath::trim(sx * 100.0));
            }
            _ => {}
        }
        self.typed.clear();
        self.view2d.drag = Drag::None;
        true
    }
}

/// How far each resizing handle sits out from the selection's box on screen, in the order of
/// `handle_points` (the sheet's Y goes up, the screen's down): they are drawn
/// `HANDLE_GAP` pixels out from the box.
const HANDLE_GAP: f32 = 8.0;

/// A handle of the chosen shapes' box.
#[derive(Clone, Copy)]
struct BoxHandle {
    /// Its place and the point that stays put, as if the box stood straight.
    start: P,
    anchor: P,
    /// Its place on the sheet, and how far out from there it's drawn.
    place: P,
    out: Vec2,
}

/// A step on the screen, turned with the box it goes out from.
fn spun_out(out: Vec2, degrees: f64) -> Vec2 {
    let [x, y] = spun([out.x as f64, -out.y as f64], degrees);
    vec2(x as f32, -y as f32)
}

const HANDLE_OUT: [Vec2; 8] = [
    Vec2::new(-HANDLE_GAP, HANDLE_GAP),
    Vec2::new(HANDLE_GAP, HANDLE_GAP),
    Vec2::new(HANDLE_GAP, -HANDLE_GAP),
    Vec2::new(-HANDLE_GAP, -HANDLE_GAP),
    Vec2::new(0.0, HANDLE_GAP),
    Vec2::new(HANDLE_GAP, 0.0),
    Vec2::new(0.0, -HANDLE_GAP),
    Vec2::new(-HANDLE_GAP, 0.0),
];

/// How near a gap between letters a click has to be, in pixels on screen.
const TEXT_GAP_REACH: f32 = 4.0;

/// How near the pointer must be to a tab or a shape to pick it while putting tabs, in pixels.
const TAB_PICK_PIXELS: f32 = 8.0;

/// The colour a tab is marked in on the drawing.
const TAB_FILL: Color32 = Color32::from_rgb(232, 170, 60);

/// How far a shape passes from `spot`, and its direction there (a unit vector in the job's
/// coordinates).
fn tab_direction(path: &crate::geom::Path, spot: crate::geom::P) -> Option<(f64, [f64; 2])> {
    path.segments()
        .filter_map(|(a, b)| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = dx.hypot(dy);
            (len > crate::geom::SAME).then(|| (crate::geom::dist2_seg(spot, a, b), [dx / len, dy / len]))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

#[cfg(test)]
mod zoom_tests {
    use super::*;

    /// A sheet of 1.2 × 5 m in a small window: zooming out goes far enough to see it whole with
    /// room around it (at the old floor of 0.2 pixel per unit it stayed 1,000 pixels tall).
    #[test]
    fn a_very_big_sheet_can_be_zoomed_out_to_see_whole() {
        let mut a = App::default();
        a.doc.job.width = 1200.0;
        a.doc.job.height = 5000.0;
        a.view2d.rect = Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0));
        a.view2d.scale = 1.0;
        for _ in 0..40 {
            a.zoom_about(pos2(300.0, 200.0), 0.8);
        }
        assert!(a.view2d.scale * 5000.0 < 400.0 * 0.5, "the whole sheet fits with room: {}", a.view2d.scale);
        assert!(a.view2d.scale > 0.0);
        // A small sheet keeps the old floor.
        a.doc.job.width = 100.0;
        a.doc.job.height = 100.0;
        for _ in 0..40 {
            a.zoom_about(pos2(300.0, 200.0), 0.8);
        }
        assert!((a.view2d.scale - 0.2).abs() < 1e-6, "{}", a.view2d.scale);
    }
}

/// Relative brightness as the eye sees it (WCAG), 0 black to 1 white.
fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.039_28 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// How far apart two colours stand (WCAG contrast ratio, 1 to 21).
fn contrast(a: Color32, b: Color32) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// `colour` as it can be read on `ground`: itself when it stands out by 3 to 1 at least (WCAG's
/// least for lines and large text), otherwise mixed toward white on a dark ground (black on a
/// light one) just enough, so a layer's hue stays recognisable.
pub fn readable_on(colour: Color32, ground: Color32) -> Color32 {
    if contrast(colour, ground) >= 3.0 {
        return colour;
    }
    let toward: f32 = if luminance(ground) < 0.2 { 255.0 } else { 0.0 };
    let mix = |v: u8, t: f32| (v as f32 + (toward - v as f32) * t).round() as u8;
    (1..=20)
        .map(|k| k as f32 / 20.0)
        .map(|t| Color32::from_rgb(mix(colour.r(), t), mix(colour.g(), t), mix(colour.b(), t)))
        .find(|c| contrast(*c, ground) >= 3.0)
        .unwrap_or(if toward > 0.0 { Color32::WHITE } else { Color32::BLACK })
}

#[cfg(test)]
mod readable_tests {
    use super::*;

    /// On the dark bench, black and dark blue layers are lightened until they stand out; red,
    /// which already does, is left alone. On the white sheet nothing changes for black.
    #[test]
    fn dark_lines_are_lightened_on_the_dark_ground_only() {
        let bench = Color32::from_rgb(14, 17, 22);
        for c in [Color32::BLACK, Color32::from_rgb(0, 0, 255), Color32::from_rgb(24, 26, 30)] {
            let seen = readable_on(c, bench);
            assert!(contrast(seen, bench) >= 3.0, "{c:?} → {seen:?}");
        }
        let blue = readable_on(Color32::from_rgb(0, 0, 255), bench);
        assert!(blue.b() > blue.r() && blue.b() > blue.g(), "still blue: {blue:?}");
        assert_eq!(readable_on(Color32::from_rgb(255, 0, 0), bench), Color32::from_rgb(255, 0, 0));
        assert_eq!(readable_on(Color32::BLACK, theme::SHEET), Color32::BLACK);
    }
}
