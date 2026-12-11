//! The sheet sizes offered when starting a project: the common ones and those kept on this computer.

use crate::i18n::tr;
use crate::project::{Job, Units};
use crate::ui::app::App;
use crate::ui::icon_button;
use crate::ui::icons::Icon;
use egui::{vec2, Align2, Sense, Stroke, Ui};

/// The file the sheet sizes the person keeps are in.
const SHEET_SIZES_FILE: &str = "sheet-sizes.json";

/// A sheet size the person keeps.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct SheetSize {
    pub width: f64,
    pub height: f64,
    pub thickness: f64,
    pub units: Units,
}

impl SheetSize {
    fn of(job: &Job) -> SheetSize {
        SheetSize { width: job.width, height: job.height, thickness: job.thickness, units: job.units }
    }
}

impl App {
    /// The common sheet sizes, and those the person keeps, in a menu: whether one was chosen.
    pub(crate) fn sheet_sizes(&mut self, ui: &mut Ui) -> bool {
        let units = self.work.doc.job.units;
        let kept = self
            .files
            .project_templates
            .sizes
            .get_or_insert_with(|| crate::ui::settings::read_json(SHEET_SIZES_FILE).unwrap_or_default())
            .clone();
        let now = SheetSize::of(&self.work.doc.job);
        let mut chosen: Option<(f64, f64, Option<f64>)> = None;
        let mut keeping = kept.clone();
        ui.menu_button(tr("Common sizes"), |ui| {
            let scale = if units == Units::Mm { 1.0 } else { 25.4 };
            let here: Vec<(usize, &SheetSize)> = kept.iter().enumerate().filter(|(_, s)| s.units == units).collect();
            for (k, s) in &here {
                ui.horizontal(|ui| {
                    let says = [s.width, s.height, s.thickness].map(crate::cam::toolpath::trim).join(" × ");
                    if size_row(ui, s.width * scale, s.height * scale, &says) {
                        chosen = Some((s.width, s.height, Some(s.thickness)));
                    }
                    if icon_button(ui, Icon::Delete, &tf!("Forget {}", says), true, false).clicked() {
                        keeping.remove(*k);
                    }
                });
            }
            if !here.is_empty() {
                ui.separator();
            }
            for (w, h) in common_sizes(units) {
                let says = format!("{} × {}", crate::cam::toolpath::trim(*w), crate::cam::toolpath::trim(*h));
                if size_row(ui, w * scale, h * scale, &says) {
                    chosen = Some((*w, *h, None));
                }
            }
            ui.separator();
            let new = !kept.contains(&now);
            if ui.add_enabled(new, egui::Button::new(tr("Keep this size in the list"))).clicked() {
                keeping.push(now);
            }
        });
        if keeping != kept {
            crate::ui::settings::write_json(SHEET_SIZES_FILE, &keeping);
            self.files.project_templates.sizes = Some(keeping);
        }
        let Some((w, h, t)) = chosen else { return false };
        let job = &mut self.work.doc.job;
        (job.width, job.height) = (w, h);
        job.thickness = t.unwrap_or(job.thickness);
        true
    }
}

/// Sizes boards are often sold or cut in, across then up.
fn common_sizes(units: Units) -> &'static [(f64, f64)] {
    match units {
        Units::Mm => &[
            (300.0, 200.0),
            (400.0, 300.0),
            (600.0, 400.0),
            (610.0, 610.0),
            (800.0, 600.0),
            (1220.0, 610.0),
            (1220.0, 1220.0),
            (2440.0, 1220.0),
            (2500.0, 1250.0),
            (3000.0, 1500.0),
        ],
        Units::Inches => {
            &[(12.0, 8.0), (12.0, 12.0), (24.0, 12.0), (24.0, 24.0), (36.0, 24.0), (48.0, 24.0), (48.0, 48.0), (96.0, 48.0), (120.0, 60.0)]
        }
    }
}

/// A size in the menu: a board drawn to scale (its sides in millimetres), then what it measures.
fn size_row(ui: &mut Ui, w: f64, h: f64, says: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(170.0, 22.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 5.0, crate::ui::theme::BUTTON_HOVER());
    }
    // The largest fills its box; the small ones stay visible.
    let side = |v: f64| (4.0 + 22.0 * (v / 3000.0).clamp(0.0, 1.0).sqrt()) as f32;
    let k = (28.0 / side(w)).min(18.0 / side(h)).min(1.0);
    let board = egui::Rect::from_center_size(r.left_center() + vec2(20.0, 0.0), vec2(side(w), side(h)) * k);
    ui.painter().rect(
        board,
        1.0,
        egui::Color32::from_rgb(214, 160, 104),
        Stroke::new(1.0, egui::Color32::from_rgb(142, 92, 52)),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        r.left_center() + vec2(42.0, 0.0),
        Align2::LEFT_CENTER,
        says,
        egui::FontId::proportional(13.0),
        crate::ui::theme::TEXT(),
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, says));
    if resp.clicked() {
        ui.close();
    }
    resp.clicked()
}
