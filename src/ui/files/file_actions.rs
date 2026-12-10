//! Leaving, opening, saving, importing and exporting a drawing: the questions asked and the dialogs.

use crate::geom::{self, Path};
use crate::ui::app::*;
use crate::ui::theme::TEXT;
use crate::ui::*;

/// What a drawing file gave: its shapes, and what there is to say about how they came in.
struct DrawingRead {
    /// The shapes, object by object.
    objects: Vec<Vec<Path>>,
    /// Objects left out because they have no outline to read.
    skipped: usize,
    /// Objects a mask in the file hides in part.
    masked: usize,
    /// What the reader had to say about the file.
    page_note: Option<String>,
    /// The layer each object goes on, when the file names layers.
    layers: Vec<String>,
    /// The pictures an SVG holds.
    pictures: Vec<crate::import::svg::SvgPicture>,
}

impl App {
    /// Something in this project that a reopened file wouldn't have.
    pub(crate) fn has_unsaved_work(&self) -> bool {
        let d = &self.doc;
        self.dirty && !(d.vectors.is_empty() && d.toolpaths.is_empty() && d.components.is_empty() && d.bitmaps.is_empty())
    }

    /// Goes on with this, asking first if unsaved work would be lost.
    pub(crate) fn leave_for(&mut self, leave: Leave) {
        if self.has_unsaved_work() {
            self.leave = Some(leave);
        } else {
            match leave {
                Leave::New => self.new_file(),
                Leave::Open => self.dialog_open(),
                Leave::ToStart => self.close_project(),
                Leave::Recent => self.open_recent_wanted(),
                Leave::Template => self.open_template_wanted(),
                // Closing is only asked about once the window has been told to close.
                Leave::Close => {}
            }
        }
    }

    pub(crate) fn recalc_question(&mut self, ctx: &egui::Context) {
        if !self.stale.ask {
            return;
        }
        let (mut now, mut later) = (false, false);
        let shown = egui::Modal::new(egui::Id::NULL.with("material-changed")).show(ctx, |ui| {
            ui.set_width(350.0);
            bold_sized(ui, crate::i18n::tr("Recalculate the toolpaths?"), 14.0, TEXT());
            ui.add_space(6.0);
            match &self.stale.note {
                Some(note) => ui.label(note.as_str()),
                None => ui.label(crate::i18n::tr(
                    "The material's settings have changed, so all the toolpaths have to be worked out again to be right.",
                )),
            };
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                now = primary(ui, crate::i18n::tr("Recalculate Now"), 120.0).clicked();
                ui.add_space((ui.available_width() - 74.0).max(0.0));
                later = ui.add_sized([74.0, 24.0], egui::Button::new(crate::i18n::tr("Later"))).clicked();
            });
        });
        if now {
            self.stale.ask = false;
            self.stale.note = None;
            self.recalculate_all();
        } else if later || shown.should_close() {
            self.stale.ask = false;
            self.stale.note = None;
            self.stale.all = true;
        }
    }

    pub(crate) fn leave_window(&mut self, ctx: &egui::Context) {
        let Some(leave) = self.leave else { return };
        let (mut save, mut drop_it, mut cancel) = (false, false, false);
        let shown = egui::Modal::new(egui::Id::NULL.with("unsaved-work")).show(ctx, |ui| {
            ui.set_width(350.0);
            bold_sized(ui, crate::i18n::tr("Save your changes first?"), 14.0, TEXT());
            ui.add_space(6.0);
            ui.label(crate::i18n::tr("This project has changes that haven't been saved. They'll be lost if you go on without saving."));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                save = primary(ui, crate::i18n::tr("Save"), 74.0).clicked();
                drop_it = ui.button(crate::i18n::tr("Don't Save")).clicked();
                ui.add_space((ui.available_width() - 74.0).max(0.0));
                cancel = ui.add_sized([74.0, 24.0], egui::Button::new(crate::i18n::tr("Cancel"))).clicked();
            });
        });
        if cancel || shown.should_close() {
            self.leave = None;
        } else if save || drop_it {
            self.leave = None;
            if save {
                self.dialog_save(false);
                // Its file window was closed without choosing, or it couldn't be written.
                if self.dirty {
                    return;
                }
            }
            match leave {
                Leave::New => self.new_file(),
                // The project stays until another has really been opened.
                Leave::Open => self.dialog_open(),
                Leave::ToStart => self.close_project(),
                Leave::Recent => self.open_recent_wanted(),
                Leave::Template => self.open_template_wanted(),
                Leave::Close => {
                    self.dirty = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn dialog_open(&mut self) {
        if let Some(path) = crate::platform::FileDialog::new()
            .add_filter(crate::i18n::tr("Projects"), &["burin", "crv3d", "crv"])
            .add_filter(crate::i18n::tr("Burin project"), &["burin"])
            .add_filter(crate::i18n::tr(".crv3d project"), &["crv3d", "crv"])
            .pick_file()
        {
            if let Err(e) = self.open_path(path) {
                self.message = Some(e);
            }
        }
    }

    pub(crate) fn dialog_save(&mut self, save_as: bool) {
        let target = match (&self.path, save_as) {
            (Some(p), false) => Some(p.clone()),
            _ => crate::platform::FileDialog::new()
                .add_filter(crate::i18n::tr("Burin project"), &["burin"])
                .set_file_name("project.burin")
                .save_file(),
        };
        if let Some(path) = target {
            if let Err(e) = self.save_to(path) {
                self.message = Some(e);
            }
        }
    }

    /// Adds the shapes of a drawing (DXF, SVG, PDF, AI, EPS) or a circuit board's drill or Gerber
    /// file to the job, selected.
    pub(crate) fn import_drawing(&mut self, path: &std::path::Path) -> Result<(), String> {
        // Older drawing files are often in other character sets; only the numbers matter here.
        let bytes = crate::platform::read(path).map_err(|e| tf!("Could not read {}: {e}", path.display()))?;
        let text = String::from_utf8_lossy(&bytes);
        let DrawingRead { objects, skipped, masked, mut page_note, layers, pictures } = self.read_drawing(path, &bytes, &text)?;
        let (objects, dxf_layers, impossible) = sane_objects(objects, layers);
        if objects.is_empty() && pictures.is_empty() {
            return Err(tf!("{} has no lines, curves or shapes this program can read.", path.display()));
        }
        if impossible > 0 {
            page_note = Some(
                [
                    page_note.unwrap_or_default(),
                    tf!("{} shapes with impossible coordinates were left out (the file may be damaged).", impossible),
                ]
                .join(" ")
                .trim()
                .to_string(),
            );
        }
        self.checkpoint();
        self.add_imported(objects, &dxf_layers);
        let skipped = skipped + self.add_svg_pictures(&pictures, path);
        self.view3d = false;
        self.say_imported(path, skipped, masked, page_note);
        Ok(())
    }

    /// Reads the file by its kind: a circuit board, a printed page, an SVG, or else a DXF.
    fn read_drawing(&self, path: &std::path::Path, bytes: &[u8], text: &str) -> Result<DrawingRead, String> {
        let is_svg = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
        let printed = path.extension().is_some_and(|e| ["pdf", "ai", "eps"].iter().any(|x| e.eq_ignore_ascii_case(x)));
        let mut masked = 0;
        let mut page_note = None;
        let mut dxf_layers: Vec<String> = Vec::new();
        let mut pictures = Vec::new();
        let name_text = path.to_string_lossy();
        let board = crate::import::pcbin::is_board_file(&name_text);
        let (objects, skipped) = if board {
            // A board's files each go on layers of their own (by drill size for holes), so they
            // can be cut with different tools and stay lined up with each other.
            let per_mm = if self.doc.job.units == Units::Mm { 1.0 } else { 1.0 / 25.4 };
            let b = crate::import::pcbin::read(&name_text, text, per_mm);
            page_note = (!b.notes.is_empty()).then(|| b.notes.join(" "));
            dxf_layers = b.objects.iter().map(|o| o.0.clone()).collect();
            (b.objects.into_iter().map(|o| o.1).collect::<Vec<_>>(), 0)
        } else if printed {
            let per_inch = if self.doc.job.units == Units::Mm { 25.4 } else { 1.0 };
            let d = crate::import::pdfin::read(bytes, per_inch)?;
            page_note = d.left_out.first().cloned();
            (d.objects, 0)
        } else if is_svg {
            let per_inch = if self.doc.job.units == Units::Mm { 25.4 } else { 1.0 };
            let d = crate::import::svg::read(text, per_inch)?;
            masked = d.masked;
            pictures = d.pictures;
            (d.objects, d.skipped)
        } else {
            // A DXF's layers come in as layers of their own (one of the same name is used); a
            // drawing on one layer only goes on the active one, as before.
            let shapes = crate::import::dxfin::read(text, geom::arc_sag(self.doc.job.units == Units::Mm));
            let mut names: Vec<String> = shapes.iter().map(|s| s.layer.clone()).collect();
            names.sort();
            names.dedup();
            if names.len() > 1 {
                dxf_layers = shapes.iter().map(|s| s.layer.clone()).collect();
            }
            (shapes.into_iter().map(|s| vec![s.path]).collect::<Vec<_>>(), 0)
        };
        Ok(DrawingRead { objects, skipped, masked, page_note, layers: dxf_layers, pictures })
    }

    /// Puts the shapes in the project, each on its layer, and selects them.
    fn add_imported(&mut self, objects: Vec<Vec<Path>>, dxf_layers: &[String]) {
        self.selected.clear();
        for (k, paths) in objects.into_iter().enumerate() {
            let id = self.doc.add_vector(paths, Prim::Free);
            if let Some(name) = dxf_layers.get(k) {
                let layer = match self.doc.layers.iter().position(|l| &l.name == name) {
                    Some(at) => at,
                    None => {
                        self.doc.layers.push(crate::ui::app::Layer::named(name));
                        self.doc.layers.len() - 1
                    }
                };
                if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == id) {
                    v.layer = layer;
                }
            }
            self.selected.push(id);
        }
    }

    /// The status line after an import: what came in and what was left out.
    fn say_imported(&mut self, path: &std::path::Path, skipped: usize, masked: usize, page_note: Option<String>) {
        let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().to_string());
        let mut note = tf!("Imported {name}.");
        if skipped > 0 {
            note += &tf!(" {skipped} objects were left out: text must be converted to outlines first.");
        }
        if masked > 0 {
            note += &tf!(" {masked} objects are hidden in part by a mask in the file: they come in whole.");
        }
        if let Some(said) = page_note {
            note += " ";
            note += &said;
        }
        let (w, h) = (self.doc.job.width, self.doc.job.height);
        let picked = self.chosen_vectors();
        if geom::bbox(picked.flat_map(|v| v.paths.iter()))
            .is_some_and(|(lo, hi)| lo[0] < -1e-6 || lo[1] < -1e-6 || hi[0] > w + geom::NEAR || hi[1] > h + geom::NEAR)
        {
            note += crate::i18n::tr(" Part of it lies outside the job.");
        }
        self.status = note;
    }

    pub(crate) fn dialog_export(&mut self) {
        let paths = if self.selected.is_empty() {
            self.doc.vectors.iter().filter(|v| !v.construction).flat_map(|v| v.paths.iter().cloned()).collect::<Vec<Path>>()
        } else {
            self.selected_paths()
        };
        if paths.is_empty() {
            self.status = crate::i18n::tr("There are no shapes to export.").into();
            return;
        }
        if let Some(path) =
            crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Drawing"), &["dxf"]).set_file_name("shapes.dxf").save_file()
        {
            match crate::platform::write(&path, geom::dxf_write(&paths)) {
                Ok(()) => self.status = tf!("Exported {}", path.display()),
                Err(e) => self.message = Some(tf!("Could not write {}: {e}", path.display())),
            }
        }
    }
}

/// Leaves out the objects with impossible numbers, keeping each one's layer beside it. Says how
/// many were left out.
fn sane_objects(objects: Vec<Vec<Path>>, dxf_layers: Vec<String>) -> (Vec<Vec<Path>>, Vec<String>, usize) {
    // Shapes with impossible numbers (a damaged file) are left out, and said so.
    let mut impossible = 0;
    let (objects, layers): (Vec<Vec<Path>>, Vec<Option<String>>) = objects
        .into_iter()
        .enumerate()
        .filter_map(|(k, paths)| {
            if paths.iter().all(|p| geom::sane(&p.pts)) {
                Some((paths, dxf_layers.get(k).cloned()))
            } else {
                impossible += 1;
                None
            }
        })
        .unzip();
    let dxf_layers: Vec<String> =
        if dxf_layers.is_empty() { Vec::new() } else { layers.into_iter().map(Option::unwrap_or_default).collect() };
    (objects, dxf_layers, impossible)
}
