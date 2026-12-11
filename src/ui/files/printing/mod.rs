//! Print Setup and the PDF that File > Print makes.
//!
//! Print Setup is the Windows printer dialog: printer, paper and orientation, kept for the session. The 2D
//! view prints a copy of what the screen shows, and the 3D view a picture of itself.
//! Burin makes a PDF instead, so the setup says what paper the PDF's pages are and how the drawing goes on
//! them: at its real size over as many pages as it takes, or shrunk to one page.

use crate::i18n::tr;
use crate::ui::app::App;
use crate::ui::dialog;

mod paper;
mod pdf;
mod print_setup;
#[cfg(test)]
mod tests;

pub(crate) use paper::Paper;
pub(crate) use pdf::pdf;
pub(crate) use print_setup::PrintSetup;

/// The Print Setup command.
pub(crate) const PRINT_SETUP_COMMAND: u32 = 57606;

/// Room left round each page, where printers often can't print: 10 mm, in points.
const MARGIN_PT: f64 = 10.0 * 72.0 / 25.4;

impl App {
    pub(crate) fn print_setup_window(&mut self, ctx: &egui::Context) {
        if !self.files.print_setup_open {
            return;
        }
        let mut open = true;
        let (_, points) = if self.work.doc.job.units == crate::project::Units::Mm { ("mm", 72.0 / 25.4) } else { ("in", 72.0) };
        let job = [self.work.doc.job.width * points, self.work.doc.job.height * points];
        dialog::tool_window(ctx, tr("Print Setup"), "print-setup", &mut open).show(ctx, |ui| {
            let setup = &mut self.files.print_setup;
            egui::Grid::new("print-setup-grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label(tr("Paper"));
                egui::ComboBox::from_id_salt("print-paper").selected_text(setup.paper.name()).show_ui(ui, |ui| {
                    for paper in Paper::ALL {
                        ui.selectable_value(&mut setup.paper, paper, paper.name());
                    }
                });
                ui.end_row();
                let paper = setup.paper != Paper::JobSize;
                ui.label(tr("Orientation"));
                ui.add_enabled_ui(paper, |ui| {
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut setup.landscape, false, tr("Portrait"));
                        ui.radio_value(&mut setup.landscape, true, tr("Landscape"));
                    });
                });
                ui.end_row();
                ui.label(tr("Scale"));
                ui.add_enabled_ui(paper, |ui| {
                    ui.vertical(|ui| {
                        ui.radio_value(&mut setup.fit, false, tr("Real size, over several pages"));
                        ui.radio_value(&mut setup.fit, true, tr("Shrink to one page"));
                    });
                });
                ui.end_row();
            });
            ui.add_space(6.0);
            let layout = setup.layout(job);
            let note = if setup.paper == Paper::JobSize {
                tr("One page the size of the job, at its real size.").to_string()
            } else if setup.fit {
                tf!("One page, at {}% of the real size.", (layout.scale * 1000.0).round() / 10.0)
            } else {
                tf!(
                    "{} pages, {} across and {} up. Each is marked with where it goes.",
                    layout.across * layout.up,
                    layout.across,
                    layout.up
                )
            };
            ui.label(egui::RichText::new(note).color(crate::ui::theme::MUTED()));
            ui.add_space(4.0);
            if ui.button(tr("Print...")).clicked() {
                self.files.print_setup_open = false;
                self.print_drawing(ctx);
            }
        });
        if !open {
            self.files.print_setup_open = false;
        }
    }
}
