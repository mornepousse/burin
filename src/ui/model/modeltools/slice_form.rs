//! Slicing the model: the window's choices and the slices they make.

use crate::i18n::tr;
use crate::model3d::gridtools::{board_bands, outline_of, slice_bands, slice_of, surface_from, MOST_SLICES};
use crate::model3d::relief::{Combine, Component, Grid, Profile};
use crate::ui::app::App;
use crate::ui::dialog;

/// The Slice Model window's choices.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SliceForm {
    pub by_count: bool,
    pub thickness: f64,
    pub count: usize,
    pub boundaries: bool,
    /// Boards of different thicknesses, from the bottom up; the last one goes on to the top.
    pub uneven: bool,
    pub boards: Vec<f64>,
}

impl SliceForm {
    /// The slices it makes of a model between these heights.
    fn bands(&self, low: f64, high: f64) -> Vec<(f64, f64)> {
        match (self.uneven, self.by_count && self.count > 0) {
            (true, _) => board_bands(low, high, &self.boards),
            (_, true) => slice_bands(low, high, (high - low) / self.count as f64),
            _ => slice_bands(low, high, self.thickness),
        }
    }
}

impl App {
    /// Opens the Slice Model form, or says why there's nothing to slice.
    pub(crate) fn open_slice_model(&mut self) {
        let Some((_, lo, hi)) = self.model_range() else {
            self.work.notices.message = Some(tr("The model is empty. There is nothing to slice.").into());
            return;
        };
        let thickness = self.work.doc.job.thickness;
        if hi - lo <= thickness {
            self.work.notices.message = Some(tr("The model fits into the material thickness. When the model is no taller than the material, there is no need to slice it.").into());
            return;
        }
        let count = slice_bands(lo, hi, thickness).len().max(1);
        self.model3d.model_tools.slice =
            Some(SliceForm { by_count: false, thickness, count, boundaries: true, uneven: false, boards: vec![thickness] });
    }

    /// Cuts the visible model into slices, each a component of its own.
    pub(crate) fn slice_model(&mut self, form: SliceForm) -> bool {
        let Some((model, lo, hi)) = self.model_range() else {
            self.work.notices.message = Some(tr("The model is empty. There is nothing to slice.").into());
            return false;
        };
        let bands = form.bands(lo, hi);
        if bands.is_empty() {
            return false;
        }
        self.work.checkpoint();
        let last = bands.len() - 1;
        for (i, (bottom, top)) in bands.into_iter().enumerate() {
            let name = tf!("Slice {}", i + 1);
            let slice = slice_of(&model, bottom, top);
            self.add_slice_component(&name, &slice);
            if form.boundaries {
                self.add_slice_boundaries(&name, &model, bottom, (i < last).then_some(top));
            }
        }
        self.work.model_dirty = true;
        self.work.dirty = true;
        self.work.notices.status = tr("Sliced the model; the slices are hidden components, one per slice.").into();
        true
    }

    /// Makes a slice's heights a component of its name, when there is anything in it.
    fn add_slice_component(&mut self, name: &str, slice: &Grid) {
        if let Some((surface, height)) = surface_from(slice) {
            // The slices start hidden, so the model looks as it did.
            self.work.doc.components.push(Component {
                name: name.to_string(),
                paths: outline_of(slice),
                profile: Profile::Flat,
                height,
                base: 0.0,
                combine: Combine::Add,
                visible: false,
                surface: Some(surface),
                whole: false,
                ..Default::default()
            });
        }
    }

    /// Draws where the model reaches a slice's bottom, and its top when one is given, on a layer
    /// of the slice's name.
    fn add_slice_boundaries(&mut self, name: &str, model: &Grid, bottom: f64, top: Option<f64>) {
        let above = |z: f64| Grid {
            data: model.data.iter().map(|h| if *h > 0.0 && *h as f64 >= z { 1.0 } else { 0.0 }).collect(),
            ..model.clone()
        };
        let mut paths = outline_of(&above(bottom));
        if let Some(top) = top {
            paths.extend(outline_of(&above(top)));
        }
        if paths.is_empty() {
            return;
        }
        let layer = match self.work.doc.layers.iter().position(|l| l.name == name) {
            Some(k) => k,
            None => {
                self.work.doc.layers.push(crate::project::Layer::named(name));
                self.work.doc.layers.len() - 1
            }
        };
        let id = self.work.doc.new_id();
        self.work.doc.vectors.push(crate::project::Vector {
            id,
            paths,
            layer,
            prim: crate::project::Prim::Free,
            construction: false,
            members: Vec::new(),
            dimension: None,
            on_curve: None,
            turn: 0.0,
            piece: None,
            face: self.work.doc.active_face,
            sheet: self.work.doc.active_sheet,
        });
    }

    pub(crate) fn slice_model_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.model3d.model_tools.slice.clone() else { return };
        let mut open = true;
        let (mut apply, mut cancel) = (false, false);
        let unit = self.work.doc.job.unit();
        let range = self.model_range().map(|(_, lo, hi)| (lo, hi));
        let height = range.map_or(0.0, |(lo, hi)| hi - lo);
        let material = self.work.doc.job.thickness;
        dialog::tool_window(ctx, tr("Slice Model"), "slice-model", &mut open).show(ctx, |ui| {
            ui.label(tf!("Model Thickness: {} {}", crate::cam::toolpath::trim(height), unit));
            ui.label(tf!("Material Thickness: {} {}", crate::cam::toolpath::trim(material), unit));
            Self::slice_thickness_or_count(ui, &mut form, unit);
            if ui.radio(form.uneven, tr("Boards of different thicknesses")).clicked() {
                form.uneven = true;
            }
            if form.uneven {
                Self::slice_boards(ui, &mut form, unit);
            }
            let bands = range.map(|(lo, hi)| form.bands(lo, hi)).unwrap_or_default();
            Self::slice_summary(ui, &form, &bands, range, unit);
            ui.checkbox(&mut form.boundaries, tr("Create Boundary Vectors"));
            ui.horizontal(|ui| {
                apply = ui.add_enabled(!bands.is_empty(), egui::Button::new(tr("Slice Model"))).clicked();
                cancel = ui.button(tr("Close")).clicked();
            });
        });
        let done = apply && self.slice_model(form.clone());
        self.model3d.model_tools.slice = if done || cancel || !open { None } else { Some(form) };
    }

    /// The two even ways of slicing: by a thickness, or into a number of slices.
    fn slice_thickness_or_count(ui: &mut egui::Ui, form: &mut SliceForm, unit: &str) {
        if ui.radio(!form.uneven && !form.by_count, tr("Slice Thickness")).clicked() {
            (form.uneven, form.by_count) = (false, false);
        }
        ui.add_enabled_ui(!form.uneven && !form.by_count, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(18.0);
                crate::ui::number(ui, &mut form.thickness, 60.0);
                ui.label(unit);
            });
        });
        if ui.radio(!form.uneven && form.by_count, tr("Number of Slices")).clicked() {
            (form.uneven, form.by_count) = (false, true);
        }
        ui.add_enabled_ui(!form.uneven && form.by_count, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(18.0);
                if crate::ui::count_box(ui, &mut form.count, 44.0) {
                    form.count = form.count.clamp(1, MOST_SLICES);
                }
            });
        });
    }

    /// The boards of different thicknesses, from the bottom up: each one's thickness, removing one
    /// and adding one.
    fn slice_boards(ui: &mut egui::Ui, form: &mut SliceForm, unit: &str) {
        let mut gone = None;
        let count = form.boards.len();
        for (k, thick) in form.boards.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add_space(18.0);
                ui.label(if k == 0 { tr("From the bottom").to_string() } else { format!("{}", k + 1) });
                crate::ui::number(ui, thick, 60.0);
                ui.label(unit);
                let tip = tf!("Remove board {}", k + 1);
                if count > 1 && crate::ui::icon_button(ui, crate::ui::icons::Icon::Delete, &tip, true, false).clicked() {
                    gone = Some(k);
                }
            });
        }
        if let Some(k) = gone {
            form.boards.remove(k);
        }
        ui.horizontal(|ui| {
            ui.add_space(18.0);
            if crate::ui::worded_button(ui, count < MOST_SLICES, crate::ui::icons::Icon::Layer, tr("Add a board")).clicked() {
                form.boards.push(form.boards.last().copied().unwrap_or(form.thickness));
            }
        });
        ui.label(egui::RichText::new(tr("The last one goes on up to the top.")).color(crate::ui::theme::MUTED()));
    }

    /// What the choices come to: how many slices, and how thick they and the top one are.
    fn slice_summary(ui: &mut egui::Ui, form: &SliceForm, bands: &[(f64, f64)], range: Option<(f64, f64)>, unit: &str) {
        if let (Some(first), Some(top)) = (bands.first(), bands.last()) {
            let (_, hi) = range.unwrap_or((0.0, 0.0));
            ui.label(egui::RichText::new(tf!("Number of Slices: {}", bands.len())).color(crate::ui::theme::MUTED()));
            if !form.uneven {
                ui.label(
                    egui::RichText::new(tf!("Slice Thickness: {} {}", crate::cam::toolpath::trim(first.1 - first.0), unit))
                        .color(crate::ui::theme::MUTED()),
                );
            }
            ui.label(
                egui::RichText::new(tf!("Top Slice Thickness: {} {}", crate::cam::toolpath::trim(hi - top.0), unit))
                    .color(crate::ui::theme::MUTED()),
            );
        }
    }
}
