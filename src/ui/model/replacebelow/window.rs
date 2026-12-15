//! The Replace Below window.

use super::Under;
use crate::i18n::tr;
use crate::ui::app::{Model3d, Work};
use crate::ui::dialog::FitsTheScreen;
use crate::ui::icons::Icon;
use crate::ui::{dialog, explain, icon_caps, pictured_pills, theme, Pic};
use egui::{pos2, Ui};

impl Model3d {
    pub(crate) fn replace_below_window(&mut self, work: &mut Work, ctx: &egui::Context) {
        if self.replace_below.is_some() && !self.replace_below_holds(&work.doc) {
            self.replace_below = None;
        }
        let Some(r) = &self.replace_below else { return };
        let (mut plane, mut with) = (r.plane, r.with);
        let top = r.heights.max() as f64;
        let others: Vec<(usize, String)> =
            work.doc.components.iter().enumerate().filter(|(i, _)| *i != r.comp).map(|(i, c)| (i, c.name.clone())).collect();
        let unit = work.doc.job.unit();
        let mut open = true;
        let (mut keep, mut cancel) = (false, false);
        dialog::tool_window_at(
            tr("Replace Below"),
            "replace below",
            &mut open,
            egui::Align2::LEFT_TOP,
            pos2(ctx.content_rect().right() - 320.0, 90.0),
        )
        .show_fitting(ctx, |ui| {
            ui.set_max_width(280.0);
            plane_height_choice(ui, &mut plane, top, unit);
            what_goes_under_choice(ui, &mut with, &others);
            ui.horizontal(|ui| {
                keep = crate::ui::main_button(ui, tr("OK")).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        if keep || cancel || !open {
            self.end_replace_below(work, keep);
            return;
        }
        let Some(r) = self.replace_below.as_mut() else { return };
        let plane = if plane.is_finite() { plane.clamp(0.0, top) } else { r.plane };
        if plane != r.plane || with != r.with {
            (r.plane, r.with) = (plane, with);
            self.replace_below_now(work);
        }
    }
}

/// The height of the plane, by a slider or a number, up to `top`.
fn plane_height_choice(ui: &mut Ui, plane: &mut f64, top: f64, unit: &str) {
    icon_caps(ui, Icon::ZeroPlane, tr("Below this height"));
    ui.horizontal(|ui| {
        ui.spacing_mut().slider_width = 130.0;
        ui.add(egui::Slider::new(plane, 0.0..=top).show_value(false));
        crate::ui::number(ui, plane, 60.0);
        ui.label(unit);
    });
    ui.label(
        egui::RichText::new(tr("Drag the plane in the 3D view, or double-click the height to cut at.")).size(11.0).color(theme::MUTED()),
    );
}

/// What comes in the place of what's under the plane: nothing, a flat level, or one of the
/// `others`, the other components by their place in the list and their name.
fn what_goes_under_choice(ui: &mut Ui, with: &mut Under, others: &[(usize, String)]) {
    icon_caps(ui, Icon::Layer, tr("Put in its place"));
    let mut options = vec![(Some(Pic::Icon(Icon::Trash)), tr("Nothing")), (Some(Pic::Icon(Icon::ZeroPlane)), tr("A flat level"))];
    if !others.is_empty() {
        options.push((Some(Pic::Icon(Icon::Dome)), tr("Another component")));
    }
    let at = match with {
        Under::Nothing => 0,
        Under::Level => 1,
        Under::Component(_) => 2,
    };
    match pictured_pills(ui, &options, at) {
        Some(0) => *with = Under::Nothing,
        Some(1) => *with = Under::Level,
        Some(_) if at != 2 => *with = Under::Component(others[0].0),
        _ => {}
    }
    if let Under::Component(i) = with {
        let name = others.iter().find(|o| o.0 == *i).map_or("", |o| o.1.as_str());
        egui::ComboBox::from_id_salt("under").width(200.0).selected_text(name).show_ui(ui, |ui| {
            for (k, name) in others {
                ui.selectable_value(i, *k, name);
            }
        });
    }
    explain(
        ui,
        options[at.min(options.len() - 1)].0.unwrap_or(Pic::Icon(Icon::Dome)),
        match with {
            Under::Nothing => tr("What's lower than the plane goes: the background of a scan, for one."),
            Under::Level => tr("What's lower than the plane is raised to it, as a flat ground."),
            Under::Component(_) => tr("The other component shows wherever this one is lower than the plane."),
        },
    );
}
