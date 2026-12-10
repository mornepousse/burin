//! Pictures behind the drawing, and turning them into vectors.

use crate::geom::P;
use crate::ui::app::*;
use serde::{Deserialize, Serialize};
use std::path::Path as FilePath;
use std::sync::Arc;

mod image;
/// A project's own picture, written in it as base64.
pub(crate) mod own_bytes;
mod paint;
mod pictures_state;
mod sorted;
#[cfg(test)]
mod tests;
mod trace;
mod trace_form;

pub(crate) use image::Image;
pub(crate) use pictures_state::PicturesState;
pub(crate) use sorted::sort_colors;
pub(crate) use trace_form::TraceForm;

/// How faded a picture is shown to begin with, from 0 (shown fully) to 1 (hidden).
const DEFAULT_FADE: f32 = 0.52;

/// A picture placed on the job. The pixels stay in the file it came from.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct BitmapRef {
    pub name: String,
    pub file: String,
    /// Bottom left corner, in job units.
    pub at: P,
    pub width: f64,
    /// 0 shows the picture fully, 1 hides it.
    pub fade: f32,
    pub visible: bool,
    /// Turned anticlockwise about its middle, in degrees.
    #[serde(default, skip_serializing_if = "crate::geom::is_nought")]
    pub angle: f64,
    /// The picture itself, when it's in the project rather than in a file of its own.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "own_bytes")]
    pub data: Option<Arc<Vec<u8>>>,
}

impl App {
    /// Adds a picture from a file, fitted to the job.
    pub(crate) fn import_bitmap(&mut self, file: &FilePath) -> Result<(), String> {
        let img = Image::load(file)?;
        let key = file.display().to_string();
        let name = file.file_name().map_or_else(|| key.clone(), |n| n.to_string_lossy().to_string());
        self.place_bitmap(name, key, img);
        Ok(())
    }

    /// Puts decoded pixels on the job, as large as fits and centred.
    pub(crate) fn place_bitmap(&mut self, name: String, file: String, img: Image) {
        let (jw, jh) = (self.doc.job.width, self.doc.job.height);
        let ratio = img.h as f64 / img.w as f64;
        let width = jw.min(jh / ratio);
        let at = [(jw - width) / 2.0, (jh - width * ratio) / 2.0];
        self.checkpoint();
        self.pictures.missing.remove(&file);
        self.pictures.textures.remove(&file);
        self.pictures.pixels.insert(file.clone(), img);
        self.doc.bitmaps.push(BitmapRef { name, file, at, width, fade: DEFAULT_FADE, visible: true, angle: 0.0, data: None });
        self.pictures.active = self.doc.bitmaps.len() - 1;
        self.view3d = false;
    }

    /// Puts a picture that comes inside another file on the job, in the project itself: its middle,
    /// its width, and how it's turned.
    fn add_own_picture(&mut self, name: &str, bytes: Vec<u8>, p: &crate::import::svg::SvgPicture) -> bool {
        let Ok(img) = Image::decode(&bytes) else { return false };
        // As large as fits in its place, keeping its proportions.
        let ratio = img.h as f64 / img.w as f64;
        let width = p.size[0].min(p.size[1] / ratio);
        if !(width.is_finite() && width > 0.0 && crate::geom::sane(&[p.middle])) {
            return false;
        }
        let stamp = bytes.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3));
        let file = format!("{name}#{stamp:016x}");
        self.pictures.missing.remove(&file);
        self.pictures.pixels.insert(file.clone(), img);
        self.doc.bitmaps.push(BitmapRef {
            name: name.to_string(),
            file,
            at: [p.middle[0] - width / 2.0, p.middle[1] - width * ratio / 2.0],
            width,
            fade: 0.0,
            visible: true,
            angle: p.angle,
            data: Some(Arc::new(bytes)),
        });
        true
    }

    /// Puts the pictures of an SVG file on the job: those inside it, and those in files beside it.
    /// Returns how many couldn't be.
    pub(crate) fn add_svg_pictures(&mut self, pictures: &[crate::import::svg::SvgPicture], svg: &FilePath) -> usize {
        let name = svg.file_stem().map_or_else(String::new, |n| n.to_string_lossy().to_string());
        let mut left = 0;
        for (k, p) in pictures.iter().enumerate() {
            let bytes = match &p.source {
                crate::import::svg::Source::Inside(bytes) => Some(bytes.clone()),
                crate::import::svg::Source::File(file) => {
                    // Beside the drawing or in a folder there, nowhere else.
                    let file = FilePath::new(file);
                    let beside = file.components().all(|c| matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir))
                        && crate::ui::files::importing::PICTURES.contains(&crate::ui::files::importing::ending(file).as_str());
                    svg.parent().filter(|_| beside).and_then(|folder| crate::platform::read(folder.join(file)).ok())
                }
            };
            let placed = bytes.is_some_and(|b| self.add_own_picture(&tf!("{} picture {}", name, k + 1), b, p));
            left += usize::from(!placed);
        }
        left
    }

    /// The project's own pictures, ready for the toolpaths that carve them.
    pub(crate) fn hold_pictures(&self) {
        for b in &self.doc.bitmaps {
            if let Some(bytes) = &b.data {
                crate::cam::photo::hold(&b.file, bytes);
            }
        }
    }

    /// A placed picture as a photo V-carve takes it: its file, place and size on the job.
    pub(crate) fn photo_source(&mut self, index: usize) -> Option<crate::cam::photo::PhotoSource> {
        let index = if self.doc.bitmaps.get(index).is_some() { index } else { self.doc.bitmaps.iter().position(|b| b.visible)? };
        let img = self.bitmap_image(index)?;
        let b = &self.doc.bitmaps[index];
        Some(crate::cam::photo::PhotoSource {
            file: b.file.clone(),
            at: b.at,
            size: [b.width, b.width * img.h as f64 / img.w as f64],
            angle: b.angle,
            ..Default::default()
        })
    }

    /// The 3D model, seen from above, as a photo V-carve takes it.
    pub(crate) fn photo_of_model(&self) -> crate::cam::photo::PhotoSource {
        crate::cam::photo::PhotoSource { from_model: true, size: [self.doc.job.width, self.doc.job.height], ..Default::default() }
    }

    /// Pixels for a placed picture, read again from its file after a project is opened.
    pub(crate) fn bitmap_image(&mut self, index: usize) -> Option<Image> {
        let (file, own) = self.doc.bitmaps.get(index).map(|b| (b.file.clone(), b.data.clone()))?;
        if !self.pictures.pixels.contains_key(&file) {
            // Looked for once: the drawing is repainted far too often to search each time.
            if self.pictures.missing.contains(&file) {
                return None;
            }
            let read = own.map_or_else(|| Image::load(FilePath::new(&file)), |bytes| Image::decode(&bytes));
            match read {
                Ok(img) => {
                    self.pictures.pixels.insert(file.clone(), img);
                }
                Err(_) => {
                    self.status = tf!("The picture {file} can't be found.");
                    self.pictures.missing.insert(file);
                    return None;
                }
            }
        }
        self.pictures.pixels.get(&file).cloned()
    }
}
