//! 3D reliefs from outside: pictures turned into height, and STL models seen from above.

use crate::geom::{rect, Path as Outline, SAME};
use crate::i18n::tr;
use crate::import::model::parse_model;
use crate::model3d::mesh::{self, ModelFile, Triangle};
use crate::model3d::relief::{Combine, Component, HeightMap, Profile};
use crate::model3d::top_view::{laid_view, top_view};
use crate::project::pictures::Image;
use crate::project::pictures::{inverted_heights, picture_heights, smoothed_heights};
use crate::project::Job;
use crate::ui::app::*;
use crate::ui::files::importing::{MODELS, PICTURES};
use std::path::Path;
use std::sync::Arc;

mod form_ui;
mod relief_form;
mod relief_preview;
#[cfg(test)]
mod tests;

pub(crate) use relief_form::ReliefForm;

/// The longest side of an imported height grid.
const MOST_GRID_SIDE: usize = 800;

/// How many pieces of a model can be 3D shapes of their own.
const MOST_PIECES: usize = 40;

impl LeftForm {
    pub(crate) fn open_relief_picture(&mut self, job: &Job, layout: &mut WindowLayout, name: String, img: &Image) {
        let (w, h, heights) = picture_heights(img, MOST_GRID_SIDE);
        let form = relief_form(job, name, true, w, h, heights, None);
        self.show_relief_form(layout, form);
    }

    /// The form of a model from its file. When a 3D shape of the project came from that same file, the
    /// form starts with what that one was given.
    pub(crate) fn open_model_bytes(
        &mut self,
        work: &mut Work,
        layout: &mut WindowLayout,
        name: String,
        bytes: &[u8],
    ) -> Result<(), String> {
        self.open_model_from(work, layout, name, String::new(), bytes)
    }

    fn open_model_from(
        &mut self,
        work: &mut Work,
        layout: &mut WindowLayout,
        name: String,
        file: String,
        bytes: &[u8],
    ) -> Result<(), String> {
        let tris = parse_model(&name, bytes)?;
        let pieces = mesh::pieces(&tris);
        let before =
            work.doc.components.iter().rev().find(|c| !file.is_empty() && c.file.as_ref().is_some_and(|f| f.file == file)).cloned();
        let mut how = before.as_ref().and_then(|c| c.file.as_deref().cloned()).unwrap_or_default();
        how.piece = how.piece.filter(|k| *k < pieces.len());
        how.file = file;
        let view = laid_view(&tris, &pieces, &how, MOST_GRID_SIDE)?;
        let mut form = relief_form(&work.doc.job, name, false, view.w, view.h, view.heights, Some(view.size[2] / view.size[0]));
        if let Some((c, map)) = before.as_ref().and_then(|c| Some((c, c.surface.as_ref()?))) {
            let wide = map.width / how.size[0].max(SAME) * view.size[0];
            (form.at, form.width, form.base, form.combine) = (map.at, wide, c.base, c.combine);
            form.height = c.height / how.size[2].max(SAME) * view.size[2];
            form.smooth = how.smooth;
            work.notices.status = tr("This file has been brought in before: the form starts with the same settings.").into();
        }
        how.size = view.size;
        form.file = how;
        form.model = Some(Arc::new(tris));
        form.pieces = Arc::new(pieces);
        self.show_relief_form(layout, form);
        Ok(())
    }

    fn show_relief_form(&mut self, layout: &mut WindowLayout, form: ReliefForm) {
        layout.left_open = true;
        layout.left_tab = LeftTab::Modeling;
        *self = LeftForm::Relief(Box::new(form));
    }

    pub(crate) fn dialog_import_model(&mut self, work: &mut Work, layout: &mut WindowLayout) {
        let Some(file) = crate::platform::FileDialog::new().add_filter(tr("3D model"), &MODELS).pick_file() else {
            return;
        };
        if let Err(why) = self.open_model_file(work, layout, &file) {
            work.notices.message = Some(why);
        }
    }

    pub(crate) fn open_model_file(&mut self, work: &mut Work, layout: &mut WindowLayout, file: &Path) -> Result<(), String> {
        let bytes = crate::platform::read(file).map_err(|e| tf!("Could not read {}: {e}", file.display()))?;
        self.open_model_from(work, layout, short_name(file), file.display().to_string(), &bytes)
    }

    pub(crate) fn dialog_relief_picture(&mut self, work: &mut Work, layout: &mut WindowLayout) {
        let Some(file) = crate::platform::FileDialog::new().add_filter(tr("Picture"), &PICTURES).pick_file() else {
            return;
        };
        match Image::load(&file) {
            Ok(img) => self.open_relief_picture(&work.doc.job, layout, short_name(&file), &img),
            Err(why) => work.notices.message = Some(why),
        }
    }
}

impl App {
    /// Adds the relief as a 3D shape, shown in the 3D view.
    pub(crate) fn apply_relief(&mut self, f: &ReliefForm) {
        if let Some(tris) = f.model.clone().filter(|_| f.apart && f.pieces.len() > 1) {
            self.apply_pieces(f, &tris);
            return;
        }
        let flipped = if f.invert { inverted_heights(&f.heights) } else { f.heights.as_ref().clone() };
        let heights = smoothed_heights(&flipped, f.w, f.h, f.smooth);
        let tall = f.width * f.h as f64 / f.w as f64;
        let centre = [f.at[0] + f.width / 2.0, f.at[1] + tall / 2.0];
        self.work.checkpoint();
        self.work.doc.components.push(Component {
            name: f.name.clone(),
            paths: vec![Outline::closed(rect(centre, f.width, tall, 0.0))],
            profile: Profile::Flat,
            height: f.height,
            base: f.base,
            combine: f.combine,
            visible: true,
            surface: Some(HeightMap { w: f.w, h: f.h, data: Arc::new(heights), at: f.at, width: f.width }),
            whole: false,
            file: (!f.file.file.is_empty()).then(|| Box::new(ModelFile { smooth: f.smooth, ..f.file.clone() })),
            ..Default::default()
        });
        self.relief_added(f);
    }

    /// Each of a model's pieces as a 3D shape of its own, where they are to one another.
    fn apply_pieces(&mut self, f: &ReliefForm, tris: &[Triangle]) {
        let whole = mesh::laid(tris, f.file.up, f.file.turn);
        let Some((lo, _)) = mesh::bounds(&whole) else { return };
        let across = f.width / f.file.size[0].max(SAME);
        let up = f.height / f.file.size[2].max(SAME);
        let mut made: Vec<Component> = Vec::new();
        for (k, piece) in f.pieces.iter().take(MOST_PIECES).enumerate() {
            let how = ModelFile { piece: Some(k), smooth: f.smooth, ..f.file.clone() };
            let own: Vec<Triangle> = piece.iter().map(|i| whole[*i]).collect();
            let (Some((from, _)), Ok(view)) = (mesh::bounds(&own), top_view(&own, MOST_GRID_SIDE)) else { continue };
            let offset = |k: usize| (from[k] - lo[k]) as f64;
            let at = [f.at[0] + offset(0) * across, f.at[1] + offset(1) * across];
            let width = view.size[0] * across;
            let tall = width * view.h as f64 / view.w as f64;
            let data = Arc::new(smoothed_heights(&view.heights, view.w, view.h, f.smooth));
            let map = HeightMap { w: view.w, h: view.h, data, at, width };
            // One over another doesn't add to it: the higher shows.
            let over = made.iter().filter_map(|c| c.surface.as_ref()).any(|m| overlap(m, &map));
            made.push(Component {
                name: format!("{} {}", f.name, k + 1),
                paths: vec![Outline::closed(rect([at[0] + width / 2.0, at[1] + tall / 2.0], width, tall, 0.0))],
                height: view.size[2] * up,
                base: f.base + offset(2) * up,
                combine: if over && f.combine == Combine::Add { Combine::Merge } else { f.combine },
                surface: Some(map),
                file: (!how.file.is_empty()).then(|| Box::new(ModelFile { size: view.size, ..how })),
                ..Default::default()
            });
        }
        self.work.checkpoint();
        self.work.doc.components.extend(made);
        self.relief_added(f);
    }

    fn relief_added(&mut self, f: &ReliefForm) {
        self.work.selection.component = self.work.doc.components.len().checked_sub(1);
        self.model3d.model_changed(&mut self.work);
        self.layout.view3d = true;
        self.drawing.in_hand.form = LeftForm::None;
        self.work.notices.status = tf!("Added {} as a 3D shape.", f.name);
    }
}

fn relief_form(job: &Job, name: String, is_picture: bool, w: usize, h: usize, heights: Vec<u16>, true_ratio: Option<f64>) -> ReliefForm {
    let ratio = h as f64 / w as f64;
    let width = job.width().min(job.height() / ratio);
    let height = match true_ratio {
        Some(r) => (r * width).min(job.thickness()),
        None => job.thickness() * 0.5,
    };
    ReliefForm {
        name,
        is_picture,
        w,
        h,
        heights: Arc::new(heights),
        true_ratio,
        at: [(job.width() - width) / 2.0, (job.height() - width * ratio) / 2.0],
        width,
        height,
        base: 0.0,
        combine: Combine::Add,
        invert: false,
        smooth: if is_picture { 1 } else { 0 },
        model: None,
        pieces: Arc::new(Vec::new()),
        apart: false,
        file: ModelFile::default(),
    }
}

/// Reads a 3D shape's file again, changed since: laid the same way, at the same place and scale.
pub(crate) fn read_model_again(work: &mut Work, i: usize) {
    let Some(c) = work.doc.components.get(i) else { return };
    let Some((how, old)) = c.file.clone().zip(c.surface.clone()) else { return };
    // The project names the file: whoever made it chose where it points.
    let read = crate::platform::read_named(Path::new(&how.file), crate::platform::LARGEST_MODEL_BYTES)
        .map_err(|e| tf!("Could not read {}: {e}", how.file));
    let view = read.and_then(|bytes| {
        let tris = parse_model(&how.file, &bytes)?;
        laid_view(&tris, &mesh::pieces(&tris), &how, MOST_GRID_SIDE)
    });
    let view = match view {
        Ok(v) => v,
        Err(why) => {
            work.notices.message = Some(why);
            return;
        }
    };
    work.checkpoint();
    let c = &mut work.doc.components[i];
    let scale = |k: usize| view.size[k] / how.size[k].max(SAME);
    let tall = old.width * old.h as f64 / old.w as f64;
    let mid = [old.at[0] + old.width / 2.0, old.at[1] + tall / 2.0];
    let width = old.width * scale(0);
    let tall = width * view.h as f64 / view.w as f64;
    let data = Arc::new(smoothed_heights(&view.heights, view.w, view.h, how.smooth));
    c.surface = Some(HeightMap { w: view.w, h: view.h, data, at: [mid[0] - width / 2.0, mid[1] - tall / 2.0], width });
    c.paths = vec![Outline::closed(rect(mid, width, tall, 0.0))];
    c.height *= scale(2);
    c.file = Some(Box::new(ModelFile { size: view.size, ..*how }));
    work.notices.status = tf!("{} read again from its file.", c.name);
    work.model_dirty = true;
    work.dirty = true;
}

pub(crate) fn short_name(file: &Path) -> String {
    file.file_name().map_or_else(|| file.display().to_string(), |n| n.to_string_lossy().to_string())
}

/// The box two 3D shapes both cover, if any.
fn overlap(a: &HeightMap, b: &HeightMap) -> bool {
    let tall = |m: &HeightMap| m.width * m.h as f64 / m.w as f64;
    a.at[0] < b.at[0] + b.width && b.at[0] < a.at[0] + a.width && a.at[1] < b.at[1] + tall(b) && b.at[1] < a.at[1] + tall(a)
}
