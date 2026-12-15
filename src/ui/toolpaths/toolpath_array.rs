//! Copying the visible toolpaths in a grid: the same cuts repeated in rows and columns, to make
//! several of a part from one set of toolpaths. The step between copies is either the distance from
//! one copy to the next, or the gap left between them. With fewer tool changes, each toolpath's
//! copies are cut one after the other (one new toolpath each); otherwise every copy is finished,
//! all its toolpaths, before the next one starts. The toolpaths copied are hidden afterwards, so
//! the first copy (where they were) isn't cut twice.

use crate::cam::toolpath::{self};
use crate::i18n::tr;
use crate::project::toolpaths::{ArrayGrid, MOST_ROWS_OR_COLUMNS};
use crate::project::{Doc, Units};
use crate::ui::app::*;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::drawing::canvas::Camera2d;
use crate::ui::toolpaths::templates::ToolpathToolsState;
use crate::ui::{dialog, theme};
use egui::{Align2, Color32, RichText, Stroke};

#[derive(Clone, Debug)]
pub(crate) struct ArrayForm {
    pub rows: u32,
    pub columns: u32,
    /// The step measured as the gap between copies, rather than from one copy to the next.
    pub gap: bool,
    pub x: f64,
    pub y: f64,
    pub fewer_tool_changes: bool,
    pub name: String,
    pub problem: Option<String>,
}

impl ArrayForm {
    /// The grid it asks for.
    fn grid(&self) -> ArrayGrid {
        ArrayGrid {
            rows: self.rows,
            columns: self.columns,
            gap: self.gap,
            x: self.x,
            y: self.y,
            fewer_tool_changes: self.fewer_tool_changes,
        }
    }
}

impl ToolpathToolsState {
    pub(crate) fn open_array_form(&mut self, doc: &Doc) {
        // A gap of a tenth of the part (10 mm at least, or half an inch) between copies to begin with.
        let least = if doc.job.units == Units::Mm { 10.0 } else { 0.5 };
        let (x, y) = doc.box_of_visible_cuts().map_or((least * 10.0, least * 10.0), |(lo, hi)| {
            let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
            (w + (w / 10.0).max(least), h + (h / 10.0).max(least))
        });
        let round = |v: f64| (v * 10.0).round() / 10.0;
        self.array = Some(ArrayForm {
            rows: 2,
            columns: 2,
            gap: false,
            x: round(x),
            y: round(y),
            fewer_tool_changes: true,
            name: doc.toolpaths.next_array_name(),
            problem: None,
        });
    }

    /// The copies' places on the sheet while the window is open: a box round each.
    pub(crate) fn paint_array_preview(&self, doc: &Doc, camera: &Camera2d, painter: &egui::Painter) {
        let Some(form) = &self.array else { return };
        let Some((lo, hi)) = doc.box_of_visible_cuts() else { return };
        let accent = theme::ACCENT;
        for (k, at) in doc.array_offsets(&form.grid()).iter().enumerate() {
            let a = camera.to_screen([lo[0] + at[0], lo[1] + at[1]]);
            let b = camera.to_screen([hi[0] + at[0], hi[1] + at[1]]);
            let r = egui::Rect::from_two_pos(a, b);
            let colour = if k == 0 { accent } else { Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 160) };
            painter.add(egui::Shape::dashed_line(
                &[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()],
                Stroke::new(1.2, colour),
                6.0,
                4.0,
            ));
            painter.text(
                r.left_top() + egui::vec2(4.0, 3.0),
                Align2::LEFT_TOP,
                format!("{}", k + 1),
                egui::FontId::proportional(11.0),
                colour,
            );
        }
    }
}

impl App {
    pub(crate) fn array_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.machining.tp_tools.array.take() else { return };
        let mut open = true;
        let mut make = false;
        let mut close = false;
        let unit = self.work.doc.job.unit();
        let sources = self.work.doc.visible_toolpaths();
        dialog::tool_window_at(
            tr("Copy Toolpaths in a Grid"),
            "toolpath-array",
            &mut open,
            Align2::RIGHT_TOP,
            self.layout.beside_card(ctx),
        )
        .default_width(340.0)
        .show_fitting(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            crate::ui::icon_caps(ui, crate::ui::icons::Icon::TpProfile, tr("Toolpaths copied (those showing)"));
            if sources.is_empty() {
                ui.label(RichText::new(tr("No visible toolpaths!")).color(theme::WARNING));
            } else {
                for i in &sources {
                    let t = &self.work.doc.toolpaths[*i];
                    ui.label(format!("• {}  ({})", t.op.name, t.op.tool.name));
                }
            }
            ui.separator();
            array_fields(ui, &mut form, unit, sources.len());
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !sources.is_empty(),
                        egui::Button::new(egui::RichText::new(tr("Calculate")).color(theme::ON_ACCENT).strong()).fill(theme::ACCENT),
                    )
                    .clicked()
                {
                    make = true;
                }
                ui.add_space((ui.available_width() - 80.0).max(0.0));
                if crate::ui::wide(ui, tr("Close"), 74.0).clicked() {
                    close = true;
                }
            });
        });
        if make {
            match make_toolpath_array(&mut self.work, &mut self.model3d, &form) {
                Ok(()) => return,
                Err(why) => form.problem = Some(why),
            }
        }
        if open && !close {
            self.machining.tp_tools.array = Some(form);
        }
    }
}

/// Makes the copies, or says why it can't.
fn make_toolpath_array(work: &mut Work, model3d: &mut Model3d, form: &ArrayForm) -> Result<(), String> {
    let sources = work.doc.visible_toolpaths();
    if sources.is_empty() {
        return Err(tr("No visible toolpaths!").into());
    }
    if let Some(fault) = work.doc.machine.height_faults().first() {
        return Err(fault.text().into());
    }
    let empty: Vec<&str> = sources
        .iter()
        .map(|i| &work.doc.toolpaths[*i])
        .filter(|t| toolpath::cuts_of(t.moves(), 0).is_empty())
        .map(|t| t.op.name.as_str())
        .collect();
    if !empty.is_empty() {
        return Err(tf!(
            "These toolpaths have nothing to cut, so they can't be copied:\n\n{}\n\nRecalculate them and try again.",
            empty.join("\n")
        ));
    }
    let offsets = work.doc.array_offsets(&form.grid());
    if offsets.len() < 2 {
        return Err(tr("One row and one column make no copies: ask for more.").into());
    }
    let (dx, dy) = (form.x, form.y);
    let (w, h) = work.doc.box_of_visible_cuts().map_or((0.0, 0.0), |(lo, hi)| (hi[0] - lo[0], hi[1] - lo[1]));
    let overlap = if form.gap { dx < 0.0 || dy < 0.0 } else { (form.columns > 1 && dx.abs() < w) || (form.rows > 1 && dy.abs() < h) };
    let name = if form.name.trim().is_empty() { work.doc.toolpaths.next_array_name() } else { form.name.trim().to_string() };
    work.checkpoint();
    let first_new = work.doc.toolpaths.len();
    let made = work.doc.add_toolpath_array(&form.grid(), &sources, &offsets, &name);
    work.selection.toolpath = Some(first_new);
    model3d.view.reset_preview();
    let toolpaths = tn!(made, "{made} new toolpath", "{made} new toolpaths");
    let mut status = tn!(offsets.len(), "{} copy made in {}.", "{} copies made in {}.", offsets.len(), toolpaths);
    status += " ";
    status += tr("The toolpaths copied are now hidden, so the file won't cut them twice.");
    if overlap {
        status = tf!("{} Careful: the copies overlap.", status);
    }
    work.notices.status = status;
    Ok(())
}

/// The fields of the grid: rows and columns, the step between copies, the order and the name.
fn array_fields(ui: &mut egui::Ui, form: &mut ArrayForm, unit: &str, sources: usize) {
    crate::ui::icon_caps(ui, crate::ui::icons::Icon::BlockCopy, tr("Copies"));
    let whole = |ui: &mut egui::Ui, label: &str, v: &mut u32| {
        ui.horizontal(|ui| {
            ui.add_sized([110.0, 18.0], egui::Label::new(label));
            ui.add(egui::DragValue::new(v).range(1..=MOST_ROWS_OR_COLUMNS).speed(0.1));
        });
    };
    whole(ui, tr("Rows (Y)"), &mut form.rows);
    whole(ui, tr("Columns (X)"), &mut form.columns);
    ui.add_space(2.0);
    if let Some(k) = crate::ui::pictured_pills(ui, &[(None, tr("From copy to copy")), (None, tr("Gap between"))], form.gap as usize) {
        form.gap = k == 1;
    }
    crate::ui::labelled(ui, "X", 30.0, &mut form.x, 70.0, unit);
    crate::ui::labelled(ui, "Y", 30.0, &mut form.y, 70.0, unit);
    ui.separator();
    ui.add_enabled_ui(sources > 1, |ui| {
        ui.checkbox(&mut form.fewer_tool_changes, tr("Fewer tool changes"));
    });
    let says = if sources < 2 {
        tr("One toolpath: its copies are cut one after the other.")
    } else if form.fewer_tool_changes {
        tr("Each toolpath's copies are cut one after the other, in a new toolpath each.")
    } else {
        tr("Each copy is finished before the next starts: a new toolpath for each copy and tool.")
    };
    ui.label(RichText::new(says).size(12.0).color(theme::MUTED()));
    ui.horizontal(|ui| {
        ui.label(tr("Name"));
        ui.add(egui::TextEdit::singleline(&mut form.name).desired_width(240.0));
    });
    if let Some(problem) = &form.problem {
        ui.label(RichText::new(problem).color(theme::ERROR));
    }
}
