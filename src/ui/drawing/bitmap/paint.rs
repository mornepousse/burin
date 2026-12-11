//! Drawing the placed pictures under everything else on the sheet.

use super::{Image, PicturesState};
use crate::ui::app::*;
use crate::ui::drawing::canvas::Camera2d;
use egui::{Color32, Rect, Ui};

/// The largest side a picture is shown at, in pixels; graphics cards refuse very large ones.
pub(super) const SHOWN_SIDE: usize = 4096;

impl PicturesState {
    /// Draws each picture that shows, faded as it is set to be, or as much as `overlay` says.
    fn paint(&mut self, work: &mut Work, camera: &Camera2d, ui: &Ui, painter: &egui::Painter, overlay: Option<f32>) {
        for i in 0..work.doc.bitmaps.len() {
            let b = work.doc.bitmaps[i].clone();
            if !b.visible {
                continue;
            }
            if !self.textures.contains_key(&b.file) {
                let Some(img) = self.bitmap_image(work, i) else { continue };
                let (size, pixels) = shown_pixels(&img);
                let colour = egui::ColorImage::from_rgba_unmultiplied(size, &pixels);
                let handle = ui.ctx().load_texture(format!("bitmap {}", b.file), colour, egui::TextureOptions::LINEAR);
                self.textures.insert(b.file.clone(), handle);
            }
            let Some(img) = self.pixels.get(&b.file) else { continue };
            let height = b.width * img.h as f64 / img.w as f64;
            let rect = Rect::from_two_pos(camera.to_screen(b.at), camera.to_screen([b.at[0] + b.width, b.at[1] + height]));
            if let Some(tex) = self.textures.get(&b.file) {
                let tint = Color32::WHITE.gamma_multiply(overlay.unwrap_or(1.0 - b.fade));
                if camera.lens.is_some() || b.angle != 0.0 {
                    let middle = [b.at[0] + b.width / 2.0, b.at[1] + height / 2.0];
                    let mut sheet = egui::Mesh::with_texture(tex.id());
                    // In squares, for the perspective.
                    let n: u32 = if camera.lens.is_some() { 12 } else { 1 };
                    for j in 0..=n {
                        for i in 0..=n {
                            let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                            let at = [b.at[0] + b.width * u as f64, b.at[1] + height * (1.0 - v as f64)];
                            let at = crate::cam::photo::turned(at, middle, b.angle);
                            sheet.vertices.push(egui::epaint::Vertex { pos: camera.to_screen(at), uv: egui::pos2(u, v), color: tint });
                            if i < n && j < n {
                                let k = j * (n + 1) + i;
                                sheet.add_triangle(k, k + 1, k + n + 1);
                                sheet.add_triangle(k + 1, k + n + 2, k + n + 1);
                            }
                        }
                    }
                    painter.add(sheet);
                    continue;
                }
                painter.image(tex.id(), rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), tint);
            }
        }
    }
}

impl App {
    /// Draws the pictures under everything else on the sheet.
    pub(crate) fn paint_bitmaps(&mut self, ui: &Ui, painter: &egui::Painter) {
        let overlay = self.model3d.sculpt.as_ref().map(|s| s.overlay).filter(|o| *o > 0.0 && self.drawing.view2d.camera.lens.is_some());
        if !self.drawing.view2d.pictures_shown && overlay.is_none() {
            return;
        }
        self.drawing.pictures.paint(&mut self.work, &self.drawing.view2d.camera, ui, painter, overlay);
    }
}

/// The pixels to show on screen, reduced if the picture is very large.
pub(super) fn shown_pixels(img: &Image) -> ([usize; 2], Vec<u8>) {
    let stride = img.w.max(img.h).div_ceil(SHOWN_SIDE).max(1);
    let (w, h) = ((img.w / stride).max(1), (img.h / stride).max(1));
    if stride == 1 {
        return ([w, h], img.rgba.to_vec());
    }
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let i = (y * stride * img.w + x * stride) * 4;
            out.extend_from_slice(&img.rgba[i..i + 4]);
        }
    }
    ([w, h], out)
}
