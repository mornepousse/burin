//! The Sculpt window: the tools, the brush's settings and the brushes kept.

use super::brush_preset::{own_presets, BRUSHES_FILE};
use super::sculpt_tool::{SculptMode, SculptTool};
use super::session::Sculpt;
use super::shaped_brush::ShapedBrush;
use crate::i18n::tr;
use crate::ui::app::App;
use crate::ui::{dialog, explain, icon_caps, pictured_pills, Pic};

impl App {
    /// The presets: those always there, then the person's own, to choose, keep or delete.
    fn brush_presets(ui: &mut egui::Ui, s: &mut Sculpt, side: f64) {
        ui.menu_button(tr("Brush presets"), |ui| {
            let icon = |t: SculptTool| match t {
                SculptTool::Deposit => crate::ui::icons::Icon::Up,
                SculptTool::Remove => crate::ui::icons::Icon::Down,
                _ => crate::ui::icons::Icon::ReliefPicture,
            };
            for (name, b) in own_presets() {
                if crate::ui::menus::pictured_row(ui, icon(b.tool), name, String::new(), true) {
                    s.take(&b, side);
                }
            }
            if !s.presets.is_empty() {
                ui.separator();
            }
            let mut gone = None;
            for (k, b) in s.presets.clone().iter().enumerate() {
                ui.horizontal(|ui| {
                    if crate::ui::icon_button(ui, crate::ui::icons::Icon::Trash, tr("Delete this preset"), true, false).clicked() {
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
                crate::ui::settings::write_json(BRUSHES_FILE, &s.presets);
            }
            ui.separator();
            ui.add(egui::TextEdit::singleline(&mut s.naming).hint_text(tr("Name of a new preset")).desired_width(220.0));
            let name = s.naming.trim().to_string();
            if ui.add_enabled(!name.is_empty(), egui::Button::new(tr("Keep these settings"))).clicked() {
                s.presets.retain(|b| b.name != name);
                s.presets.push(s.preset(&name, side));
                s.naming.clear();
                crate::ui::settings::write_json(BRUSHES_FILE, &s.presets);
                ui.close();
            }
        });
    }

    pub(crate) fn sculpt_window(&mut self, ctx: &egui::Context) {
        let Some(mut s) = self.model3d.sculpt.take() else { return };
        let mut open = true;
        let (mut keep, mut discard, mut close) = (false, false, false);
        let unit = self.work.doc.job.unit();
        let side = self.work.doc.job.width.min(self.work.doc.job.height);
        let names: Vec<String> = self.work.doc.components.iter().map(|c| c.name.clone()).collect();
        let has_pictures = self.work.doc.bitmaps.iter().any(|b| b.visible);
        // A component picked as the brush's shape, or the round brush.
        let mut shape = None;
        dialog::tool_window_at(
            tr("Sculpting"),
            "sculpting",
            &mut open,
            egui::Align2::LEFT_TOP,
            ctx.content_rect().right_top() + egui::vec2(-300.0, 80.0),
        )
        .show(ctx, |ui| {
            ui.set_max_width(260.0);
            tool_choice(ui, &mut s);
            brush_sliders(ui, &mut s, side, unit);
            brush_shape_choice(ui, &s, &names, &mut shape);
            if has_pictures {
                ui.horizontal(|ui| {
                    ui.label(tr("Pictures over the model"));
                    ui.add(egui::Slider::new(&mut s.overlay, 0.0..=1.0).show_value(false));
                });
            }
            Self::brush_presets(ui, &mut s, side);
            ui.checkbox(&mut s.preserve, tr("Preserve Transparency (0)"));
            mode_choice(ui, &mut s);
            ui.separator();
            ui.horizontal(|ui| {
                keep = ui.button(tr("Keep")).clicked();
                discard = ui.button(tr("Discard")).clicked();
                close = ui.button(tr("Close")).clicked();
            });
        });
        match shape {
            Some(None) => s.stamp = None,
            Some(Some(k)) => s.stamp = ShapedBrush::of(&names[k], &self.work.doc.model().component_heights(k)),
            None => {}
        }
        self.model3d.sculpt = Some(s);
        if keep {
            self.keep_sculpt();
        }
        if discard {
            self.discard_sculpt();
        }
        if close || !open {
            self.model3d.sculpt = None;
            self.work.notices.status = tr("Sculpting finished.").into();
        }
    }
}

/// The six tools, and what the one in hand does.
fn tool_choice(ui: &mut egui::Ui, s: &mut Sculpt) {
    icon_caps(ui, crate::ui::icons::Icon::ReliefPicture, tr("Brush"));
    let pics =
        [Pic::BrushSmooth, Pic::BrushSmudge, Pic::BrushDeposit, Pic::BrushRemove, Pic::Icon(crate::ui::icons::Icon::Undo), Pic::BrushSwirl];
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
    ui.label(egui::RichText::new(tr("Hold Shift with the Undo Brush to erase.")).size(11.0).color(crate::ui::theme::MUTED()));
}

/// The brush's diameter, strength and smoothness; `side` is the job's smaller side.
fn brush_sliders(ui: &mut egui::Ui, s: &mut Sculpt, side: f64, unit: &str) {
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
}

/// The brush's shape: round, or one of the components, by their `names`. What is picked goes in
/// `shape`: none for round, or the component's place in the list.
fn brush_shape_choice(ui: &mut egui::Ui, s: &Sculpt, names: &[String], shape: &mut Option<Option<usize>>) {
    ui.horizontal(|ui| {
        ui.label(tr("Shape"));
        let now = s.stamp.as_ref().map_or_else(|| crate::i18n::tr_in("brush", "Round").to_string(), |t| t.name.clone());
        egui::ComboBox::from_id_salt("brush shape")
            .width(150.0)
            .selected_text(now)
            .show_ui(ui, |ui| {
                if ui.selectable_label(s.stamp.is_none(), crate::i18n::tr_in("brush", "Round")).clicked() {
                    *shape = Some(None);
                }
                for (k, name) in names.iter().enumerate() {
                    if ui.selectable_label(s.stamp.as_ref().is_some_and(|t| t.name == *name), name).clicked() {
                        *shape = Some(Some(k));
                    }
                }
            })
            .response
            .on_hover_text(tr("A component as the brush: Deposit and Remove then print its shape."));
    });
}

/// The mode smoothing and smudging work in: both ways, only up, or only down.
fn mode_choice(ui: &mut egui::Ui, s: &mut Sculpt) {
    icon_caps(ui, crate::ui::icons::Icon::Dome, tr("Mode"));
    let modes = [SculptMode::Normal, SculptMode::Raise, SculptMode::Lower];
    let at = modes.iter().position(|m| *m == s.mode).unwrap_or(0);
    if let Some(k) = pictured_pills(
        ui,
        &[
            (Some(Pic::BrushBoth), crate::i18n::tr_in("brush", "Normal")),
            (Some(Pic::BrushOnlyUp), tr("Raise")),
            (Some(Pic::BrushOnlyDown), tr("Lower")),
        ],
        at,
    ) {
        s.mode = modes[k];
    }
}
