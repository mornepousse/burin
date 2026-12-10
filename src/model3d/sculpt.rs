//! Sculpting: changing a component's heights with the mouse in the 3D view, brush by brush.
//!
//! Model > Sculpt Visible Model: six tools on the keys 1 to 6, Smooth, Smudge, Deposit, Remove, the Undo Brush
//! (Shift erases instead) and Twiddle, which turns the view; a diameter, a strength and a
//! smoothness; Preserve Transparency, on at first, which keeps the changes inside
//! the component's own edge, and 0 turns it on or off; the mode Normal, Raise or Lower, for
//! smoothing and smudging; and Keep, Discard and Close for the changes. Each tool keeps its own
//! settings, whose numbers are Burin's own.

use crate::app::App;
use crate::geom::P;
use crate::i18n::tr;
use crate::relief::{Grid, Profile};
use serde::{Deserialize, Serialize};

/// Model > Sculpt Visible Model.
pub const SCULPT_COMMAND: u32 = 33182;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum SculptTool {
    Smooth,
    Smudge,
    Deposit,
    Remove,
    Undo,
    Twiddle,
}

impl SculptTool {
    pub const ALL: [SculptTool; 6] =
        [SculptTool::Smooth, SculptTool::Smudge, SculptTool::Deposit, SculptTool::Remove, SculptTool::Undo, SculptTool::Twiddle];

    pub fn name(self) -> &'static str {
        match self {
            SculptTool::Smooth => tr("Smoothing"),
            SculptTool::Smudge => tr("Smudge"),
            SculptTool::Deposit => tr("Deposit"),
            SculptTool::Remove => tr("Remove"),
            SculptTool::Undo => tr("Undo Brush"),
            SculptTool::Twiddle => tr("Swirl"),
        }
    }
}

/// For smoothing and smudging: either way, only up, or only down.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum SculptMode {
    Normal,
    Raise,
    Lower,
}

/// Burin's own starting numbers: the brush a tenth of the job's smaller side, at half strength
/// and half smoothness, and each dab of Deposit or Remove a fiftieth of the brush's width at full
/// strength.
pub const SCULPT_DIAMETER_SHARE: f64 = 0.1;
pub const SCULPT_STRENGTH: f64 = 0.5;
pub const SCULPT_SMOOTHNESS: f64 = 0.5;
pub const SCULPT_DAB_SHARE: f64 = 0.02;

/// The settings of a brush kept under a name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BrushPreset {
    pub name: String,
    pub tool: SculptTool,
    /// Its diameter, as a share of the job's smaller side, so it suits any job.
    pub size: f64,
    pub strength: f64,
    pub smoothness: f64,
    pub mode: SculptMode,
}

/// Where the person's own brushes are kept.
const BRUSHES: &str = "brushes.json";

/// The brushes that are always there.
fn own_presets() -> Vec<(&'static str, BrushPreset)> {
    use SculptMode::{Lower, Normal};
    let one = |name: &'static str, tool, size, strength, smoothness, mode| {
        (name, BrushPreset { name: name.into(), tool, size, strength, smoothness, mode })
    };
    vec![
        one(tr("Even out softly"), SculptTool::Smooth, 0.2, 0.25, 1.0, Normal),
        one(tr("Fine touch-up"), SculptTool::Smooth, 0.03, 0.6, 0.5, Normal),
        one(tr("Wear the bumps down"), SculptTool::Smooth, 0.08, 0.7, 0.6, Lower),
        one(tr("Build up gently"), SculptTool::Deposit, 0.12, 0.25, 1.0, Normal),
        one(tr("Carve a fine line"), SculptTool::Remove, 0.02, 0.8, 0.3, Normal),
    ]
}

/// A brush in the shape of a component: its heights, from 0 to 1, `grid.cell` apart.
#[derive(Clone, Debug)]
pub struct Stamp {
    pub name: String,
    grid: Grid,
    /// Its longest side and its height, on the job.
    side: f64,
    height: f64,
}

impl Stamp {
    /// The brush a component's heights make; none when it's empty.
    pub fn of(name: &str, g: &Grid) -> Option<Stamp> {
        let top = g.max();
        let on = |k: &usize| g.data[*k] > 0.0;
        let cells: Vec<usize> = (0..g.data.len()).filter(on).collect();
        let (x0, x1) = (cells.iter().map(|k| k % g.nx).min()?, cells.iter().map(|k| k % g.nx).max()?);
        let (y0, y1) = (cells.iter().map(|k| k / g.nx).min()?, cells.iter().map(|k| k / g.nx).max()?);
        let (nx, ny) = (x1 - x0 + 1, y1 - y0 + 1);
        let data = (0..nx * ny).map(|k| (g.data[(y0 + k / nx) * g.nx + x0 + k % nx] / top).max(0.0)).collect();
        let side = (nx.max(ny) as f64 * g.cell).max(g.cell);
        Some(Stamp { name: name.into(), grid: Grid { nx, ny, cell: g.cell, data }, side, height: top as f64 })
    }

    /// How high it is, from 0 to 1, this far from its middle, when it's `diameter` across.
    fn share(&self, dx: f64, dy: f64, diameter: f64) -> f64 {
        let k = self.side / diameter.max(crate::geom::SAME);
        let g = &self.grid;
        let x = dx * k / g.cell + (g.nx as f64 - 1.0) / 2.0;
        let y = dy * k / g.cell + (g.ny as f64 - 1.0) / 2.0;
        let (ix, iy) = (x.round(), y.round());
        if ix < 0.0 || iy < 0.0 || ix >= g.nx as f64 || iy >= g.ny as f64 {
            return 0.0;
        }
        if g.nx < 2 || g.ny < 2 {
            return g.data[iy as usize * g.nx + ix as usize] as f64;
        }
        g.sample(x * g.cell, y * g.cell) as f64
    }
}

#[derive(Clone, Debug)]
pub struct Sculpt {
    /// The component being sculpted.
    pub comp: usize,
    pub tool: SculptTool,
    pub diameter: f64,
    pub strength: f64,
    pub smoothness: f64,
    pub preserve: bool,
    pub mode: SculptMode,
    /// The heights now, over the whole job.
    pub grid: Grid,
    /// As they were when sculpting began: for the Undo Brush and the component's own edge.
    pub original: Grid,
    /// As they were at the last Keep: what Discard goes back to.
    pub kept: Grid,
    /// Where the last dab of this stroke was, for smudging.
    pub last: Option<P>,
    /// The brush in the shape of a component; none, it's round.
    pub stamp: Option<Stamp>,
    /// How strongly the pictures show over the model, from 0 to 1.
    pub overlay: f32,
    presets: Vec<BrushPreset>,
    /// The name being given to a new preset.
    naming: String,
}

/// How much of the brush's effect reaches `t` (0 in the middle, 1 at the edge): full inside, then
/// easing off over the outer part, which grows with the smoothness.
pub fn falloff(t: f64, smoothness: f64) -> f64 {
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

impl Sculpt {
    pub fn new(comp: usize, grid: Grid, job_side: f64) -> Sculpt {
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
            presets: crate::settings::read_json(BRUSHES).unwrap_or_default(),
            naming: String::new(),
        }
    }

    /// Takes a preset's settings, on a job whose smaller side is `side`.
    pub fn take(&mut self, b: &BrushPreset, side: f64) {
        (self.tool, self.strength, self.smoothness, self.mode) = (b.tool, b.strength, b.smoothness, b.mode);
        self.diameter = b.size * side;
    }

    /// The settings now, as a preset.
    pub fn preset(&self, name: &str, side: f64) -> BrushPreset {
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
    pub fn dab(&mut self, p: P, erase: bool) -> bool {
        let g = &self.grid;
        let (nx, ny, cell) = (g.nx, g.ny, g.cell);
        let r = (self.diameter / 2.0).max(cell);
        // A stamp is put down whole, once at each place.
        let printing = self.stamp.is_some() && matches!(self.tool, SculptTool::Deposit | SculptTool::Remove);
        if printing && self.last.is_some_and(|q| (p[0] - q[0]).hypot(p[1] - q[1]) < self.diameter) {
            return false;
        }
        let (x0, x1) = (((p[0] - r) / cell).floor().max(0.0) as usize, (((p[0] + r) / cell).ceil() as usize).min(nx - 1));
        let (y0, y1) = (((p[1] - r) / cell).floor().max(0.0) as usize, (((p[1] + r) / cell).ceil() as usize).min(ny - 1));
        if x0 > x1 || y0 > y1 {
            return false;
        }
        let weight = |ix: usize, iy: usize| -> f64 {
            let (dx, dy) = (ix as f64 * cell - p[0], iy as f64 * cell - p[1]);
            match &self.stamp {
                Some(s) => s.share(dx, dy, 2.0 * r),
                None => falloff(dx.hypot(dy) / r, self.smoothness),
            }
        };
        // The weighted average under the brush, for smoothing.
        let (mut sum, mut total) = (0.0, 0.0);
        for iy in y0..=y1 {
            for ix in x0..=x1 {
                let w = weight(ix, iy);
                sum += self.grid.data[iy * nx + ix] as f64 * w;
                total += w;
            }
        }
        let average = if total > 0.0 { sum / total } else { 0.0 };
        let dab = match self.stamp.as_ref().filter(|_| printing) {
            Some(s) => s.height * (self.diameter / s.side) * self.strength,
            None => self.diameter * SCULPT_DAB_SHARE * self.strength,
        };
        let shift = self.last.map(|q| [p[0] - q[0], p[1] - q[1]]);
        let before = self.grid.clone();
        let mut changed = false;
        for iy in y0..=y1 {
            for ix in x0..=x1 {
                let w = weight(ix, iy);
                if w <= 0.0 {
                    continue;
                }
                let k = iy * nx + ix;
                if self.preserve && self.original.data[k] == 0.0 && !(self.tool == SculptTool::Undo && erase) {
                    continue;
                }
                let h = before.data[k] as f64;
                let mut new = match self.tool {
                    SculptTool::Deposit => h + dab * w,
                    SculptTool::Remove => (h - dab * w).max(0.0),
                    SculptTool::Smooth => h + (average - h) * self.strength * w,
                    SculptTool::Smudge => match shift {
                        Some(d) => {
                            let from = before.sample(ix as f64 * cell - d[0], iy as f64 * cell - d[1]) as f64;
                            h + (from - h) * self.strength * w
                        }
                        None => h,
                    },
                    SculptTool::Undo if erase => {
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
                if (new - h).abs() > crate::geom::SAME {
                    self.grid.data[k] = new as f32;
                    changed = true;
                }
            }
        }
        self.last = Some(p);
        changed
    }
}

impl App {
    /// Model > Sculpt Visible Model: the chosen component (or the only one) is sculpted in the 3D
    /// view. A component drawn from an outline becomes heights first (it is baked).
    pub fn open_sculpt(&mut self) {
        let comp = match (self.selected_comp, self.doc.components.len()) {
            (Some(i), n) if i < n => i,
            (_, 1) => 0,
            _ => {
                self.message = Some(tr("Choose the component to sculpt in the Modeling tab.").into());
                return;
            }
        };
        let grid = self.component_grid(comp);
        if grid.data.iter().all(|h| *h == 0.0) {
            self.message = Some(tr("The chosen component has nothing in it to sculpt.").into());
            return;
        }
        let side = self.doc.job.width.min(self.doc.job.height);
        self.sculpt = Some(Sculpt::new(comp, grid, side));
        self.selected_comp = Some(comp);
        self.view3d = true;
        self.status = tr("Sculpting: drag over the model in the 3D view. Keys 1 to 6 choose the tool.").into();
    }

    /// Sculpts everything shown at once: it's made one component, over the others, which are hidden.
    pub fn sculpt_whole_model(&mut self) {
        let before = self.doc.components.len();
        self.component_from_visible_model();
        if self.doc.components.len() == before {
            return;
        }
        for i in 0..before {
            if self.doc.is_in_model(&self.doc.components[i]) {
                self.doc.components[i].visible = false;
            }
        }
        self.open_sculpt();
    }

    /// The presets: those always there, then the person's own, to choose, keep or delete.
    fn brush_presets(ui: &mut egui::Ui, s: &mut Sculpt, side: f64) {
        ui.menu_button(tr("Brush presets"), |ui| {
            let icon = |t: SculptTool| match t {
                SculptTool::Deposit => crate::icons::Icon::Up,
                SculptTool::Remove => crate::icons::Icon::Down,
                _ => crate::icons::Icon::ReliefPicture,
            };
            for (name, b) in own_presets() {
                if crate::menus::pictured_row(ui, icon(b.tool), name, String::new(), true) {
                    s.take(&b, side);
                }
            }
            if !s.presets.is_empty() {
                ui.separator();
            }
            let mut gone = None;
            for (k, b) in s.presets.clone().iter().enumerate() {
                ui.horizontal(|ui| {
                    if crate::ui::icon_button(ui, crate::icons::Icon::Trash, tr("Delete this preset"), true, false).clicked() {
                        gone = Some(k);
                    }
                    if ui.button(&b.name).clicked() {
                        s.take(b, side);
                        ui.close();
                    }
                });
            }
            if let Some(k) = gone {
                s.presets.remove(k);
                crate::settings::write_json(BRUSHES, &s.presets);
            }
            ui.separator();
            ui.add(egui::TextEdit::singleline(&mut s.naming).hint_text(tr("Name of a new preset")).desired_width(220.0));
            let name = s.naming.trim().to_string();
            if ui.add_enabled(!name.is_empty(), egui::Button::new(tr("Keep these settings"))).clicked() {
                s.presets.retain(|b| b.name != name);
                s.presets.push(s.preset(&name, side));
                s.naming.clear();
                crate::settings::write_json(BRUSHES, &s.presets);
                ui.close();
            }
        });
    }

    /// Puts the sculpted heights into the component.
    pub(crate) fn write_sculpt(&mut self) {
        let Some(s) = &self.sculpt else { return };
        let Some(c) = self.doc.components.get_mut(s.comp) else { return };
        match crate::modeltools::surface_from(&s.grid) {
            Some((surface, top)) => {
                c.surface = Some(surface);
                c.file = None;
                c.height = top;
                c.profile = Profile::Flat;
                c.shaping = None;
                c.base = 0.0;
                if !s.preserve {
                    c.paths = crate::modeltools::outline_of(&s.grid);
                }
            }
            None => c.height = 0.0,
        }
        self.model_dirty = true;
        self.carve.sim = None;
        self.dirty = true;
    }

    /// One dab at a point of the job, from the 3D view. A stroke's first dab is an undo step.
    pub fn sculpt_at(&mut self, p: P, first: bool, erase: bool) {
        if first {
            self.checkpoint();
            if let Some(s) = self.sculpt.as_mut() {
                s.last = None;
            }
        }
        let changed = self.sculpt.as_mut().is_some_and(|s| s.dab(p, erase));
        if changed {
            self.write_sculpt();
        }
    }

    /// Keep: what's been done so far is what Discard goes back to from now on.
    pub fn keep_sculpt(&mut self) {
        if let Some(s) = self.sculpt.as_mut() {
            s.kept = s.grid.clone();
        }
    }

    /// Discard: back to the last Keep, or to the start.
    pub fn discard_sculpt(&mut self) {
        if let Some(s) = self.sculpt.as_mut() {
            s.grid = s.kept.clone();
        }
        self.checkpoint();
        self.write_sculpt();
    }

    pub(crate) fn sculpt_keys(&mut self, ctx: &egui::Context) {
        if self.sculpt.is_none() || ctx.egui_wants_keyboard_input() {
            return;
        }
        use egui::Key;
        let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6];
        for (key, tool) in keys.into_iter().zip(SculptTool::ALL) {
            if ctx.input(|i| i.key_pressed(key)) {
                if let Some(s) = self.sculpt.as_mut() {
                    s.tool = tool;
                }
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Num0)) {
            if let Some(s) = self.sculpt.as_mut() {
                s.preserve = !s.preserve;
            }
        }
    }

    pub(crate) fn sculpt_window(&mut self, ctx: &egui::Context) {
        let Some(mut s) = self.sculpt.take() else { return };
        let mut open = true;
        let (mut keep, mut discard, mut close) = (false, false, false);
        let unit = self.doc.job.unit();
        let side = self.doc.job.width.min(self.doc.job.height);
        let names: Vec<String> = self.doc.components.iter().map(|c| c.name.clone()).collect();
        let has_pictures = self.doc.bitmaps.iter().any(|b| b.visible);
        // A component picked as the brush's shape, or the round brush.
        let mut shape = None;
        egui::Window::new(tr("Sculpting"))
            .id(egui::Id::unique("sculpting"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(ctx.content_rect().right_top() + egui::vec2(-300.0, 80.0))
            .show(ctx, |ui| {
                ui.set_max_width(260.0);
                use crate::ui::{explain, icon_caps, pictured_pills, Pic};
                icon_caps(ui, crate::icons::Icon::ReliefPicture, tr("Brush"));
                let pics = [
                    Pic::BrushSmooth,
                    Pic::BrushSmudge,
                    Pic::BrushDeposit,
                    Pic::BrushRemove,
                    Pic::Icon(crate::icons::Icon::Undo),
                    Pic::BrushSwirl,
                ];
                let names: Vec<String> = SculptTool::ALL.iter().enumerate().map(|(n, t)| format!("{} {}", n + 1, t.name())).collect();
                let options: Vec<(Option<Pic>, &str)> = names.iter().zip(pics).map(|(n, p)| (Some(p), n.as_str())).collect();
                let at = SculptTool::ALL.iter().position(|t| *t == s.tool).unwrap_or(0);
                if let Some(k) = pictured_pills(ui, &options, at) {
                    s.tool = SculptTool::ALL[k];
                }
                explain(
                    ui,
                    pics[at],
                    match s.tool {
                        SculptTool::Smooth => tr("Evens out bumps under the brush."),
                        SculptTool::Smudge => tr("Drags the surface the way the brush moves."),
                        SculptTool::Deposit => tr("Builds the surface up."),
                        SculptTool::Remove => tr("Takes the surface down."),
                        SculptTool::Undo => tr("Brings back the surface as it was before sculpting."),
                        SculptTool::Twiddle => tr("Twists the surface round the brush."),
                    },
                );
                ui.label(egui::RichText::new(tr("Hold Shift with the Undo Brush to erase.")).size(11.0).color(crate::theme::MUTED()));
                ui.horizontal(|ui| {
                    ui.label(tr("Diameter"));
                    ui.add(egui::Slider::new(&mut s.diameter, side * 0.005..=side * 0.5).suffix(format!(" {unit}")));
                });
                ui.horizontal(|ui| {
                    ui.label(tr("Strength"));
                    ui.add(egui::Slider::new(&mut s.strength, 0.01..=1.0).show_value(false));
                });
                ui.horizontal(|ui| {
                    ui.label(tr("Smoothness"));
                    ui.add(egui::Slider::new(&mut s.smoothness, 0.0..=1.0).show_value(false));
                });
                ui.horizontal(|ui| {
                    ui.label(tr("Shape"));
                    let now = s.stamp.as_ref().map_or_else(|| tr("Round").to_string(), |t| t.name.clone());
                    egui::ComboBox::from_id_salt("brush shape")
                        .width(150.0)
                        .selected_text(now)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(s.stamp.is_none(), tr("Round")).clicked() {
                                shape = Some(None);
                            }
                            for (k, name) in names.iter().enumerate() {
                                if ui.selectable_label(s.stamp.as_ref().is_some_and(|t| t.name == *name), name).clicked() {
                                    shape = Some(Some(k));
                                }
                            }
                        })
                        .response
                        .on_hover_text(tr("A component as the brush: Deposit and Remove then print its shape."));
                });
                if has_pictures {
                    ui.horizontal(|ui| {
                        ui.label(tr("Pictures over the model"));
                        ui.add(egui::Slider::new(&mut s.overlay, 0.0..=1.0).show_value(false));
                    });
                }
                Self::brush_presets(ui, &mut s, side);
                ui.checkbox(&mut s.preserve, tr("Preserve Transparency (0)"));
                crate::ui::icon_caps(ui, crate::icons::Icon::Dome, tr("Mode"));
                let modes = [SculptMode::Normal, SculptMode::Raise, SculptMode::Lower];
                let at = modes.iter().position(|m| *m == s.mode).unwrap_or(0);
                if let Some(k) = crate::ui::pictured_pills(
                    ui,
                    &[
                        (Some(crate::ui::Pic::BrushBoth), tr("Normal")),
                        (Some(crate::ui::Pic::BrushOnlyUp), tr("Raise")),
                        (Some(crate::ui::Pic::BrushOnlyDown), tr("Lower")),
                    ],
                    at,
                ) {
                    s.mode = modes[k];
                }
                ui.separator();
                ui.horizontal(|ui| {
                    keep = ui.button(tr("Keep")).clicked();
                    discard = ui.button(tr("Discard")).clicked();
                    close = ui.button(tr("Close")).clicked();
                });
            });
        match shape {
            Some(None) => s.stamp = None,
            Some(Some(k)) => s.stamp = Stamp::of(&names[k], &self.component_grid(k)),
            None => {}
        }
        self.sculpt = Some(s);
        if keep {
            self.keep_sculpt();
        }
        if discard {
            self.discard_sculpt();
        }
        if close || !open {
            self.sculpt = None;
            self.status = tr("Sculpting finished.").into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dome() -> Grid {
        let mut g = Grid::new(10.0, 10.0, 40_000, 0.0);
        for iy in 0..g.ny {
            for ix in 0..g.nx {
                let (x, y) = (ix as f64 * g.cell - 5.0, iy as f64 * g.cell - 5.0);
                let d = x.hypot(y);
                if d < 3.0 {
                    g.data[iy * g.nx + ix] = (1.0 - (d / 3.0).powi(2)) as f32;
                }
            }
        }
        g
    }

    #[test]
    fn each_tool_changes_the_heights_its_own_way() {
        let mut s = Sculpt::new(0, dome(), 10.0);
        let middle = |s: &Sculpt| s.grid.sample(5.0, 5.0);
        let h = middle(&s);
        s.tool = SculptTool::Deposit;
        assert!(s.dab([5.0, 5.0], false));
        assert!(middle(&s) > h, "deposit raises");
        s.tool = SculptTool::Remove;
        s.dab([5.0, 5.0], false);
        s.dab([5.0, 5.0], false);
        assert!(middle(&s) < h, "remove lowers");
        s.tool = SculptTool::Undo;
        s.strength = 1.0;
        s.dab([5.0, 5.0], false);
        assert!((middle(&s) - h).abs() < 1e-4, "the undo brush puts it back");
        // Smoothing brings the top down towards the average; Raise keeps it.
        s.tool = SculptTool::Smooth;
        s.diameter = 4.0;
        s.mode = SculptMode::Raise;
        s.dab([5.0, 5.0], false);
        assert!((middle(&s) - h).abs() < 1e-4, "raise only adds");
        s.mode = SculptMode::Normal;
        s.dab([5.0, 5.0], false);
        assert!(middle(&s) < h, "smooth lowers the peak");
        // Preserve Transparency leaves the background alone; off, the brush reaches it.
        s.tool = SculptTool::Deposit;
        let outside = |s: &Sculpt| s.grid.sample(1.0, 1.0);
        s.dab([1.0, 1.0], false);
        assert_eq!(outside(&s), 0.0);
        s.preserve = false;
        s.dab([1.0, 1.0], false);
        assert!(outside(&s) > 0.0);
        // Shift with the undo brush erases.
        s.tool = SculptTool::Undo;
        s.dab([5.0, 5.0], true);
        assert_eq!(middle(&s), 0.0);
    }

    #[test]
    fn a_component_prints_its_shape_once_at_each_place() {
        let mut flat = dome();
        flat.data.fill(1.0);
        let mut s = Sculpt::new(0, flat, 10.0);
        s.stamp = Stamp::of("Dome", &dome());
        (s.tool, s.diameter, s.strength) = (SculptTool::Deposit, 3.0, 1.0);
        assert!(s.dab([5.0, 5.0], false));
        // Half as wide as the component: half as high.
        let top = s.grid.sample(5.0, 5.0);
        assert!((top - 1.5).abs() < 0.01, "{top}");
        assert!((s.grid.sample(7.0, 5.0) - 1.0).abs() < 1e-6, "nothing past its edge");
        // Dragged a little, nothing more; further, another one.
        assert!(!s.dab([5.5, 5.0], false));
        assert!(s.dab([8.0, 5.0], false));
        // Presets bring their settings back.
        let kept = s.preset("Mine", 10.0);
        s.take(&own_presets()[0].1, 20.0);
        assert!((s.diameter - 4.0).abs() < 1e-9 && s.tool == SculptTool::Smooth);
        s.take(&kept, 10.0);
        assert!((s.diameter - 3.0).abs() < 1e-9 && s.tool == SculptTool::Deposit);
    }

    #[test]
    fn smudging_drags_the_heights_along() {
        let mut s = Sculpt::new(0, dome(), 10.0);
        s.tool = SculptTool::Smudge;
        s.strength = 1.0;
        s.diameter = 3.0;
        let before = s.grid.sample(7.5, 5.0);
        s.dab([5.0, 5.0], false);
        s.dab([7.0, 5.0], false);
        assert!(s.grid.sample(7.5, 5.0) > before, "the high middle is pulled outwards");
    }

    #[test]
    fn the_brush_eases_off_by_its_smoothness() {
        assert_eq!(falloff(0.3, 0.5), 1.0);
        assert!(falloff(0.75, 0.5) > 0.0 && falloff(0.75, 0.5) < 1.0);
        assert_eq!(falloff(1.0, 0.5), 0.0);
        assert_eq!(falloff(0.99, 0.0), 1.0, "no smoothness: a hard edge");
    }
}
