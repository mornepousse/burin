//! A picture of the person's own as the look of the board in the 3D view: a photo of the real wood.
//! It goes in the project; a copy is kept with the settings, to be chosen again in another project.

use crate::i18n::tr;
use crate::ui::app::{App, Job, MATERIALS};
use crate::ui::drawing::bitmap::{own_bytes, Image};
use egui::Ui;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

/// The look of a board that's its own picture, after those of `MATERIALS`.
const OWN_LOOK: usize = MATERIALS.len();
/// The longest side kept of a picture, in pixels: enough for a board on the screen.
const MOST_PIXELS: u32 = 1200;
/// The folder, among the settings, of the pictures used.
const PICTURES_FOLDER: &str = "boards";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct BoardPicture {
    pub name: String,
    #[serde(default, with = "own_bytes")]
    pub data: Option<Arc<Vec<u8>>>,
    /// How wide one picture is on the board. Beyond, it goes on mirrored, with no seam.
    pub wide: f64,
}

impl BoardPicture {
    pub(super) fn key(&self) -> (usize, u64) {
        (self.data.as_ref().map_or(0, |d| Arc::as_ptr(d) as usize), self.wide.to_bits())
    }

    pub(super) fn image(&self) -> Option<Image> {
        Image::decode(self.data.as_ref()?).ok()
    }

    /// The picture from a file, made small enough to go in a project.
    fn of(name: String, bytes: &[u8], wide: f64) -> Result<BoardPicture, String> {
        let read = image::load_from_memory(bytes).map_err(|e| tf!("Could not read this picture: {e}"))?;
        let small = if read.width().max(read.height()) > MOST_PIXELS { read.thumbnail(MOST_PIXELS, MOST_PIXELS) } else { read };
        let mut out = std::io::Cursor::new(Vec::new());
        small.to_rgb8().write_to(&mut out, image::ImageFormat::Jpeg).map_err(|e| tf!("Could not read this picture: {e}"))?;
        Ok(BoardPicture { name, data: Some(Arc::new(out.into_inner())), wide })
    }
}

/// What tells a board's picture from another: its bytes, and its width.
pub(super) type BoardKey = Option<(usize, u64)>;

/// The colour of a board's picture at a place, its first copy's bottom left corner at 0, 0.
pub(super) fn board_colour(img: &Image, wide: f32, x: f32, y: f32) -> [f32; 3] {
    let tall = wide * img.h as f32 / img.w as f32;
    // There and back again, from 0 to 1.
    let fold = |t: f32| {
        let t = t.rem_euclid(2.0);
        if t > 1.0 {
            2.0 - t
        } else {
            t
        }
    };
    let (u, v) = (fold(x / wide) * (img.w - 1) as f32, (1.0 - fold(y / tall)) * (img.h - 1) as f32);
    let (ix, iy) = (u as usize, v as usize);
    let (jx, jy) = ((ix + 1).min(img.w - 1), (iy + 1).min(img.h - 1));
    let (tx, ty) = (u - ix as f32, v - iy as f32);
    let at = |x: usize, y: usize| img.pixel(x, y);
    let (a, b, c, d) = (at(ix, iy), at(jx, iy), at(ix, jy), at(jx, jy));
    std::array::from_fn(|k| (a[k] * (1.0 - tx) + b[k] * tx) * (1.0 - ty) + (c[k] * (1.0 - tx) + d[k] * tx) * ty)
}

impl Job {
    /// The name of a look, and whether it's the board's own picture.
    fn look_name(&self, look: Option<usize>, plain: &'static str) -> String {
        match (look, &self.picture) {
            (Some(k), Some(p)) if k >= OWN_LOOK => p.name.clone(),
            (Some(k), _) => tr(MATERIALS[k.min(MATERIALS.len() - 1)].0).into(),
            (None, _) => plain.into(),
        }
    }
}

impl App {
    /// The picture the board is shown with, when its look is one.
    pub(super) fn board_picture(&self, look: Option<usize>) -> Option<&BoardPicture> {
        self.doc.job.picture.as_ref().filter(|_| look == Some(OWN_LOOK))
    }

    /// Chooses how the board looks: a wood, a plain colour or a picture. `carved` is for the carve
    /// preview, else for the model.
    pub(crate) fn look_choice(&mut self, ui: &mut Ui, carved: bool) {
        let plain = if carved { tr("Solid Material") } else { tr("Solid Color") };
        let before = if carved { self.doc.job.preview_material } else { self.doc.job.material };
        let mut look = before;
        let name = self.doc.job.look_name(look, plain);
        let mut chosen: Option<PathBuf> = None;
        egui::ComboBox::from_id_salt(("board look", carved)).selected_text(name).width(130.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut look, None, plain);
            for (i, m) in MATERIALS.iter().enumerate() {
                ui.selectable_value(&mut look, Some(i), tr(m.0));
            }
            ui.separator();
            let own = self.doc.job.picture.as_ref().map(|p| p.name.clone());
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
            ui.color_edit_button_srgb(&mut self.doc.job.solid);
        }
        if look != before {
            self.set_look(look, carved);
        }
        if let Some(file) = chosen {
            if let Err(why) = self.look_like_picture(&file, carved) {
                self.message = Some(why);
            }
        }
    }

    fn set_look(&mut self, look: Option<usize>, carved: bool) {
        *(if carved { &mut self.doc.job.preview_material } else { &mut self.doc.job.material }) = look;
        self.dirty = true;
    }

    /// How wide the board's picture is on it, when it looks like one.
    pub(crate) fn look_width(&mut self, ui: &mut Ui, carved: bool) {
        let look = if carved { self.doc.job.preview_material } else { self.doc.job.material };
        if look != Some(OWN_LOOK) {
            return;
        }
        let unit = self.doc.job.unit();
        if let Some(p) = &mut self.doc.job.picture {
            let was = p.wide;
            if crate::ui::labelled(ui, tr("One picture covers"), 0.0, &mut p.wide, 60.0, unit) {
                self.dirty = true;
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
        let picture = BoardPicture::of(name, &bytes, self.doc.job.width)?;
        keep(&picture);
        self.checkpoint();
        self.doc.job.picture = Some(picture);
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
    fn a_board_looks_like_its_picture_mirrored_beyond_it() {
        // Two pixels: black on the left, white on the right.
        let img = Image { w: 2, h: 1, rgba: Arc::new(vec![0, 0, 0, 255, 255, 255, 255, 255]) };
        let at = |x: f32| board_colour(&img, 4.0, x, 0.5)[0];
        assert!(at(0.0) < 1.0 && at(3.99) > 250.0);
        assert!((at(5.0) - at(3.0)).abs() < 1.0, "it turns back where it ends");
        assert!(at(7.99) < 1.0);
    }

    #[test]
    fn the_picture_goes_in_the_project() {
        let mut a = crate::ui::ui_tests::new_job();
        let file = std::env::temp_dir().join(format!("burin-board-{}.png", std::process::id()));
        image::RgbImage::from_pixel(3000, 1000, image::Rgb([120, 80, 40])).save(&file).unwrap();
        a.look_like_picture(&file, true).unwrap();
        assert_eq!(a.doc.job.preview_material, Some(OWN_LOOK));
        let text = a.doc.to_text().unwrap();
        let back = crate::ui::app::Doc::from_text(&text).unwrap_or_else(|_| panic!("it opens again"));
        let img = back.job.picture.as_ref().and_then(BoardPicture::image).unwrap();
        assert_eq!((img.w, img.h), (1200, 400));
        assert_eq!(back.job.picture.as_ref().map(|p| p.wide), Some(10.0));
        std::fs::write(&file, "not a picture").unwrap();
        assert!(a.look_like_picture(&file, true).is_err());
        let _ = std::fs::remove_file(&file);
    }
}
