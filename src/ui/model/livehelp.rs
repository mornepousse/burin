//! Help that follows what is being done in the 3D view: a line at its foot saying what the
//! mouse and the keys do just now, and the value changing while a handle is dragged.

use crate::cam::toolpath::trim;
use crate::i18n::tr;
use crate::ui::app::{App, Tool2};
use crate::ui::model::sculpt::SculptTool;
use crate::ui::theme;
use egui::{pos2, vec2, Align2, FontId, Painter, Rect};

/// A gesture, and what it does.
type Gesture = (&'static str, String);

impl App {
    /// What the mouse and the keys do in the 3D view just now.
    pub(crate) fn live_help(&self) -> Vec<Gesture> {
        let unit = self.work.doc.job.unit();
        let mut out: Vec<Gesture> = Vec::new();
        let mut say = |keys: &'static str, what: String| out.push((tr(keys), what));
        if self.model3d.shape_handles.held.is_some() || self.model3d.replace_below.as_ref().is_some_and(|r| r.held.is_some()) {
            say("Let go", tr("keeps this value").into());
            return out;
        }
        if let Some(s) = &self.model3d.sculpt {
            if s.tool != SculptTool::Twiddle {
                let (wide, strong) = (trim((s.diameter * 100.0).round() / 100.0), (s.strength * 100.0).round());
                say("Drag", s.tool.name().to_string());
                say("Wheel", tf!("brush size, now {wide} {unit}"));
                say("Shift+wheel", tf!("strength, now {strong} %"));
                if matches!(s.tool, SculptTool::Deposit | SculptTool::Remove) {
                    say("Shift+drag", tr("the opposite").into());
                }
                say("Alt+drag", tr("turns the view").into());
                return out;
            }
        } else if let Some(r) = &self.model3d.replace_below {
            let plane = trim((r.plane * 1000.0).round() / 1000.0);
            say("Drag the round handle", tf!("moves the plane, now at {plane} {unit}"));
            say("Double-click", tr("takes the height there").into());
        } else if self.layout.shown.drawing3d {
            match self.drawing.in_hand.tool {
                Tool2::Nodes => say("Drag", tr("moves a point or a stretch of line").into()),
                Tool2::Pan => say("Drag", tr("turns the view").into()),
                Tool2::Select => say("Drag", tr("on a chosen shape moves it, elsewhere turns the view").into()),
                _ => say("Drag", tr("uses the tool on the drawing").into()),
            }
            say("Wheel button", tr("turns the view").into());
            say("Right drag", tr("slides the view").into());
            say("Wheel", tr("nearer or farther").into());
            return out;
        } else if self.work.selection.component.is_some_and(|i| self.work.doc.components.get(i).is_some_and(|c| c.shaping.is_some())) {
            say("Drag a handle", tr("changes the 3D shape").into());
        }
        say("Drag", tr("turns the view").into());
        say("Right drag", tr("slides the view").into());
        say("Wheel", tr("nearer or farther").into());
        if self.model3d.view.carve.sim.is_some() && self.model3d.replace_below.is_none() {
            say("Double-click", tr("takes off a loose piece").into());
        }
        out
    }

    /// The help line, at the foot of the 3D view.
    pub(super) fn paint_live_help(&self, painter: &Painter, rect: Rect) {
        if !self.layout.shown.live_help || rect.width() < 320.0 {
            return;
        }
        let font = FontId::proportional(11.5);
        let said: Vec<_> = self
            .live_help()
            .into_iter()
            .map(|(keys, what)| {
                let keys = painter.layout_no_wrap(keys.to_string(), font.clone(), theme::TEXT());
                (keys, painter.layout_no_wrap(what, font.clone(), theme::MUTED()))
            })
            .collect();
        // As many as fit across; the first matter most.
        let wide = |(k, w): &(std::sync::Arc<egui::Galley>, std::sync::Arc<egui::Galley>)| k.size().x + 5.0 + w.size().x + 16.0;
        let room = rect.width() - 40.0;
        let mut total = 0.0;
        let shown: Vec<_> = said
            .into_iter()
            .take_while(|g| {
                total += wide(g);
                total <= room
            })
            .collect();
        if shown.is_empty() {
            return;
        }
        let long: f32 = shown.iter().map(wide).sum::<f32>() - 16.0;
        let strip = Align2::CENTER_BOTTOM.anchor_size(rect.center_bottom() + vec2(0.0, -30.0), vec2(long + 20.0, 22.0));
        painter.rect_filled(strip, 7.0, theme::CHROME().gamma_multiply(0.85));
        let mut x = strip.left() + 10.0;
        for g in shown {
            let step = wide(&g);
            let y = |h: f32| strip.center().y - h / 2.0;
            let after = x + g.0.size().x + 5.0;
            painter.galley(pos2(x, y(g.0.size().y)), g.0, theme::TEXT());
            painter.galley(pos2(after, y(g.1.size().y)), g.1, theme::MUTED());
            x += step;
        }
    }
}
