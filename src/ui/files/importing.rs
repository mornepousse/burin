//! Bringing files into the job: whatever they are, from one button or dropped on the window.

use crate::i18n::tr;
use crate::ui::app::{App, LeftForm};
use std::path::{Path, PathBuf};

/// The pictures Burin reads, by the ends of their names.
pub(crate) const PICTURES: [&str; 5] = ["png", "jpg", "jpeg", "bmp", "webp"];

/// The drawings, circuit boards apart: vector metafiles, plotter and cutter files, laser cutters'
/// projects and embroidery stitches among them.
const DRAWINGS: [&str; 16] =
    ["svg", "svgz", "dxf", "pdf", "ai", "eps", "wmf", "emf", "plt", "hpgl", "hgl", "lbrn", "lbrn2", "dst", "pes", "pec"];

/// The 3D models.
pub(crate) const MODELS: [&str; 3] = ["stl", "obj", "3mf"];

/// Fonts, and those packed for web pages.
pub(crate) const FONTS: [&str; 6] = ["ttf", "otf", "ttc", "otc", "woff", "woff2"];

/// Toolpaths made by other programs.
const TOOLPATHS: [&str; 6] = ["nc", "gcode", "ngc", "tap", "txt", "cnc"];

impl App {
    /// The one import button: any file Burin reads, several at once.
    pub(crate) fn dialog_import(&mut self) {
        let boards = [crate::import::pcbin::DRILL_ENDINGS, crate::import::pcbin::GERBER_ENDINGS].concat();
        let clip = [crate::ui::model::modeltools::CLIP3D_EXTENSION];
        let all = [&DRAWINGS[..], &PICTURES, &MODELS, &clip, &FONTS, &boards].concat();
        let drawings = [&DRAWINGS[..], &boards].concat();
        let models = [&MODELS[..], &clip].concat();
        // In the web version the file comes back through `open_picked`, a moment later.
        self.drawing.pictures.placing = true;
        let Some(files) = crate::platform::FileDialog::new()
            .add_filter(tr("All that can be imported"), &all)
            .add_filter(tr("Drawings"), &drawings)
            .add_filter(tr("Pictures"), &PICTURES)
            .add_filter(tr("3D models"), &models)
            .add_filter(tr("Fonts"), &FONTS)
            .pick_files()
        else {
            return;
        };
        self.drawing.pictures.placing = false;
        self.import_files(&files);
    }

    /// Brings files into the job, one after the other. What's wrong with any of them is said.
    pub(crate) fn import_files(&mut self, files: &[PathBuf]) {
        self.files.import_notice.clear();
        let mut wrong: Vec<String> = Vec::new();
        for path in files {
            if let Err(why) = self.import_file(path) {
                if !wrong.contains(&why) {
                    wrong.push(why);
                }
            }
        }
        if !wrong.is_empty() {
            self.work.notices.message = Some(wrong.join("\n\n"));
        }
    }

    /// Brings one file into the job: shapes, a picture on the drawing, a 3D model, 3D clipart, or the
    /// toolpaths of another program.
    fn import_file(&mut self, path: &Path) -> Result<(), String> {
        let end = ending(path);
        let end = end.as_str();
        let name = || path.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string());
        // A project never saved takes the name of the first file brought into it.
        if self.work.path.is_none() && self.files.came_from.is_none() {
            self.files.came_from = crate::ui::files::project_io::opening::file_stem(path);
        }
        if DRAWINGS.contains(&end) || crate::import::pcbin::is_board_file(&format!("x.{end}")) {
            self.import_drawing(path)
        } else if PICTURES.contains(&end) {
            self.drawing.pictures.import_bitmap(&mut self.work, &mut self.layout, path).map_err(|why| tf!("{}: {}", name(), why))
        } else if MODELS.contains(&end) {
            self.drawing.in_hand.form.open_model_file(&mut self.work, &mut self.layout, path)
        } else if end == crate::ui::model::modeltools::CLIP3D_EXTENSION {
            self.model3d.import_3d_clipart(&mut self.work, path)
        } else if FONTS.contains(&end) {
            self.drawing.in_hand.form.import_font(&mut self.work, path)
        } else if TOOLPATHS.contains(&end) {
            let bytes = crate::platform::read(path).map_err(|e| tf!("Could not open {}: {e}", path.display()))?;
            let text = String::from_utf8_lossy(&bytes);
            // Some board programs give their drill files these endings.
            if crate::import::pcbin::is_drill_text(&text) {
                return self.import_drawing(path);
            }
            self.machining.import_toolpath(&mut self.work, &mut self.layout, &name(), &text)
        } else {
            Err(tf!("Burin can't import {}.", name()))
        }
    }

    /// A file chosen in the web version's picker, or dropped on its page: opened by what kind it is,
    /// as the menu that asked for it would have.
    pub(crate) fn open_picked(&mut self, path: PathBuf) {
        let end = ending(&path);
        let placing = std::mem::take(&mut self.drawing.pictures.placing);
        let result = match end.as_str() {
            "burin" | "crv3d" | "crv" => {
                self.files.recent_wanted = Some(path);
                self.leave_for(crate::ui::form_types::Leave::Recent);
                Ok(())
            }
            // Unless it was asked for on the drawing, a picture becomes a relief.
            e if PICTURES.contains(&e) && !placing && !matches!(self.drawing.in_hand.form, LeftForm::Trace(_)) => {
                match crate::project::pictures::Image::load(&path) {
                    Ok(img) => {
                        self.drawing.in_hand.form.open_relief_picture(
                            &self.work.doc.job,
                            &mut self.layout,
                            crate::ui::model::relief_import::short_name(&path),
                            &img,
                        );
                        Ok(())
                    }
                    Err(why) => Err(why),
                }
            }
            "pp" => {
                self.machining.machine_files.report_loaded_posts(&mut self.work.notices, vec![path]);
                Ok(())
            }
            _ => self.import_file(&path),
        };
        if let Err(why) = result {
            self.work.notices.message = Some(why);
        }
    }
}

/// The end of a file's name, in small letters.
pub(crate) fn ending(path: &Path) -> String {
    path.extension().map_or(String::new(), |e| e.to_string_lossy().to_ascii_lowercase())
}
