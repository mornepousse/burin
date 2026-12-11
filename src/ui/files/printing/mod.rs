//! Print Setup and the PDF that File > Print makes.
//!
//! Print Setup is the Windows printer dialog: printer, paper and orientation, kept for the session. The 2D
//! view prints a copy of what the screen shows, and the 3D view a picture of itself.
//! Burin makes a PDF instead, so the setup says what paper the PDF's pages are and how the drawing goes on
//! them: at its real size over as many pages as it takes, or shrunk to one page.

use crate::export::POINTS_PER_MM;
use crate::geom::Path;
use crate::i18n::tr;
use crate::project::Doc;
use crate::project::Units;
use crate::ui::app::{ProjectFiles, Work};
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

impl ProjectFiles {
    pub(crate) fn print_setup_window(&mut self, work: &mut Work, ctx: &egui::Context) {
        if !self.print_setup_open {
            return;
        }
        let mut open = true;
        let (_, points) = if work.doc.job.units == crate::project::Units::Mm { ("mm", 72.0 / 25.4) } else { ("in", 72.0) };
        let job = [work.doc.job.width * points, work.doc.job.height * points];
        dialog::tool_window(ctx, tr("Print Setup"), "print-setup", &mut open).show(ctx, |ui| {
            let setup = &mut self.print_setup;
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
                self.print_setup_open = false;
                self.print_drawing(work, ctx);
            }
        });
        if !open {
            self.print_setup_open = false;
        }
    }

    /// Burin has no printing of its own: the drawing goes to a PDF at its real size, opened in the
    /// system's viewer, which prints it and shows it first.
    pub(in crate::ui) fn print_drawing(&mut self, work: &mut Work, ctx: &egui::Context) {
        let paths = paths_to_export(work);
        if paths.is_empty() {
            work.notices.status = tr("There are no shapes to export.").into();
            return;
        }
        let (_, points) = file_units(&work.doc);
        let bytes = crate::ui::files::printing::pdf(&paths, [work.doc.job.width, work.doc.job.height], points, &self.print_setup);
        if crate::platform::WEB {
            // A page can't open a file of its own: the PDF downloads, to print from there.
            let name = format!("{}.pdf", tr("Drawing"));
            let file = crate::platform::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name(name).save_file();
            match file.map(|f| crate::platform::write(&f, bytes)) {
                Some(Ok(())) => work.notices.status = tr("The drawing downloads as a PDF: print it from there.").into(),
                Some(Err(e)) => work.notices.message = Some(tf!("Could not write {}: {e}", "PDF")),
                None => {}
            }
            return;
        }
        let file = std::env::temp_dir().join(format!("burin-print-{}.pdf", std::process::id()));
        match crate::platform::write(&file, bytes) {
            Ok(()) => {
                let address = file.to_string_lossy().replace('\\', "/").replace(' ', "%20");
                let slash = if address.starts_with('/') { "" } else { "/" };
                ctx.open_url(egui::OpenUrl::new_tab(format!("file://{slash}{address}")));
                work.notices.status = tr("The drawing opens as a PDF, laid out as Print Setup says: print it from there.").into();
            }
            Err(e) => work.notices.message = Some(tf!("Could not write {}: {e}", file.display())),
        }
    }
}

pub(in crate::ui) fn file_units(doc: &Doc) -> (&'static str, f64) {
    if doc.job.units == Units::Mm {
        ("mm", POINTS_PER_MM)
    } else {
        ("in", 72.0)
    }
}

/// The selection, or everything that gets cut if nothing is selected.
pub(in crate::ui) fn paths_to_export(work: &Work) -> Vec<Path> {
    if work.selection.shapes.is_empty() {
        work.doc.vectors.iter().filter(|v| !v.construction).flat_map(|v| v.paths.iter().cloned()).collect()
    } else {
        work.selected_paths()
    }
}
