//! The drawing and the model written out for other programs, and the drawing sent to print.

use crate::export::{ai_text, eps_text, grey_picture, pdf_bytes, stl_bytes, svg_text, POINTS_PER_MM};
use crate::geom::Path;
use crate::i18n::tr;
use crate::project::Units;
use crate::ui::app::*;

impl App {
    fn file_units(&self) -> (&'static str, f64) {
        if self.work.doc.job.units == Units::Mm {
            ("mm", POINTS_PER_MM)
        } else {
            ("in", 72.0)
        }
    }

    /// The selection, or everything that gets cut if nothing is selected.
    fn paths_to_export(&self) -> Vec<Path> {
        if self.work.selection.shapes.is_empty() {
            self.work.doc.vectors.iter().filter(|v| !v.construction).flat_map(|v| v.paths.iter().cloned()).collect()
        } else {
            self.work.selected_paths()
        }
    }

    /// Burin has no printing of its own: the drawing goes to a PDF at its real size, opened in the
    /// system's viewer, which prints it and shows it first.
    pub(in crate::ui) fn print_drawing(&mut self, ctx: &egui::Context) {
        let paths = self.paths_to_export();
        if paths.is_empty() {
            self.work.notices.status = tr("There are no shapes to export.").into();
            return;
        }
        let (_, points) = self.file_units();
        let bytes =
            crate::ui::files::printing::pdf(&paths, [self.work.doc.job.width, self.work.doc.job.height], points, &self.files.print_setup);
        if crate::platform::WEB {
            // A page can't open a file of its own: the PDF downloads, to print from there.
            let name = format!("{}.pdf", tr("Drawing"));
            let file = crate::platform::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name(name).save_file();
            match file.map(|f| crate::platform::write(&f, bytes)) {
                Some(Ok(())) => self.work.notices.status = tr("The drawing downloads as a PDF: print it from there.").into(),
                Some(Err(e)) => self.work.notices.message = Some(tf!("Could not write {}: {e}", "PDF")),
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
                self.work.notices.status = tr("The drawing opens as a PDF, laid out as Print Setup says: print it from there.").into();
            }
            Err(e) => self.work.notices.message = Some(tf!("Could not write {}: {e}", file.display())),
        }
    }

    pub(super) fn export_drawing_as(&mut self, extension: &str) {
        let paths = self.paths_to_export();
        if paths.is_empty() {
            self.work.notices.status = tr("There are no shapes to export.").into();
            return;
        }
        let Some(path) = crate::platform::FileDialog::new()
            .add_filter(tr("Drawing"), &[extension])
            .set_file_name(format!("{}.{extension}", tr("Drawing")))
            .save_file()
        else {
            return;
        };
        let (width, height) = (self.work.doc.job.width, self.work.doc.job.height);
        let (unit, points) = self.file_units();
        let bytes = match extension {
            "svg" => svg_text(&paths, width, height, unit).into_bytes(),
            "eps" => eps_text(&paths, width, height, points).into_bytes(),
            "ai" => ai_text(&paths, points).into_bytes(),
            "pdf" => pdf_bytes(&paths, width, height, points),
            _ => crate::export::dxf_text(&paths).into_bytes(),
        };
        match crate::platform::write(&path, bytes) {
            Ok(()) => self.work.notices.status = tf!("Exported {}", path.display()),
            Err(e) => self.work.notices.message = Some(tf!("Could not write {}: {e}", path.display())),
        }
    }

    fn model_for_export(&mut self) -> Option<crate::model3d::relief::Grid> {
        if self.work.model_dirty {
            self.model3d.refresh_model(&mut self.work);
        }
        self.work.model.clone()
    }

    pub(super) fn export_stl(&mut self) {
        let Some(model) = self.model_for_export() else { return };
        let Some(path) = crate::platform::FileDialog::new().add_filter(tr("3D model"), &["stl"]).set_file_name("model.stl").save_file()
        else {
            return;
        };
        match crate::platform::write(&path, stl_bytes(&model, 1_000_000)) {
            Ok(()) => self.work.notices.status = tf!("Exported {}", path.display()),
            Err(e) => self.work.notices.message = Some(tf!("Could not write {}: {e}", path.display())),
        }
    }

    pub(super) fn export_grey(&mut self) {
        let Some(model) = self.model_for_export() else { return };
        let Some(path) = crate::platform::FileDialog::new().add_filter(tr("Picture"), &["png"]).set_file_name("model.png").save_file()
        else {
            return;
        };
        match grey_picture(&model).save(&path) {
            Ok(()) => self.work.notices.status = tf!("Exported {}", path.display()),
            Err(e) => self.work.notices.message = Some(tf!("Could not write {}: {e}", path.display())),
        }
    }
}
