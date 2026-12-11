//! The plates window: the sizes, and the data that fills the plates.

use super::PlatesForm;
use crate::formula::{first_line, text_of_file, Separator};
use crate::i18n::tr;
use crate::project::series::plates::{counted, Fill};
use crate::ui::app::*;
use crate::ui::drawing::codes::series::{one_size_box, try_one_first};
use egui::{Align2, RichText};

impl App {
    pub(crate) fn plates_window(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.shape_windows.plates.take() else { return };
        let unit = self.work.doc.job.unit();
        let plate = self.plate_size();
        let mut open = true;
        let mut make = false;
        egui::Window::new(tr("Plates from Data"))
            .id(egui::Id::unique("plates"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(720.0)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                ui.columns(2, |cols| {
                    self.plates_sizes(&mut cols[0], &mut f, plate, unit);
                    make = self.plates_data(&mut cols[1], &mut f);
                });
            });
        let mut made = false;
        if make {
            match self.make_plates(&f) {
                Ok(()) => made = true,
                Err(why) => f.problem = Some(why),
            }
        }
        if open && !made {
            self.shape_windows.plates = Some(f);
        }
    }

    /// The left column: the sizes, the margins, the gaps and how many plates.
    fn plates_sizes(&mut self, ui: &mut egui::Ui, f: &mut PlatesForm, plate: [f64; 2], unit: &str) {
        ui.label(RichText::new(tr("Material size")).strong());
        ui.label(format!(
            "{} × {} {unit}",
            crate::cam::toolpath::trim(self.work.doc.job.width),
            crate::cam::toolpath::trim(self.work.doc.job.height)
        ));
        ui.label(RichText::new(tr("Plate size (the selected design)")).strong());
        ui.label(format!("{} × {} {unit}", crate::cam::toolpath::trim(plate[0]), crate::cam::toolpath::trim(plate[1])));
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Margins")).strong());
        ui.checkbox(&mut f.equal_margins, tr("Equal margins"));
        let names = [tr("Top"), tr("Left"), tr("Right"), tr("Bottom")];
        for (k, name) in names.iter().enumerate() {
            if f.equal_margins && k > 0 {
                continue;
            }
            ui.horizontal(|ui| {
                ui.label(if f.equal_margins { tr("All sides") } else { name });
                crate::ui::number(ui, &mut f.plates.margins[k], 60.0);
                ui.label(unit);
            });
        }
        if f.equal_margins {
            f.plates.margins = [f.plates.margins[0]; 4];
        }
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Gap between plates")).strong());
        ui.horizontal(|ui| {
            ui.label(tr("Across"));
            crate::ui::number(ui, &mut f.plates.gaps[0], 54.0);
            ui.label(tr("Up and down"));
            crate::ui::number(ui, &mut f.plates.gaps[1], 54.0);
            ui.label(unit);
        });
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Number of plates")).strong());
        ui.checkbox(&mut f.plates.auto_count, tr("As many as fit"));
        let sheet = [self.work.doc.job.width, self.work.doc.job.height];
        let (across, down, _) = f.plates.layout(sheet, plate, 0);
        if f.plates.auto_count {
            (f.plates.across, f.plates.down) = (across, down);
        }
        ui.add_enabled_ui(!f.plates.auto_count, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Across"));
                crate::ui::count_box(ui, &mut f.plates.across, 40.0);
                ui.label(tr("Down"));
                crate::ui::count_box(ui, &mut f.plates.down, 40.0);
            });
        });
        let count = f.plates.count(sheet, plate);
        let per_sheet = (f.plates.across * f.plates.down).max(1);
        let sheets = count.div_ceil(per_sheet).max(1);
        let plates = tn!(count, "{count} plate", "{count} plates");
        let sheets = tn!(sheets, "{sheets} sheet", "{sheets} sheets");
        ui.label(RichText::new(tf!("{plates}, on {sheets}.")).color(crate::ui::theme::MUTED()));
    }

    /// The right column: the data, what each text becomes, and the button. Says whether the plates are to be made.
    fn plates_data(&mut self, ui: &mut egui::Ui, f: &mut PlatesForm) -> bool {
        let mut make = false;
        ui.label(RichText::new(tr("Data to engrave")).strong());
        ui.add(
            egui::TextEdit::multiline(&mut f.plates.data)
                .desired_rows(6)
                .desired_width(f32::INFINITY)
                .hint_text(tr("One plate per line, values separated as chosen below.")),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Separator"));
            for (s, name) in [
                (Separator::Comma, tr("Comma")),
                (Separator::Tab, tr("Tab")),
                (Separator::Semicolon, tr("Semicolon")),
                (Separator::Space, tr("Space")),
            ] {
                ui.radio_value(&mut f.plates.separator, s, name);
            }
        });
        self.plates_import_row(ui, f);
        let (names, rows) = f.plates.rows();
        ui.label(RichText::new(tf!("Lines of data: {}", rows.len())).color(crate::ui::theme::MUTED()));
        ui.add_space(6.0);
        ui.label(RichText::new(tr("What each text becomes")).strong());
        if f.plates.texts.is_empty() {
            ui.label(RichText::new(tr("The selected design has no text: every plate is the same.")).color(crate::ui::theme::MUTED()));
        }
        let chosen = f.chosen_text.min(f.plates.texts.len().saturating_sub(1));
        for (k, (_, now, _)) in f.plates.texts.iter().enumerate() {
            if ui.selectable_label(k == chosen, format!("“{now}”")).clicked() {
                f.chosen_text = k;
            }
        }
        if let Some((_, _, fill)) = f.plates.texts.get_mut(chosen) {
            plate_fill_fields(ui, fill, &names);
        }
        ui.add_space(8.0);
        if self.codes_can_be_one_size() {
            one_size_box(ui, &mut f.plates.same_size);
        }
        if self.codes_are_chosen() {
            try_one_first(ui);
        }
        if let Some(why) = &f.problem {
            ui.label(RichText::new(why).color(crate::ui::theme::ERROR));
        }
        if ui
            .add_enabled(
                !self.work.selection.shapes.is_empty(),
                egui::Button::new(RichText::new(tr("Make the Plates")).strong().color(crate::ui::theme::ON_ACCENT))
                    .fill(crate::ui::theme::ACCENT),
            )
            .clicked()
        {
            make = true;
        }
        make
    }

    /// Whether the first line names the columns, and the button that reads the data from a file.
    fn plates_import_row(&mut self, ui: &mut egui::Ui, f: &mut PlatesForm) {
        ui.horizontal(|ui| {
            ui.checkbox(&mut f.plates.titles, tr("First line = column names"));
            if ui.button(tr("Import from a file...")).clicked() {
                if let Some(path) = crate::platform::FileDialog::new().add_filter(tr("Data"), &["csv", "txt", "tsv"]).pick_file() {
                    match crate::platform::read(&path) {
                        Ok(bytes) => {
                            f.plates.data = text_of_file(&bytes);
                            let first = first_line(&f.plates.data);
                            if Separator::Tab.is_in(first) {
                                f.plates.separator = Separator::Tab;
                            } else if Separator::Semicolon.is_in(first) && !Separator::Comma.is_in(first) {
                                f.plates.separator = Separator::Semicolon;
                            }
                        }
                        Err(e) => self.work.notices.message = Some(tf!("Could not read {}: {e}", path.display())),
                    }
                }
            }
        });
    }
}

/// What the chosen text becomes on each plate: unchanged, a column of the data, or a counter.
fn plate_fill_fields(ui: &mut egui::Ui, fill: &mut Fill, names: &[String]) {
    let label = match fill {
        Fill::Same => tr("Unchanged").to_string(),
        Fill::Column(c) => tf!("Column {}", names.get(*c).cloned().unwrap_or_else(|| (*c + 1).to_string())),
        Fill::Counter { .. } => tr("Counter").to_string(),
    };
    egui::ComboBox::from_id_salt("plate-fill").selected_text(label).show_ui(ui, |ui| {
        ui.selectable_value(fill, Fill::Same, tr("Unchanged"));
        for (c, name) in names.iter().enumerate() {
            ui.selectable_value(fill, Fill::Column(c), tf!("Column {}", name));
        }
        if !matches!(fill, Fill::Counter { .. }) && ui.selectable_label(false, tr("Counter")).clicked() {
            *fill = Fill::Counter { start: 1.0, step: 1.0, digits: 1, decimals: 0 };
        }
    });
    if let Fill::Counter { start, step, digits, decimals } = fill {
        counter_fields(ui, start, step, digits, decimals);
    }
}

/// The settings of a counter: where it starts, its step, its digits, and what the first plates get.
fn counter_fields(ui: &mut egui::Ui, start: &mut f64, step: &mut f64, digits: &mut usize, decimals: &mut usize) {
    ui.horizontal(|ui| {
        ui.label(tr("Start"));
        crate::ui::number(ui, start, 50.0);
        ui.label(crate::i18n::tr_in("of a counter", "Step"));
        crate::ui::number(ui, step, 50.0);
    });
    ui.horizontal(|ui| {
        ui.label(tr("Digits"));
        crate::ui::count_box(ui, digits, 30.0);
        ui.label(tr("Decimals"));
        crate::ui::count_box(ui, decimals, 30.0);
        *digits = (*digits).clamp(1, 12);
        *decimals = (*decimals).min(6);
    });
    ui.label(
        RichText::new(tf!(
            "First plates: {}, {}, {}",
            counted(*start, *step, *digits, *decimals, 0),
            counted(*start, *step, *digits, *decimals, 1),
            counted(*start, *step, *digits, *decimals, 2)
        ))
        .color(crate::ui::theme::MUTED()),
    );
}
