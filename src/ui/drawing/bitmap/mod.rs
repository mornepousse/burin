//! Pictures behind the drawing, and turning them into vectors.

use crate::cam::photo::PhotoSource;
use crate::import::svg::SvgPicture;
use crate::project::pictures::{BitmapRef, Image};
use crate::project::Doc;
use crate::ui::app::*;
use std::path::Path as FilePath;
use std::sync::Arc;

mod paint;
mod pictures_state;
#[cfg(test)]
mod tests;
pub(in crate::ui::drawing) mod trace_form;

pub(crate) use pictures_state::PicturesState;
pub(crate) use trace_form::TraceForm;

/// How faded a picture is shown to begin with, from 0 (shown fully) to 1 (hidden).
const DEFAULT_FADE: f32 = 0.52;

impl PicturesState {
    /// Adds a picture from a file, fitted to the job.
    pub(in crate::ui) fn import_bitmap(&mut self, work: &mut Work, layout: &mut WindowLayout, file: &FilePath) -> Result<(), String> {
        let img = Image::load(file)?;
        let key = file.display().to_string();
        let name = file.file_name().map_or_else(|| key.clone(), |n| n.to_string_lossy().to_string());
        self.place_bitmap(work, layout, name, key, img);
        Ok(())
    }

    /// Puts decoded pixels on the job, as large as fits and centred.
    pub(in crate::ui) fn place_bitmap(&mut self, work: &mut Work, layout: &mut WindowLayout, name: String, file: String, img: Image) {
        let (jw, jh) = (work.doc.job.width(), work.doc.job.height());
        let ratio = img.h as f64 / img.w as f64;
        let width = jw.min(jh / ratio);
        let at = [(jw - width) / 2.0, (jh - width * ratio) / 2.0];
        work.checkpoint();
        self.missing.remove(&file);
        self.textures.remove(&file);
        self.pixels.insert(file.clone(), img);
        work.doc.bitmaps.push(BitmapRef { name, file, at, width, fade: DEFAULT_FADE, visible: true, angle: 0.0, data: None });
        self.active = work.doc.bitmaps.len() - 1;
        layout.view3d = false;
    }

    /// Puts a picture that comes inside another file on the job, in the project itself: its middle,
    /// its width, and how it's turned.
    fn add_own_picture(&mut self, work: &mut Work, name: &str, bytes: Vec<u8>, p: &SvgPicture) -> bool {
        let Ok(img) = Image::decode(&bytes) else { return false };
        // As large as fits in its place, keeping its proportions.
        let ratio = img.h as f64 / img.w as f64;
        let width = p.size[0].min(p.size[1] / ratio);
        if !(width.is_finite() && width > 0.0 && crate::geom::sane(&[p.middle])) {
            return false;
        }
        let stamp = bytes.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3));
        let file = format!("{name}#{stamp:016x}");
        self.missing.remove(&file);
        self.pixels.insert(file.clone(), img);
        work.doc.bitmaps.push(BitmapRef {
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
    pub(in crate::ui) fn add_svg_pictures(&mut self, work: &mut Work, pictures: &[SvgPicture], svg: &FilePath) -> usize {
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
                    svg.parent()
                        .filter(|_| beside)
                        .and_then(|folder| crate::platform::read_named(folder.join(file), crate::platform::LARGEST_PICTURE_BYTES).ok())
                }
            };
            let placed = bytes.is_some_and(|b| self.add_own_picture(work, &tf!("{} picture {}", name, k + 1), b, p));
            left += usize::from(!placed);
        }
        left
    }

    /// A placed picture as a photo V-carve takes it: its file, place and size on the job.
    pub(in crate::ui) fn photo_source(&mut self, work: &mut Work, index: usize) -> Option<PhotoSource> {
        let index = if work.doc.bitmaps.get(index).is_some() { index } else { work.doc.bitmaps.iter().position(|b| b.visible)? };
        let img = self.bitmap_image(work, index)?;
        let b = &work.doc.bitmaps[index];
        Some(PhotoSource {
            file: b.file.clone(),
            at: b.at,
            size: [b.width, b.width * img.h as f64 / img.w as f64],
            angle: b.angle,
            ..Default::default()
        })
    }

    /// Pixels for a placed picture, read again from its file after a project is opened.
    pub(in crate::ui) fn bitmap_image(&mut self, work: &mut Work, index: usize) -> Option<Image> {
        let (file, own) = work.doc.bitmaps.get(index).map(|b| (b.file.clone(), b.data.clone()))?;
        if !self.pixels.contains_key(&file) {
            // Looked for once: the drawing is repainted far too often to search each time.
            if self.missing.contains(&file) {
                return None;
            }
            match own.map_or_else(|| read_named_picture(&file), |bytes| Image::decode(&bytes)) {
                Ok(img) => {
                    self.pixels.insert(file.clone(), img);
                }
                Err(why) => {
                    work.notices.status = why;
                    self.missing.insert(file);
                    return None;
                }
            }
        }
        self.pixels.get(&file).cloned()
    }
}

/// A picture's pixels read from the file a project names, which the project's maker chose: refused
/// when it isn't an ordinary file on this computer, without asking the system for it. Said missing
/// only when it is; otherwise the reason it isn't shown (too large, not a picture, refused) is said.
fn read_named_picture(file: &str) -> Result<Image, String> {
    let bytes = match crate::platform::read_named(file, crate::platform::LARGEST_PICTURE_BYTES) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(tf!("The picture {file} can't be found.")),
        Err(e) => return Err(tf!("The picture {} isn't shown: {}", file, e)),
    };
    Image::decode(&bytes).map_err(|why| tf!("The picture {} isn't shown: {}", file, why))
}

/// The project's own pictures, ready for the toolpaths that carve them.
pub(in crate::ui) fn hold_pictures(doc: &Doc) {
    for b in &doc.bitmaps {
        if let Some(bytes) = &b.data {
            crate::cam::photo::hold(&b.file, bytes);
        }
    }
}

/// The 3D model, seen from above, as a photo V-carve takes it.
pub(in crate::ui) fn photo_of_model(doc: &Doc) -> PhotoSource {
    PhotoSource { from_model: true, size: [doc.job.width(), doc.job.height()], ..Default::default() }
}
