//! The window that sets the depth of each pass of a toolpath.

use crate::cam::toolpath::{self};
use crate::ui::app::*;
use crate::ui::dialog;
use crate::ui::theme;
use crate::ui::{bold, number, primary};
use egui::{pos2, vec2, Color32, RichText, Sense, Stroke, Ui};

/// The Edit Passes window while it is open.
#[derive(Clone, Debug)]
pub(crate) struct PassesDialog {
    /// Depth of each pass, shallowest first; the last is always the full depth.
    pub list: Vec<f64>,
    pub selected: usize,
    pub depth: f64,
    pub last_on: bool,
    pub last_thickness: f64,
    pub exact: bool,
    pub count: usize,
}

/// What a list of passes looks like after a change: in order, none repeated, ending at full depth.
pub(super) fn tidy_passes(list: &mut Vec<f64>, start: f64, total: f64) {
    list.retain(|d| *d > start + crate::geom::SAME && *d < total - crate::geom::SAME);
    list.push(total);
    list.sort_by(f64::total_cmp);
    list.dedup_by(|a, b| (*a - *b).abs() < crate::geom::SAME);
}

/// Passes from the tool's pass depth: evenly shared, or exact with a shorter last one.
pub(super) fn passes_by_depth(start: f64, total: f64, pass: f64, exact: bool) -> Vec<f64> {
    toolpath::passes_for(total - start, pass, exact).into_iter().map(|d| start + d).collect()
}

pub(super) fn passes_by_count(start: f64, total: f64, count: usize) -> Vec<f64> {
    let count = count.max(1);
    (1..=count).map(|i| start + (total - start) * i as f64 / count as f64).collect()
}

impl App {
    pub(crate) fn open_passes(&mut self, op: &toolpath::Op) {
        let list = toolpath::pass_list(op);
        let count = list.len();
        let depth = list.first().copied().unwrap_or(op.cut_depth);
        self.machining.tp_list.passes_dialog = Some(PassesDialog {
            list,
            selected: 0,
            depth,
            last_on: op.last_thickness > 0.0,
            last_thickness: op.last_thickness,
            exact: op.keep_exact,
            count,
        });
    }

    pub(super) fn passes_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.machining.tp_list.passes_dialog.clone() else { return };
        let RightMode::Op { op, .. } = &self.machining.right else {
            self.machining.tp_list.passes_dialog = None;
            return;
        };
        let (start, total, tool_pass) = (op.start_depth, op.cut_depth, op.tool.pass_depth);
        let unit = self.work.doc.job.unit();
        let mut close = None;
        dialog::modal(crate::i18n::tr("Edit Passes")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.horizontal(|ui| {
                bold(ui, crate::i18n::tr("Total depth"));
                ui.label(format!("{} {unit}", toolpath::trim(total)));
            });
            ui.separator();
            ui.horizontal_top(|ui| {
                pass_bar(ui, &mut d, start, total);
                pass_list(ui, &mut d);
                chosen_pass_fields(ui, &mut d, start, total, unit);
            });
            ui.separator();
            last_pass_row(ui, &mut d, [start, total, tool_pass], unit);
            ui.separator();
            fill_rows(ui, &mut d, [start, total, tool_pass], unit);
            ui.separator();
            ui.horizontal(|ui| {
                if primary(ui, "OK", 74.0).clicked() {
                    close = Some(true);
                }
                ui.add_space((ui.available_width() - 76.0).max(0.0));
                if ui.button(crate::i18n::tr("Cancel")).clicked() {
                    close = Some(false);
                }
            });
        });
        self.close_passes(close, d, [start, total, tool_pass]);
    }

    /// OK puts the list on the toolpath, Cancel drops it; otherwise the window stays for the next frame.
    fn close_passes(&mut self, close: Option<bool>, d: PassesDialog, [start, total, tool_pass]: [f64; 3]) {
        match close {
            Some(keep) => {
                if keep {
                    if let RightMode::Op { op, .. } = &mut self.machining.right {
                        // A list the tool's pass depth gives anyway need not be kept.
                        let auto = passes_by_depth(start, total, tool_pass, false);
                        op.passes = if d.list == auto { Vec::new() } else { d.list.clone() };
                        // So that a later change of depth works out passes the same way.
                        op.last_thickness = if d.last_on { d.last_thickness } else { 0.0 };
                        op.keep_exact = d.exact;
                    }
                }
                self.machining.tp_list.passes_dialog = None;
            }
            None => self.machining.tp_list.passes_dialog = Some(d),
        }
    }
}

/// The piece of wood seen from the side, with a line at each pass.
fn pass_bar(ui: &mut Ui, d: &mut PassesDialog, start: f64, total: f64) {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 170.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, Color32::from_rgb(230, 178, 110));
    p.rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::BLACK), egui::StrokeKind::Inside);
    let y_of = |v: f64| rect.top() + ((v - start) / (total - start).max(crate::geom::SAME)) as f32 * rect.height();
    for (i, v) in d.list.iter().enumerate() {
        let y = y_of(*v);
        let colour = if i == d.selected { Color32::from_rgb(210, 30, 30) } else { Color32::BLACK };
        p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(if i == d.selected { 2.0 } else { 1.0 }, colour));
    }
    let Some(at) = resp.interact_pointer_pos() else { return };
    let depth = start + (((at.y - rect.top()) / rect.height()).clamp(0.0, 1.0) as f64) * (total - start);
    let nearest = (0..d.list.len()).min_by(|a, b| (d.list[*a] - depth).abs().total_cmp(&(d.list[*b] - depth).abs())).unwrap_or(0);
    let near = (y_of(d.list[nearest]) - at.y).abs() < 5.0;
    if resp.double_clicked() {
        if near && nearest + 1 < d.list.len() {
            d.list.remove(nearest);
        } else if !near {
            d.list.push((depth * 1000.0).round() / 1000.0);
            tidy_passes(&mut d.list, start, total);
        }
        d.selected = d.selected.min(d.list.len() - 1);
        d.depth = d.list[d.selected];
    } else if resp.clicked() {
        d.selected = nearest;
        d.depth = d.list[nearest];
    }
}

/// The passes as a list of depths, one chosen.
fn pass_list(ui: &mut Ui, d: &mut PassesDialog) {
    egui::ScrollArea::vertical().id_salt("pass_list").max_height(170.0).min_scrolled_width(62.0).show(ui, |ui| {
        ui.set_width(62.0);
        ui.vertical(|ui| {
            for i in 0..d.list.len() {
                if ui.selectable_label(d.selected == i, toolpath::trim(d.list[i])).clicked() {
                    d.selected = i;
                    d.depth = d.list[i];
                }
            }
        });
    });
}

/// The pass chosen: its depth, and the buttons that change or remove it.
fn chosen_pass_fields(ui: &mut Ui, d: &mut PassesDialog, start: f64, total: f64, unit: &str) {
    ui.vertical(|ui| {
        ui.label(
            RichText::new(crate::i18n::tr("Double click the bar to add or remove a pass. Click it, or the list, to choose one."))
                .size(11.5)
                .color(theme::MUTED()),
        );
        ui.horizontal(|ui| {
            ui.label(tf!("Pass {}", d.selected + 1));
            ui.label(crate::i18n::tr("Depth:"));
            number(ui, &mut d.depth, 54.0);
            ui.label(unit);
        });
        let before = if d.selected == 0 { start } else { d.list[d.selected - 1] };
        ui.label(tf!("From previous: {} {unit}", toolpath::trim((d.depth - before).max(0.0))));
        ui.horizontal(|ui| {
            // The full depth is the job of the form, so the last pass stays.
            if ui.add_enabled(d.selected + 1 < d.list.len(), egui::Button::new(crate::i18n::tr("Delete"))).clicked() {
                d.list.remove(d.selected);
                d.selected = d.selected.min(d.list.len() - 1);
                d.depth = d.list[d.selected];
            }
            if ui.add_enabled(d.selected + 1 < d.list.len(), egui::Button::new(crate::i18n::tr("Apply Depth"))).clicked() {
                let value = d.depth;
                d.list[d.selected] = value;
                tidy_passes(&mut d.list, start, total);
                d.selected = d.list.iter().position(|v| (*v - value).abs() < crate::geom::SAME).unwrap_or(0);
                d.depth = d.list[d.selected];
            }
        });
        if ui.button(crate::i18n::tr("Clear All Passes")).clicked() {
            d.list = vec![total];
            d.selected = 0;
            d.depth = total;
        }
    });
}

/// A last pass of a set thickness.
fn last_pass_row(ui: &mut Ui, d: &mut PassesDialog, [start, total, tool_pass]: [f64; 3], unit: &str) {
    ui.horizontal(|ui| {
        ui.checkbox(&mut d.last_on, crate::i18n::tr("Set Last Pass Thickness"));
        ui.add_enabled_ui(d.last_on, |ui| {
            number(ui, &mut d.last_thickness, 50.0);
            ui.label(unit);
            if ui.button(crate::i18n::tr("Apply Thickness")).clicked() && d.last_thickness > 0.0 && d.last_thickness < total - start {
                d.list = toolpath::passes_with_last(total - start, tool_pass, d.last_thickness).into_iter().map(|v| start + v).collect();
                d.selected = 0;
                d.depth = d.list[0];
            }
        });
    });
}

/// The list filled again: from the tool's pass depth, or as a number of equal passes.
fn fill_rows(ui: &mut Ui, d: &mut PassesDialog, [start, total, tool_pass]: [f64; 3], unit: &str) {
    bold(ui, crate::i18n::tr("Fill the list"));
    let by_depth = passes_by_depth(start, total, tool_pass, d.exact);
    ui.label(
        RichText::new(tn!(
            by_depth.len(),
            "From the tool's pass depth of {} {unit}: {} pass",
            "From the tool's pass depth of {} {unit}: {} passes",
            toolpath::trim(tool_pass),
            by_depth.len()
        ))
        .size(12.0),
    );
    ui.horizontal(|ui| {
        ui.checkbox(&mut d.exact, crate::i18n::tr("Keep exactly to the tool's pass depth"));
        ui.add_space((ui.available_width() - 76.0).max(0.0));
        if ui.button(crate::i18n::tr("Use Tool Depth")).clicked() {
            d.list = by_depth.clone();
            d.selected = 0;
            d.depth = d.list[0];
        }
    });
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr("Number of passes"));
        crate::ui::count_box(ui, &mut d.count, 44.0);
        ui.label(
            RichText::new(tf!("{} {unit} each", toolpath::trim((total - start) / d.count.max(1) as f64))).size(12.0).color(theme::MUTED()),
        );
        ui.add_space((ui.available_width() - 76.0).max(0.0));
        if ui.button(crate::i18n::tr("Use Number")).clicked() {
            d.list = passes_by_count(start, total, d.count);
            d.selected = 0;
            d.depth = d.list[0];
        }
    });
}
