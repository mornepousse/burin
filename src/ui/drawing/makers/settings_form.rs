//! The forms of the Make tab: the board, cutter and play every model shares, and the settings of
//! the model chosen, made from its list of settings. Lengths show in the job's unit and are kept in
//! mm.

use super::makers_state::{mm_per_unit, MakersState};
use crate::i18n::tr;
use crate::makers::{Setting, SettingKind, Values};
use crate::project::Doc;
use egui::Ui;

/// The width of a number box, in points.
const BOX_WIDTH: f32 = 64.0;
/// The room a unit ("mm", "°") takes after a number box, in points.
const UNIT_ROOM: f32 = 30.0;
/// The narrowest a setting's name column is squeezed to, in points.
const NAME_LEAST: f32 = 60.0;

/// The board's thickness, the cutter's diameter and the play of the joints, and whether the inside corners are cleared
/// for the cutter.
pub(super) fn common_row(ui: &mut Ui, state: &mut MakersState, doc: &Doc) {
    let common = state.common(doc);
    let to_mm = mm_per_unit(doc);
    let unit = doc.job.unit();
    egui::Grid::new("makers-common").num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
        let rows = [
            (tr("Board thickness"), common.thickness(), tr("Measure the real board: it is rarely what it says.")),
            (tr("Cutter diameter"), common.cutter(), tr("Inside corners are cleared for it.")),
            (tr("Joint play"), common.play(), tr("Fingers this much narrower than their gaps, so the pieces go together.")),
        ];
        for (k, (name, mm, tip)) in rows.into_iter().enumerate() {
            ui.label(name).on_hover_text(tip);
            let mut shown = mm / to_mm;
            if crate::ui::number(ui, &mut shown, BOX_WIDTH) {
                let mm = shown * to_mm;
                match k {
                    0 => state.set_thickness(mm),
                    1 => state.set_cutter(mm),
                    _ => state.set_play(mm),
                }
            }
            ui.label(unit);
            ui.end_row();
        }
    });
    // Next to the cutter it is about, and for every model: any with a slot, a tab or a cut-out has inside corners.
    ui.checkbox(state.reliefs_mut(), tr("Corner reliefs (dog-bones)")).on_hover_text(tr(
        "A round cutter can't cut a square inside corner: a dog-bone goes past it, so the part that goes in fits to the end. Untick for a laser, or to square the corners by hand.",
    ));
}

/// The settings of a model that apply with the values chosen, one row each: its name in a column as
/// wide as the longest, then its box, pills or check. Pills too wide for the rest of the row go under
/// their name, across the tab.
pub(super) fn settings(ui: &mut Ui, settings: &[Setting], values: &mut Values, doc: &Doc) {
    let to_mm = mm_per_unit(doc);
    let unit = doc.job.unit();
    let shown: Vec<&Setting> = settings.iter().filter(|s| s.applies(values)).collect();
    let font = egui::TextStyle::Body.resolve(ui.style());
    let names = shown.iter().map(|s| ui.painter().layout_no_wrap(tr(s.label()).to_string(), font.clone(), egui::Color32::WHITE).size().x);
    // The names make a column as wide as the longest, but never so wide that the box and unit are
    // pushed out of the tab: a long name wraps instead.
    let room = ui.available_width() - BOX_WIDTH - UNIT_ROOM - 2.0 * ui.spacing().item_spacing.x;
    let name_width = (names.fold(0.0, f32::max) + ui.spacing().item_spacing.x).min(room.max(NAME_LEAST));
    for setting in shown {
        if let SettingKind::Choice(choices) = setting.kind() {
            let names: Vec<&str> = choices.iter().map(|c| tr(c)).collect();
            let fits = name_width + crate::ui::pills_width(ui, &names) <= ui.available_width();
            ui.horizontal(|ui| {
                name(ui, tr(setting.label()), name_width);
                if fits {
                    choice(ui, setting, &names, values);
                }
            });
            if !fits {
                choice(ui, setting, &names, values);
            }
            continue;
        }
        ui.horizontal(|ui| {
            name(ui, tr(setting.label()), name_width);
            setting_row(ui, setting, values, to_mm, unit);
        });
    }
}

/// A setting's name, in a column `width` wide; longer, it goes on a second line.
fn name(ui: &mut Ui, text: &str, width: f32) {
    let height = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(egui::vec2(width, height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(width);
        ui.set_max_width(width);
        ui.add(egui::Label::new(text).wrap());
    });
}

/// The pills of a choice.
fn choice(ui: &mut Ui, setting: &Setting, names: &[&str], values: &mut Values) {
    if let Some(k) = crate::ui::pills(ui, names, values.count(setting.key())) {
        values.set(setting, k as f64);
    }
}

/// The box or check of one setting, and its unit.
fn setting_row(ui: &mut Ui, setting: &Setting, values: &mut Values, to_mm: f64, unit: &str) {
    let v = values.get(setting.key());
    match setting.kind() {
        SettingKind::Length { .. } => {
            let mut shown = v / to_mm;
            if crate::ui::number(ui, &mut shown, BOX_WIDTH) {
                values.set(setting, shown * to_mm);
            }
            ui.label(unit);
        }
        SettingKind::Angle { .. } => {
            let mut shown = v;
            if crate::ui::number(ui, &mut shown, BOX_WIDTH) {
                values.set(setting, shown);
            }
            ui.label("°");
        }
        SettingKind::Count { .. } => {
            let mut n = values.count(setting.key());
            if crate::ui::count_box(ui, &mut n, BOX_WIDTH) {
                values.set(setting, n as f64);
            }
        }
        SettingKind::Check => {
            let mut on = values.on(setting.key());
            if ui.checkbox(&mut on, "").changed() {
                values.set(setting, f64::from(u8::from(on)));
            }
        }
        // Drawn by `choice`.
        SettingKind::Choice(_) => {}
    }
}
