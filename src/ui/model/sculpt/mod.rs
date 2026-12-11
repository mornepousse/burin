//! Sculpting: changing a component's heights with the mouse in the 3D view, brush by brush.
//!
//! Model > Sculpt Visible Model: six tools on the keys 1 to 6, Smooth, Smudge, Deposit, Remove, the Undo Brush
//! (Shift erases instead) and Twiddle, which turns the view; a diameter, a strength and a
//! smoothness; Preserve Transparency, on at first, which keeps the changes inside
//! the component's own edge, and 0 turns it on or off; the mode Normal, Raise or Lower, for
//! smoothing and smudging; and Keep, Discard and Close for the changes. Each tool keeps its own
//! settings, whose numbers are Burin's own.

use crate::geom::P;
use crate::i18n::tr;
use crate::model3d::relief::Profile;
use crate::ui::app::App;
use egui::Key;

mod brush_preset;
mod sculpt_tool;
mod session;
mod shaped_brush;
#[cfg(test)]
mod tests;
mod window;

pub use sculpt_tool::SculptTool;
pub(crate) use session::Sculpt;

/// Model > Sculpt Visible Model.
pub(crate) const SCULPT_COMMAND: u32 = 33182;

impl App {
    /// Model > Sculpt Visible Model: the chosen component (or the only one) is sculpted in the 3D
    /// view. A component drawn from an outline becomes heights first (it is baked).
    pub(crate) fn open_sculpt(&mut self) {
        let comp = match (self.work.selection.component, self.work.doc.components.len()) {
            (Some(i), n) if i < n => i,
            (_, 1) => 0,
            _ => {
                self.work.notices.message = Some(tr("Choose the component to sculpt in the Modeling tab.").into());
                return;
            }
        };
        let grid = self.work.doc.model().component_heights(comp);
        if grid.data.iter().all(|h| *h == 0.0) {
            self.work.notices.message = Some(tr("The chosen component has nothing in it to sculpt.").into());
            return;
        }
        let side = self.work.doc.job.width.min(self.work.doc.job.height);
        self.model3d.sculpt = Some(Sculpt::new(comp, grid, side));
        self.work.selection.component = Some(comp);
        self.layout.view3d = true;
        self.work.notices.status = tr("Sculpting: drag over the model in the 3D view. Keys 1 to 6 choose the tool.").into();
    }

    /// Sculpts everything shown at once: it's made one component, over the others, which are hidden.
    pub(crate) fn sculpt_whole_model(&mut self) {
        let before = self.work.doc.components.len();
        self.model3d.component_from_visible_model(&mut self.work);
        if self.work.doc.components.len() == before {
            return;
        }
        for i in 0..before {
            if self.work.doc.model().has(&self.work.doc.components[i]) {
                self.work.doc.components[i].visible = false;
            }
        }
        self.open_sculpt();
    }

    /// Puts the sculpted heights into the component.
    fn write_sculpt(&mut self) {
        let Some(s) = &self.model3d.sculpt else { return };
        let Some(c) = self.work.doc.components.get_mut(s.comp) else { return };
        match crate::ui::model::modeltools::surface_from(&s.grid) {
            Some((surface, top)) => {
                c.surface = Some(surface);
                c.file = None;
                c.height = top;
                c.profile = Profile::Flat;
                c.shaping = None;
                c.base = 0.0;
                if !s.preserve {
                    c.paths = crate::ui::model::modeltools::outline_of(&s.grid);
                }
            }
            None => c.height = 0.0,
        }
        self.work.model_dirty = true;
        self.model3d.carve.sim = None;
        self.work.dirty = true;
    }

    /// One dab at a point of the job, from the 3D view. A stroke's first dab is an undo step.
    pub(crate) fn sculpt_at(&mut self, p: P, first: bool, erase: bool) {
        if first {
            self.work.checkpoint();
            if let Some(s) = self.model3d.sculpt.as_mut() {
                s.last = None;
            }
        }
        let changed = self.model3d.sculpt.as_mut().is_some_and(|s| s.dab(p, erase));
        if changed {
            self.write_sculpt();
        }
    }

    /// Keep: what's been done so far is what Discard goes back to from now on.
    fn keep_sculpt(&mut self) {
        if let Some(s) = self.model3d.sculpt.as_mut() {
            s.kept = s.grid.clone();
        }
    }

    /// Discard: back to the last Keep, or to the start.
    fn discard_sculpt(&mut self) {
        if let Some(s) = self.model3d.sculpt.as_mut() {
            s.grid = s.kept.clone();
        }
        self.work.checkpoint();
        self.write_sculpt();
    }

    pub(crate) fn sculpt_keys(&mut self, ctx: &egui::Context) {
        if self.model3d.sculpt.is_none() || ctx.egui_wants_keyboard_input() {
            return;
        }
        let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6];
        for (key, tool) in keys.into_iter().zip(SculptTool::ALL) {
            if ctx.input(|i| i.key_pressed(key)) {
                if let Some(s) = self.model3d.sculpt.as_mut() {
                    s.tool = tool;
                }
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Num0)) {
            if let Some(s) = self.model3d.sculpt.as_mut() {
                s.preserve = !s.preserve;
            }
        }
    }
}
