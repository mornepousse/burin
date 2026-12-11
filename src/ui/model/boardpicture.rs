//! Choosing how the board looks in the 3D view: a wood, a plain colour, or a photo of the real wood.
//! A copy of each photo is kept with the settings, to be chosen again in another project.

use crate::i18n::tr;
use crate::project::pictures::{BoardPicture, OWN_LOOK};
use crate::project::MATERIALS;
use crate::ui::app::App;
use egui::Ui;
use std::path::PathBuf;

/// The folder, among the settings, of the pictures used.
const PICTURES_FOLDER: &str = "boards";

impl App {
    /// The picture the board is shown with, when its look is one.
    pub(super) fn board_picture(&self, look: Option<usize>) -> Option<&BoardPicture> {
        self.work.doc.job.picture.as_ref().filter(|_| look == Some(OWN_LOOK))
    }

    /// Chooses how the board looks: a wood, a plain colour or a picture. `carved` is for the carve
    /// preview, else for the model.
    pub(crate) fn look_choice(&mut self, ui: &mut Ui, carved: bool) {
        let plain = if carved { tr("Solid Material") } else { tr("Solid Color") };
        let before = if carved { self.work.doc.job.preview_material } else { self.work.doc.job.material };
        let mut look = before;
        let name = self.work.doc.job.look_name(look, plain);
        let mut chosen: Option<PathBuf> = None;
        egui::ComboBox::from_id_salt(("board look", carved)).selected_text(name).width(130.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut look, None, plain);
            for (i, m) in MATERIALS.iter().enumerate() {
                ui.selectable_value(&mut look, Some(i), tr(m.0));
            }
            ui.separator();
            let own = self.work.doc.job.picture.as_ref().map(|p| p.name.clone());
            if let Some(name) = &own {
                ui.selectable_value(&mut look, Some(OWN_LOOK), name);
            }
            for (name, file) in kept() {
                if own.as_ref() != Some(&name) && ui.selectable_label(false, &name).clicked() {
                    chosen = Some(file);
                }
            }
            if !crate::platform::WEB && ui.selectable_label(false, tr("A picture of your own...")).clicked() {
                chosen = crate::platform::FileDialog::new().add_filter(tr("Picture"), &crate::ui::files::importing::PICTURES).pick_file();
            }
        });
        if look.is_none() {
            ui.color_edit_button_srgb(&mut self.work.doc.job.solid);
        }
        if look != before {
            self.set_look(look, carved);
        }
        if let Some(file) = chosen {
            if let Err(why) = self.look_like_picture(&file, carved) {
                self.work.notices.message = Some(why);
            }
        }
    }

    fn set_look(&mut self, look: Option<usize>, carved: bool) {
        *(if carved { &mut self.work.doc.job.preview_material } else { &mut self.work.doc.job.material }) = look;
        self.work.dirty = true;
    }

    /// How wide the board's picture is on it, when it looks like one.
    pub(crate) fn look_width(&mut self, ui: &mut Ui, carved: bool) {
        let look = if carved { self.work.doc.job.preview_material } else { self.work.doc.job.material };
        if look != Some(OWN_LOOK) {
            return;
        }
        let unit = self.work.doc.job.unit();
        if let Some(p) = &mut self.work.doc.job.picture {
            let was = p.wide;
            if crate::ui::labelled(ui, tr("One picture covers"), 0.0, &mut p.wide, 60.0, unit) {
                self.work.dirty = true;
            }
            if !(p.wide.is_finite() && p.wide > 0.0) {
                p.wide = was;
            }
        }
    }

    /// Makes the board look like a picture, as wide as the board to start with.
    pub(crate) fn look_like_picture(&mut self, file: &std::path::Path, carved: bool) -> Result<(), String> {
        let bytes = crate::platform::read(file).map_err(|e| tf!("Could not read this picture: {e}"))?;
        let name = file.file_stem().map_or_else(String::new, |n| n.to_string_lossy().to_string());
        let picture = BoardPicture::of(name, &bytes, self.work.doc.job.width)?;
        keep(&picture);
        self.work.checkpoint();
        self.work.doc.job.picture = Some(picture);
        self.set_look(Some(OWN_LOOK), carved);
        Ok(())
    }
}

/// The pictures used before, by name.
fn kept() -> Vec<(String, PathBuf)> {
    if crate::platform::WEB || cfg!(test) {
        return Vec::new();
    }
    let Some(entries) = crate::ui::settings::folder().and_then(|f| std::fs::read_dir(f.join(PICTURES_FOLDER)).ok()) else {
        return Vec::new();
    };
    let mut out: Vec<(String, PathBuf)> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| crate::ui::files::importing::ending(p) == "jpg")
        .filter_map(|p| Some((p.file_stem()?.to_string_lossy().to_string(), p)))
        .collect();
    out.sort();
    out
}

/// Keeps a picture with the settings, for other projects.
fn keep(p: &BoardPicture) {
    let (Some(folder), Some(bytes)) = (crate::ui::settings::folder().map(|f| f.join(PICTURES_FOLDER)), &p.data) else { return };
    if crate::platform::WEB || cfg!(test) {
        return;
    }
    // Only letters, digits and the like in the file's name.
    let name: String = p.name.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
    let file = folder.join(format!("{}.jpg", name.trim()));
    let written = crate::platform::create_folder(&folder).and_then(|()| crate::platform::write(file, bytes.as_slice()));
    if let Err(e) = written {
        crate::ui::settings::tell("boards", tf!("Burin can't keep this picture for other projects ({}).", e));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_goes_in_the_project() {
        let mut a = crate::ui::ui_tests::new_job();
        let file = std::env::temp_dir().join(format!("burin-board-{}.png", std::process::id()));
        image::RgbImage::from_pixel(3000, 1000, image::Rgb([120, 80, 40])).save(&file).unwrap();
        a.look_like_picture(&file, true).unwrap();
        assert_eq!(a.work.doc.job.preview_material, Some(OWN_LOOK));
        let text = a.work.doc.to_text().unwrap();
        let back = crate::project::Doc::from_text(&text).unwrap_or_else(|_| panic!("it opens again"));
        let img = back.job.picture.as_ref().and_then(BoardPicture::image).unwrap();
        assert_eq!((img.w, img.h), (1200, 400));
        assert_eq!(back.job.picture.as_ref().map(|p| p.wide), Some(10.0));
        std::fs::write(&file, "not a picture").unwrap();
        assert!(a.look_like_picture(&file, true).is_err());
        let _ = std::fs::remove_file(&file);
    }
}
