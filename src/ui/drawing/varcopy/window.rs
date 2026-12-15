//! The Copy with Variables window, section by section.

use super::said::var_copy_said;
use super::VarCopyForm;
use crate::formula::{read_data, text_of_file, DATA_MARK};
use crate::i18n::tr;
use crate::project::series::var_copies::data_names;
use crate::ui::app::*;
use crate::ui::dialog;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::drawing::codes::series::{codes_are_chosen, codes_can_be_one_size, one_size_box, try_one_first};
use crate::ui::theme::{ERROR, MUTED, WARNING};
use egui::{Align2, RichText};

/// What the window's title and edges take of the screen's height.
const ITS_TITLE: f32 = 64.0;

/// The status bar at the bottom of the screen, which the window's buttons must stay above, in points.
const STATUS_BAR: f32 = 24.0;

/// What the part under the fields is thought to take, in points, until it has been measured: more
/// than it ever does, so the window is first drawn shorter than the screen rather than taller.
const GUESS_UNDER: f32 = 400.0;

/// The fields are never squeezed under this height.
const LEAST_FIELDS: f32 = 160.0;

impl App {
    pub(crate) fn var_copy_window(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.shape_windows.var_copy.take() else { return };
        let mut open = true;
        let (mut make, mut close) = (false, false);
        let mut below = f.below;
        let unit = self.work.doc.job.unit();
        // Variables made while the window is open take a step too.
        f.copies.steps.retain(|(name, _)| self.work.doc.variables.iter().any(|v| v.name == *name));
        for v in &self.work.doc.variables {
            if !f.copies.steps.iter().any(|(name, _)| *name == v.name) {
                f.copies.steps.push((v.name.clone(), 0.0));
            }
        }
        // Left of the selection's card, at the top right of the drawing (before the drawing has a
        // place, at the top right of the window).
        let at = self.layout.beside_card(ctx);
        let shown = dialog::tool_window_at(tr("Copy with Variables"), "var-copy", &mut open, Align2::RIGHT_TOP, at)
            .default_width(360.0)
            .show_fitting(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 5.0;
                // On a low screen the fields scroll, and the buttons stay in sight.
                // Measured from where the window starts, not from the top of the screen.
                // Before the part under the fields has been measured, a guess at it: the window is
                // never first drawn taller than the screen, which would push it up for good.
                let under = if f.below > 0.0 { f.below } else { GUESS_UNDER };
                let most = (ctx.content_rect().bottom() - at.y - ITS_TITLE - STATUS_BAR - under).max(LEAST_FIELDS);
                egui::ScrollArea::vertical().max_height(most).min_scrolled_height(most).auto_shrink([false, true]).show(ui, |ui| {
                    var_copy_fields(&self.work, ui, &mut f, unit);
                });
                let top = ui.cursor().top();
                let has_data = !read_data(&f.copies.data, f.copies.titles).1.is_empty();
                var_copy_texts(&self.work, ui, &mut f);
                var_copy_summary(ui, &f, has_data, &f.copies.warnings(&self.work.doc, &self.work.chosen_vectors().collect::<Vec<_>>()));
                ui.horizontal(|ui| {
                    if crate::ui::main_button(ui, tr("Make the copies")).clicked() {
                        make = true;
                    }
                    ui.add_space((ui.available_width() - 80.0).max(0.0));
                    if crate::ui::wide(ui, tr("Close"), 74.0).clicked() {
                        close = true;
                    }
                });
                below = ui.min_rect().bottom() - top;
            });
        // Until the window has found its size and place, it is drawn again.
        let now = (below, shown.map(|s| s.response.rect));
        if now != (f.below, f.place) {
            (f.below, f.place) = now;
            ctx.request_repaint();
        }
        if make {
            match self.make_var_copies(&f) {
                Ok(_) => return,
                Err(why) => f.problem = Some(why),
            }
        }
        if open && !close {
            self.shape_windows.var_copy = Some(f);
        }
    }
}

/// All there is to fill in, section by section.
fn var_copy_fields(work: &Work, ui: &mut egui::Ui, f: &mut VarCopyForm, unit: &str) {
    let data_names = data_names(&work.chosen_vectors().collect::<Vec<_>>());
    ui.label(
        RichText::new(tr("The selected shapes are copied in rows; each copy is worked out with its own values.")).size(12.0).color(MUTED()),
    );
    let has_data = !read_data(&f.copies.data, f.copies.titles).1.is_empty();
    var_copy_how_many(work, ui, f, unit, has_data);
    var_copy_layout_fields(ui, f, unit);
    ui.separator();
    var_copy_steps(work, ui, f);
    ui.separator();
    var_copy_data_fields(ui, f, &data_names);
}

/// How the texts are filled in, and what they will say.
fn var_copy_texts(work: &Work, ui: &mut egui::Ui, f: &mut VarCopyForm) {
    ui.separator();
    ui.checkbox(&mut f.copies.fill_original, tr("Fill in the original too"))
        .on_hover_text(tr("The shapes copied become the first of the series: no {a} or ##name## is left in them."));
    if codes_can_be_one_size(work) {
        one_size_box(ui, &mut f.copies.same_size);
    }
    var_copy_said(work, ui, f);
    if codes_are_chosen(work) {
        try_one_first(ui);
    }
}

/// The grid the copies fill, with the very settings of Copies in a grid: its picture, the size of each, and how many rows and columns.
fn var_copy_how_many(work: &Work, ui: &mut egui::Ui, f: &mut VarCopyForm, unit: &str, has_data: bool) {
    // The grid, with the very settings of Copies in a grid.
    let size = work.selected_bbox().map_or([0.0, 0.0], |(lo, hi)| [hi[0] - lo[0], hi[1] - lo[1]]);
    let shown_rows = if has_data { (f.copies.count() + 1).div_ceil(f.copies.cols.max(1)) } else { f.copies.rows.max(1) };
    crate::ui::panels::copies_grid_preview(ui, shown_rows, f.copies.cols.max(1), f.copies.shift);
    ui.label(
        RichText::new(tf!("Each one is {} × {} {unit}.", crate::cam::toolpath::trim(size[0]), crate::cam::toolpath::trim(size[1])))
            .size(12.0)
            .color(MUTED()),
    );
    crate::ui::icon_caps(ui, crate::ui::icons::Icon::BlockCopy, tr("How many"));
    ui.horizontal(|ui| {
        ui.label(tr("Rows (Y)"));
        // With data the rows come from its lines: the box shows how many it takes.
        if has_data {
            let mut taken = shown_rows;
            ui.add_enabled_ui(false, |ui| crate::ui::count_box(ui, &mut taken, 44.0))
                .response
                .on_hover_text(tr("With data, one copy per line of data: as many rows as that takes."));
        } else {
            crate::ui::count_box(ui, &mut f.copies.rows, 44.0);
        }
        ui.label(tr("Columns"));
        crate::ui::count_box(ui, &mut f.copies.cols, 44.0);
    });
}

/// The step each number variable takes at each copy.
fn var_copy_steps(work: &Work, ui: &mut egui::Ui, f: &mut VarCopyForm) {
    crate::ui::icon_caps(ui, crate::ui::icons::Icon::Variables, tr("Variables at each copy"));
    if f.copies.steps.is_empty() {
        ui.label(RichText::new(tr("The document has no number variables (Edit > Document Variables).")).size(12.0).color(MUTED()));
    }
    for (name, step) in f.copies.steps.iter_mut() {
        let now = work.doc.variables.iter().find(|v| v.name == *name).map_or(0.0, |v| v.value);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{name} = {name} +")).monospace());
            crate::ui::number(ui, step, 56.0);
            ui.label(RichText::new(tf!("(now {})", crate::cam::toolpath::trim(now))).size(11.5).color(MUTED()));
        });
    }
}

/// Which way the copies go, how far apart, and whether they make one group.
fn var_copy_layout_fields(ui: &mut egui::Ui, f: &mut VarCopyForm, unit: &str) {
    crate::ui::icon_caps(ui, crate::ui::icons::Icon::Move, tr("Which way"));
    ui.horizontal(|ui| {
        ui.label(tr("Columns"));
        if let Some(k) =
            crate::ui::pictured_pills(ui, &[(None, tr("To the right")), (None, tr("To the left"))], usize::from(f.copies.copy_left))
        {
            f.copies.copy_left = k == 1;
        }
    });
    ui.horizontal(|ui| {
        ui.label(tr("Rows"));
        if let Some(k) = crate::ui::pictured_pills(ui, &[(None, tr("Upwards")), (None, tr("Downwards"))], usize::from(f.copies.copy_down)) {
            f.copies.copy_down = k == 1;
        }
    });
    crate::ui::icon_caps(ui, crate::ui::icons::Icon::Measure, tr("Spacing"));
    if let Some(k) = crate::ui::pictured_pills(
        ui,
        &[(Some(crate::ui::Pic::GridGap), tr("Gap")), (Some(crate::ui::Pic::GridOffset), tr("Offset"))],
        usize::from(f.copies.use_offset),
    ) {
        f.copies.use_offset = k == 1;
    }
    crate::ui::drawing::xform_copies::grid_spacing_fields(
        ui,
        f.copies.use_offset,
        &mut f.copies.dx,
        &mut f.copies.dy,
        &mut f.copies.shift,
        unit,
    );
    ui.checkbox(&mut f.copies.group, tr("Group Copies"));
}

/// The data the texts are filled from: which column each `##name##` takes, the lines typed in or read from a file.
fn var_copy_data_fields(ui: &mut egui::Ui, f: &mut VarCopyForm, data_names: &[String]) {
    crate::ui::icon_caps(ui, crate::ui::icons::Icon::Text, tr("Texts from data"));
    if data_names.is_empty() {
        ui.label(
            RichText::new(tr(
                "In a selected text, write a column's name between ## (##name##) to fill it from the data; {a} gives a variable's value.",
            ))
            .size(12.0)
            .color(MUTED()),
        );
    } else {
        let (names, _) = read_data(&f.copies.data, f.copies.titles);
        for (k, name) in data_names.iter().enumerate() {
            let found = if f.copies.titles {
                names.iter().position(|n| n == name).map(|c| tf!("column \"{}\"", names[c]))
            } else {
                Some(tf!("column {}", k + 1))
            };
            let says = found.unwrap_or_else(|| tr("no column of that name").to_string());
            ui.label(format!("{DATA_MARK}{name}{DATA_MARK} : {says}"));
        }
    }
    ui.horizontal(|ui| {
        ui.checkbox(&mut f.copies.titles, tr("The first line holds the column names"));
    });
    ui.add(
        egui::TextEdit::multiline(&mut f.copies.data)
            .desired_rows(4)
            .desired_width(330.0)
            .hint_text(tr("name;first name\nMartin;Anne\n..."))
            .font(egui::TextStyle::Monospace),
    );
    if ui.button(tr("Import a CSV file...")).clicked() {
        if let Some(path) = crate::platform::FileDialog::new().add_filter(tr("Data"), &["csv", "txt", "tsv"]).pick_file() {
            match crate::platform::read(&path) {
                Ok(bytes) => f.copies.data = text_of_file(&bytes),
                Err(e) => f.problem = Some(tf!("Could not read {}: {e}", path.display())),
            }
        }
    }
}

/// How many copies would be made, and what stands in the way of making them.
fn var_copy_summary(ui: &mut egui::Ui, f: &VarCopyForm, has_data: bool, warnings: &[String]) {
    let small = |text: String| RichText::new(text).size(11.5).color(MUTED());
    ui.label(
        RichText::new(tn!(
            f.copies.count(),
            "{} copy, beside the shapes copied (the grid's first place)",
            "{} copies, beside the shapes copied (the grid's first place)",
            f.copies.count()
        ))
        .strong(),
    );
    if has_data && f.copies.fill_original {
        ui.label(small(tr("One for each line of data: the shapes copied take the first, their copies the rest.").into()));
    } else if has_data {
        ui.label(small(tn!(
            f.copies.count(),
            "One copy for the {} line of data; the shapes copied stay as they are, with their ##names##.",
            "One copy for each of the {} lines of data; the shapes copied stay as they are, with their ##names##.",
            f.copies.count()
        )));
    }
    // Nothing to vary: say so before copies come out all alike.
    if f.copies.steps.iter().all(|(_, s)| s.abs() < crate::geom::NIL) && read_data(&f.copies.data, f.copies.titles).1.is_empty() {
        ui.label(
            RichText::new(tr("Every step is 0 and there is no data: the copies will all be the same. Give a variable a step."))
                .size(12.0)
                .color(WARNING),
        );
    }
    for said in warnings {
        ui.label(RichText::new(said).size(12.0).color(WARNING));
    }
    if let Some(p) = &f.problem {
        ui.label(RichText::new(p).color(ERROR));
    }
}
