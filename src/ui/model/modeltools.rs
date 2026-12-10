//! Model menu tools that work on the 3D shapes' heights: a component made from the visible model, the outline
//! around a component, emptying a component inside or outside closed shapes, and scaling the model's height.
//!
//! What the tools do:
//! - Create Component from Visible Model: refused when the model is empty or flat (its lowest point is "nothing",
//!   or as high as its highest); otherwise a new component named "Copy of Visible Model" is made from it, and the
//!   components it came from stay.
//! - Create Vector Boundary Around Selected Components: needs components selected; makes the outline of where they
//!   stand as a vector.
//! - Reset Inside / Outside Selected Vectors: needs a component and at least one other object, closed; every cell
//!   of the component inside (or outside) the shapes is set to 9999999.0, the mark for "nothing here".
//! - Scale Model Z Height: needs shapes in the model, then opens its form.
//! - Create an Offset Model: refused when the model is empty or flat; otherwise its form: Offset Distance, 0.125
//!   inch or 2.5 mm at first, at most 10% of the model's smaller side, and Clip Z values to Zero Plane (off at
//!   first). The offset itself is a ball's: each point takes the highest of `h + sqrt(d² - r²)` over the heights
//!   within `d`, the ball spanning `int(d / cell + 0.5) + 1` cells. Inward, the heights are turned upside down
//!   (`× -1`), offset outward and turned back, and places that had nothing keep nothing. The new component is
//!   called "Model With %2.3f Offset".
//! - Slice Model: refused with nothing in the model or a model no taller than the material. Its form takes a slice
//!   thickness, or a number of slices (the model's height divided by it); there are `int(height / thickness)`
//!   slices, one more if over 0.00001 is left. Slice `i` keeps every place at or above its bottom, as
//!   `min(h, top) - bottom`, in a component "Slice i" on a level of that name; with Create Boundary Vectors each
//!   gets the outline where the model reaches its bottom, and where it reaches its top when it isn't the last, on a
//!   layer of the same name. One step to undo, "Slice Model".
//! - Create Component from Toolpath Preview: needs a carve preview. The carved surface is moved by where the model
//!   sits in the material and made a component, "Toolpath Preview"; places still at the untouched surface where
//!   the model has nothing become nothing. Holding Shift makes every place outside the model nothing; holding Ctrl
//!   takes the model away from the preview.
//! - Create Component with Draft from Visible Model ("Add Draft to Model"): refused when the model is empty or flat;
//!   its form has a Draft Angle slider from 0 to 45 degrees, 10 at first. The draft: with `t = tan(angle)`, angles
//!   over 0 and up to 65, each point takes the highest `h - r / t` of the heights within
//!   `t × (highest - lowest) × 1.01`, its own included, kept only between the model's lowest and highest points.
//!   The new component is called "Model With %2.1f° Draft".
//! - Turn and Spin: every selected object must be a vector; the first is made into lines at a cell's third and
//!   read as a profile: its offset from the line between its ends, sampled every third of a cell and blended
//!   between. Turn (ends at least two cells apart) rotates it about that line: a point at distance `d` from it,
//!   level with `t` along it, gets `sqrt(r(t)² - d²)` with `r = |profile(t)|`. Spin (the vector turned to start at
//!   its left end) spins it about that end: a point `ρ` from it gets `profile(ρ / length)`. Both keep the higher
//!   of what's there when combining.
//! - Split Selected Component ("Split the selected component using a vector"): the selection must be exactly two
//!   objects, one component and one vector; the component must be visible (checked while baking it); the vector
//!   must cut it into two separate areas that both hold some of its heights. It is one step to undo, "Split
//!   Component".

use crate::geom::Path;
use crate::i18n::tr;
use crate::model3d::clip3d::components_bbox;
use crate::model3d::gridtools::{
    board_bands, draft_grid, emboss_grids, emboss_heights, offset_grid, slice_bands, slice_of, smoothed, split_parts, texture_grid,
    turned_grid, DRAFT_MOST, DRAFT_REACH, EMBOSS_SCALE_LEAST, EMBOSS_SCALE_MOST, MOST_SLICES, TEXTURE_MOST, TEXTURE_SPACING_LEAST,
};
use crate::model3d::relief::{self, Combine, Component, Grid, Profile};
use crate::ui::app::App;
use crate::ui::dialog;

// The calculations are in the core (gridtools, clip3d); the rest of the program still asks for these here.
pub(crate) use crate::model3d::clip3d::{clip3d_text, read_clip3d, shift_component, CLIP3D_EXTENSION};
pub(crate) use crate::model3d::gridtools::{outline_of, surface_from, EmbossForm, TextureForm};

/// The Create Component from Visible Model command: the number its menu entry goes by.
pub(crate) const VISIBLE_MODEL_COMMAND: u32 = 33743;
/// The Add Zero Plane command: the number its menu entry goes by.
pub(crate) const ZERO_PLANE_COMMAND: u32 = 33643;
/// Emboss Component.
pub(crate) const EMBOSS_COMMAND: u32 = 33689;
/// Create a textured area component.
pub(crate) const TEXTURE_AREA_COMMAND: u32 = 33697;
/// Export Component as a 3d Clipart File.
pub(crate) const EXPORT_CLIP3D_COMMAND: u32 = 33605;
/// The Create Vector Boundary Around Selected Components command: the number its menu entry goes by.
pub(crate) const BOUNDARY_COMMAND: u32 = 33355;
/// The Reset Inside Selected Vectors command: the number its menu entry goes by.
pub(crate) const RESET_INSIDE_COMMAND: u32 = 33196;
/// The Reset Outside Selected Vectors command: the number its menu entry goes by.
pub(crate) const RESET_OUTSIDE_COMMAND: u32 = 33197;
/// The Scale Model Z Height command: the number its menu entry goes by.
pub(crate) const SCALE_Z_COMMAND: u32 = 33228;
/// The Smooth Selected Components command: the number its menu entry goes by.
pub(crate) const SMOOTH_COMMAND: u32 = 33227;
/// The Bake Components command: the number its menu entry goes by.
pub(crate) const BAKE_COMMAND: u32 = 33332;
/// The Split Selected Component command: the number its menu entry goes by.
pub(crate) const SPLIT_COMMAND: u32 = 33341;
/// The Create an Offset Model command: the number its menu entry goes by.
pub(crate) const OFFSET_MODEL_COMMAND: u32 = 33692;
/// The Slice Model command: the number its menu entry goes by.
pub(crate) const SLICE_COMMAND: u32 = 33237;
/// The Create Component from Toolpath Preview command: the number its menu entry goes by.
pub(crate) const PREVIEW_COMPONENT_COMMAND: u32 = 33247;
/// The Create Component with Draft from Visible Model command: the number its menu entry goes by.
pub(crate) const DRAFT_COMMAND: u32 = 33608;
/// The Turn and Spin command: the number its menu entry goes by.
pub(crate) const TURN_SPIN_COMMAND: u32 = 33708;

/// The draft angle the form starts at, in degrees.
pub(crate) const DRAFT_ANGLE: f64 = 10.0;
/// The largest draft angle the slider offers, in degrees.
const DRAFT_SLIDER_MOST: f64 = 45.0;

/// The Offset Model form's first distance on a job in inches, in inches.
pub(crate) const OFFSET_DISTANCE_INCH: f64 = 0.125;
/// The Offset Model form's first distance on a job in millimetres, in millimetres.
const OFFSET_DISTANCE_MM: f64 = 2.5;
/// The longest offset, as a share of the model's smaller side.
const OFFSET_MOST_SHARE: f64 = 0.1;
/// Burin works the offset out on a grid where the ball spans at most this many cells, so a large offset
/// doesn't take minutes. **Chosen for Burin.**
const OFFSET_MOST_CELLS: f64 = 32.0;

/// How much a smoothed component takes from its softened self, at first: it
/// starts at 0.5 and shows as a percentage.
const SMOOTH_BLEND: f64 = 0.5;

/// The Turn and Spin window's choices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TurnForm {
    pub turn: bool,
    pub scale_to_height: bool,
    pub height: f64,
}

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

/// The Offset Model window's choices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OffsetForm {
    pub distance: f64,
}

/// The Smooth window's choices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SmoothForm {
    pub blend: f64,
    /// Leaves places with nothing as they are, rather than letting the edges spread into them.
    pub keep_empty: bool,
}

impl Default for SmoothForm {
    fn default() -> Self {
        SmoothForm { blend: SMOOTH_BLEND, keep_empty: true }
    }
}

/// The 3D model tools' windows, and what each was last set to.
#[derive(Default)]
pub(crate) struct ModelToolsState {
    /// The Scale Model Z Height window, with the height asked for.
    pub scale_z: Option<f64>,
    pub smooth: Option<crate::ui::model::modeltools::SmoothForm>,
    pub offset: Option<crate::ui::model::modeltools::OffsetForm>,
    pub texture: Option<crate::ui::model::modeltools::TextureForm>,
    pub emboss: Option<crate::ui::model::modeltools::EmbossForm>,
    pub sweep: Option<crate::model3d::sweep::SweepForm>,
    pub extrude: Option<crate::model3d::sweep::ExtrudeForm>,
    /// The texture settings last used, offered again.
    pub last_texture: Option<crate::ui::model::modeltools::TextureForm>,
    pub slice: Option<crate::ui::model::modeltools::SliceForm>,
    /// The Add Draft form's angle while it is open, and the last angle used.
    pub draft: Option<f64>,
    pub last_draft: Option<f64>,
    pub turn: Option<crate::ui::model::modeltools::TurnForm>,
    /// Turn or Spin, and the height, as last used.
    pub turn_mode: Option<bool>,
    pub turn_height: Option<f64>,
    /// The last offset used, which the form starts from next time.
    pub last_offset: Option<f64>,
}

impl App {
    /// Splits the selected component in two with the one selected vector.
    pub(crate) fn split_component(&mut self) {
        let vectors: Vec<&crate::ui::app::Vector> = self.chosen_vectors().collect();
        let Some(i) = self.selected_comp.filter(|i| *i < self.doc.components.len() && vectors.len() == 1) else {
            self.message = Some(tr("To split a component, select a single component and a single vector to split with. To split several components, bake them into one first.").into());
            return;
        };
        if !self.doc.components[i].visible {
            self.message = Some(tr("The selected component is not visible. To work with a selected component it must be visible.").into());
            return;
        }
        let paths = vectors[0].paths.clone();
        let grid = self.component_grid(i);
        let Some(parts) = split_parts(&grid, &paths) else {
            self.message = Some(tr("The selected vector did not make two components. It must split the component into two separate areas, both holding some of its heights.").into());
            return;
        };
        let half = |side: bool| Grid {
            data: grid.data.iter().zip(&parts).map(|(h, p)| if *p == Some(side) { *h } else { 0.0 }).collect(),
            ..grid.clone()
        };
        let (first, second) = (half(true), half(false));
        self.checkpoint();
        let mut other = self.doc.components[i].clone();
        other.name = tf!("{} (2)", other.name);
        self.replace_heights(i, &first);
        if let Some((surface, top)) = surface_from(&second) {
            other.paths = outline_of(&second);
            other.surface = Some(surface);
            other.file = None;
            other.height = top;
            other.base = 0.0;
            other.profile = Profile::Flat;
            other.shaping = None;
            self.doc.components.insert(i + 1, other);
        }
        self.selected_comp = Some(i);
        self.status = tr("Split the component in two along the vector.").into();
    }

    pub(crate) fn component_grid(&self, i: usize) -> Grid {
        let j = &self.doc.job;
        relief::component_height(&self.doc.components[i], j.width, j.height, j.points())
    }

    pub(crate) fn component_from_visible_model(&mut self) {
        self.refresh_model();
        let Some(model) = self.model.clone() else {
            self.message = Some(tr("There must be one or more components visible to be able to create a copy.").into());
            return;
        };
        let (lo, hi) = model.data.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
        let Some((surface, top)) = surface_from(&model).filter(|_| lo < hi) else {
            self.message = Some(tr("There must be one or more components visible to be able to create a copy.").into());
            return;
        };
        self.checkpoint();
        let paths = outline_of(&model);
        self.doc.components.push(Component {
            name: tr("Copy of Visible Model").into(),
            paths,
            profile: Profile::Flat,
            height: top,
            base: 0.0,
            combine: Combine::Add,
            visible: true,
            surface: Some(surface),
            whole: false,
            ..Default::default()
        });
        self.selected_comp = Some(self.doc.components.len() - 1);
        self.model_dirty = true;
        self.dirty = true;
        self.status = tr("Made a component from the visible model; the components it came from are still there.").into();
    }

    pub(crate) fn boundary_around_component(&mut self) {
        let Some(i) = self.selected_comp.filter(|i| *i < self.doc.components.len()) else {
            self.message = Some(tr("There are no selected components. Select the component to outline first.").into());
            return;
        };
        let paths = outline_of(&self.component_grid(i));
        if paths.is_empty() {
            self.status = tr("This component has nothing to outline.").into();
            return;
        }
        self.checkpoint();
        let id = self.doc.add_vector(paths, crate::ui::app::Prim::Free);
        self.selected = vec![id];
        self.dirty = true;
        self.status = tr("Added the outline of the component.").into();
    }

    /// Empties the selected component inside, or outside, the selected closed shapes.
    pub(crate) fn reset_component(&mut self, inside: bool) {
        let shapes: Vec<Path> = self.chosen_vectors().flat_map(|v| v.paths.iter().cloned()).filter(|p| p.closed).collect();
        let Some(i) = self.selected_comp.filter(|i| *i < self.doc.components.len() && !shapes.is_empty()) else {
            self.message = Some(tr("Select a component and at least one closed shape to trim it with.").into());
            return;
        };
        let mut grid = self.component_grid(i);
        let mask = relief::raster_mask(&shapes, grid.nx, grid.ny, grid.cell);
        for (h, m) in grid.data.iter_mut().zip(mask) {
            if m == inside {
                *h = 0.0;
            }
        }
        self.checkpoint();
        self.replace_heights(i, &grid);
    }

    /// Puts a component's new heights back, as a grid of its own.
    pub(crate) fn replace_heights(&mut self, i: usize, grid: &Grid) {
        let c = &mut self.doc.components[i];
        match surface_from(grid) {
            Some((surface, top)) => {
                c.surface = Some(surface);
                c.file = None;
                c.height = top;
                c.base = 0.0;
                c.profile = Profile::Flat;
                c.shaping = None;
                c.paths = outline_of(grid);
            }
            None => {
                self.doc.components.remove(i);
                self.selected_comp = None;
            }
        }
        self.model_dirty = true;
        self.dirty = true;
    }

    /// Smooths the selected component (refused with no component visible
    /// or none selected).
    pub(crate) fn smooth_component(&mut self, form: SmoothForm) -> bool {
        if !self.doc.components.iter().any(|c| self.doc.is_in_model(c)) {
            self.message = Some(tr("There must be one or more components visible to be able to smooth them.").into());
            return false;
        }
        let Some(i) = self.selected_comp.filter(|i| *i < self.doc.components.len()) else {
            self.message = Some(tr("To smooth a component, select it first.").into());
            return false;
        };
        let grid = smoothed(&self.component_grid(i), form.blend, form.keep_empty);
        self.checkpoint();
        self.replace_heights(i, &grid);
        true
    }

    /// Bakes the selected component: its shape, base and height become heights of its own, which
    /// later changes then work on (this version bakes one component).
    pub(crate) fn bake_component(&mut self) {
        let Some(i) = self.selected_comp.filter(|i| *i < self.doc.components.len()) else {
            self.message = Some(tr("Select the component to bake first.").into());
            return;
        };
        let grid = self.component_grid(i);
        self.checkpoint();
        self.replace_heights(i, &grid);
        self.status = tr("The component's shape and heights are baked into it.").into();
    }

    pub(crate) fn smooth_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.model_tools.smooth else { return };
        let mut open = true;
        let (mut apply, mut cancel) = (false, false);
        dialog::tool_window(ctx, tr("Smooth Components"), "smooth", &mut open).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Smoothing:"));
                let mut percent = form.blend * 100.0;
                if crate::ui::number(ui, &mut percent, 50.0) {
                    form.blend = (percent / 100.0).clamp(0.0, 1.0);
                }
                ui.label("%");
            });
            ui.checkbox(&mut form.keep_empty, tr("Keep empty places empty"));
            ui.horizontal(|ui| {
                apply = ui.button(tr("OK")).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        self.model_tools.smooth = if apply || cancel || !open { None } else { Some(form) };
        if apply {
            self.smooth_component(form);
        }
    }

    /// Add Zero Plane: a flat component at height 0 over the whole job,
    /// called "Zero Plane", combining by Add, so dishes subtracted after it go below zero.
    /// It goes first in the combine order, under everything, which is where it does its work.
    pub(crate) fn add_zero_plane(&mut self) {
        self.checkpoint();
        let (w, h) = (self.doc.job.width, self.doc.job.height);
        let paths = vec![Path::closed(vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]])];
        let plane = Component {
            name: tr("Zero Plane").into(),
            paths,
            profile: Profile::Flat,
            height: 0.0,
            base: 0.0,
            combine: Combine::Add,
            visible: true,
            surface: None,
            whole: true,
            ..Default::default()
        };
        self.doc.components.insert(0, plane);
        self.selected_comp = Some(0);
        self.model_dirty = true;
        self.carve.sim = None;
        self.status = tr("Added a zero plane under the model: shapes subtracted from it now go below zero.").into();
    }

    /// Create Texture Area: needs one component, the tile; closed shapes chosen as well bound it,
    /// or else it fills the job.
    pub(crate) fn open_texture_area(&mut self) {
        if self.selected_comp.is_none_or(|i| i >= self.doc.components.len()) {
            self.message =
                Some(tr("Choose the component to repeat in the Modeling tab, and closed shapes to bound it if you like.").into());
            return;
        }
        self.model_tools.texture = Some(self.model_tools.last_texture.unwrap_or_default());
    }

    /// Makes the textured area: a new component of the tile repeated, inside the chosen closed
    /// shapes or over the whole job. The tile is hidden then.
    pub(crate) fn texture_area(&mut self, form: TextureForm) -> bool {
        let Some(i) = self.selected_comp.filter(|&i| i < self.doc.components.len()) else { return false };
        let j = self.doc.job.clone();
        let tile = self.component_grid(i);
        let bounds: Vec<Path> = self.chosen_vectors().flat_map(|v| v.paths.iter().filter(|p| p.closed).cloned()).collect();
        let (bounds, lo) = match crate::geom::bbox(&bounds) {
            Some((lo, _)) if !bounds.is_empty() => (bounds, lo),
            _ => (vec![Path::closed(vec![[0.0, 0.0], [j.width, 0.0], [j.width, j.height], [0.0, j.height]])], [0.0, 0.0]),
        };
        let mask = relief::raster_mask(&bounds, tile.nx, tile.ny, tile.cell);
        let Some(grid) = texture_grid(&tile, form, lo, &mask) else {
            self.message = Some(tr("The chosen component has nothing in it to repeat.").into());
            return false;
        };
        let Some((surface, top)) = surface_from(&grid) else {
            self.message = Some(tr("After fitting the texture inside its boundary, no areas remained to texture.").into());
            return false;
        };
        self.checkpoint();
        let combine = self.doc.components[i].combine;
        self.doc.components[i].visible = false;
        let n = self.doc.components.iter().filter(|c| c.name.starts_with(tr("Texture Area"))).count() + 1;
        let name = tf!("Texture Area {n}");
        self.doc.components.push(Component {
            name,
            paths: bounds,
            profile: Profile::Flat,
            height: top,
            base: 0.0,
            combine,
            visible: true,
            surface: Some(surface),
            whole: false,
            ..Default::default()
        });
        self.selected_comp = Some(self.doc.components.len() - 1);
        self.model_tools.last_texture = Some(form.clamped());
        self.model_dirty = true;
        self.carve.sim = None;
        self.dirty = true;
        true
    }

    pub(crate) fn texture_area_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.model_tools.texture else { return };
        let mut open = true;
        let (mut apply, mut cancel) = (false, false);
        dialog::tool_window(ctx, tr("Create Texture Area"), "texture-area", &mut open).show(ctx, |ui| {
            ui.set_max_width(320.0);
            ui.label(egui::RichText::new(tr("The chosen component is repeated inside the chosen closed shapes, or over the whole job. Values are percent of its size.")).size(12.0).color(crate::ui::theme::MUTED()));
            for (label, values, least) in [(tr("Spacing"), &mut form.spacing, TEXTURE_SPACING_LEAST), (tr("Shift every other row or column"), &mut form.shift, 0.0)] {
                ui.label(egui::RichText::new(label).strong());
                for (k, axis) in ["X", "Y"].into_iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(axis);
                        ui.add(egui::Slider::new(&mut values[k], least..=TEXTURE_MOST).suffix(" %").fixed_decimals(1));
                    });
                }
            }
            ui.label(egui::RichText::new(tr("Mirror")).strong());
            // Two by two, as the tiles lie: the top pair first on screen, the tile itself bottom left.
            let names = [tr("None"), tr("Left to right"), tr("Top to bottom"), tr("Both")];
            for row in [[2usize, 3], [0, 1]] {
                ui.horizontal(|ui| {
                    for k in row {
                        let m = form.mirror[k] as usize;
                        if ui.add(egui::Button::new(names[m]).min_size(egui::vec2(110.0, 22.0))).on_hover_text(tr("Click to change how this tile of each group of four is mirrored")).clicked() {
                            form.mirror[k] = ((m + 1) % 4) as u8;
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                apply = ui.button(tr("Apply")).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        let done = apply && self.texture_area(form);
        self.model_tools.texture = if done || cancel || !open { None } else { Some(form) };
    }

    /// Emboss Component: the chosen component, flattened to the shape of its slopes.
    pub(crate) fn open_emboss(&mut self) {
        if self.selected_comp.is_none_or(|i| i >= self.doc.components.len()) {
            self.message = Some(tr("Choose the component to emboss in the Modeling tab.").into());
            return;
        }
        self.model_tools.emboss = Some(EmbossForm::default());
    }

    pub(crate) fn emboss_component(&mut self, form: EmbossForm) -> bool {
        let Some(i) = self.selected_comp.filter(|&i| i < self.doc.components.len()) else { return false };
        let grid = self.component_grid(i);
        let (lo, hi) = grid.data.iter().filter(|h| **h != 0.0).fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
        if lo > hi {
            self.message = Some(tr("The chosen component has nothing in it to emboss.").into());
            return false;
        }
        let grids = emboss_grids(&grid);
        let out = emboss_heights(&grids, &grid, form, lo.min(0.0) as f64, hi as f64);
        let Some((surface, top)) = surface_from(&out) else {
            self.message = Some(tr("The chosen component has nothing in it to emboss.").into());
            return false;
        };
        self.checkpoint();
        let c = &mut self.doc.components[i];
        c.surface = Some(surface);
        c.height = top;
        c.profile = Profile::Flat;
        c.shaping = None;
        c.base = 0.0;
        self.model_dirty = true;
        self.carve.sim = None;
        self.dirty = true;
        true
    }

    pub(crate) fn emboss_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.model_tools.emboss else { return };
        let mut open = true;
        let (mut apply, mut cancel) = (false, false);
        dialog::tool_window(ctx, tr("Emboss Component"), "emboss", &mut open).show(ctx, |ui| {
            ui.set_max_width(320.0);
            // The warning is shown in the form rather than before it.
            ui.label(
                egui::RichText::new(tr("Embossing is meant for imported components or 3D models, and works best with high relief."))
                    .size(12.0)
                    .color(crate::ui::theme::MUTED()),
            );
            let mut scale = form.scale * 100.0;
            ui.horizontal(|ui| {
                ui.label(tr("Scale Height"));
                ui.add(
                    egui::Slider::new(&mut scale, EMBOSS_SCALE_LEAST * 100.0..=EMBOSS_SCALE_MOST * 100.0).suffix(" %").fixed_decimals(0),
                );
            });
            form.scale = scale / 100.0;
            let mut smooth = form.smoothness * 100.0;
            ui.horizontal(|ui| {
                ui.label(tr("Detail Smoothness"));
                ui.add(egui::Slider::new(&mut smooth, 0.0..=100.0).fixed_decimals(0));
            });
            form.smoothness = smooth / 100.0;
            ui.horizontal(|ui| {
                apply = ui.button(tr("Apply")).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        let done = apply && self.emboss_component(form);
        self.model_tools.emboss = if done || cancel || !open { None } else { Some(form) };
    }

    /// Export as 3D Clipart: the whole model, every component in its order, to a
    /// file that File > Import, dropping it on the window or the Clipart tab bring into any job.
    /// The component tree is walked from its top, and it refuses when the
    /// composite model is empty. The name offered is the job's.
    pub(crate) fn export_3d_clipart(&mut self) {
        self.refresh_model();
        let empty = self.model.as_ref().is_none_or(|m| m.data.iter().all(|v| *v == 0.0)) && !self.doc.components.iter().any(|c| c.whole);
        if self.doc.components.is_empty() || empty {
            self.message = Some(
                tr("There are no visible components. There must be shapes in the model to be able to export it as 3D clipart.").into(),
            );
            return;
        }
        let stem =
            self.path.as_ref().and_then(|p| p.file_stem()).map_or_else(|| tr("model").to_string(), |s| s.to_string_lossy().to_string());
        let name = format!("{stem}.{CLIP3D_EXTENSION}");
        let Some(path) =
            crate::platform::FileDialog::new().add_filter(tr("3D Clipart"), &[CLIP3D_EXTENSION]).set_file_name(&name).save_file()
        else {
            return;
        };
        match crate::platform::write(&path, clip3d_text(&self.doc.components)) {
            Ok(()) => self.status = tf!("Exported {}", path.display()),
            Err(e) => self.message = Some(tr("Failed to write clipart data").to_string() + &format!(" ({}: {e})", path.display())),
        }
    }

    /// Adds a piece of 3D clipart to the job: its components, together in the middle of the job,
    /// after the ones already there; the last one is chosen.
    pub(crate) fn insert_3d_clipart(&mut self, mut cs: Vec<Component>) {
        if cs.is_empty() {
            return;
        }
        if let Some((lo, hi)) = components_bbox(&cs) {
            let (j, mid) = (&self.doc.job, [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]);
            let d = [j.width / 2.0 - mid[0], j.height / 2.0 - mid[1]];
            for c in &mut cs {
                shift_component(c, d);
            }
        }
        cs.iter_mut().for_each(|c| c.level = None);
        self.checkpoint();
        self.doc.components.extend(cs);
        self.selected_comp = Some(self.doc.components.len() - 1);
        self.model_dirty = true;
        self.carve.sim = None;
    }

    pub(crate) fn import_3d_clipart(&mut self, path: &std::path::Path) -> Result<(), String> {
        let bytes = crate::platform::read(path).map_err(|e| tf!("Could not read {}: {e}", path.display()))?;
        let cs = read_clip3d(&String::from_utf8_lossy(&bytes))?;
        self.insert_3d_clipart(cs);
        Ok(())
    }

    /// The highest point of the model now.
    pub(crate) fn model_top(&mut self) -> Option<f64> {
        self.refresh_model();
        self.model.as_ref().map(|m| m.max() as f64).filter(|t| *t > 0.0)
    }

    /// Scales every visible component's height so the model's highest point is `wanted`.
    pub(crate) fn scale_model_height(&mut self, wanted: f64) -> bool {
        let Some(top) = self.model_top() else {
            self.message = Some(tr("There must be shapes in the model to be able to scale it.").into());
            return false;
        };
        if wanted <= 0.0 {
            return false;
        }
        let k = wanted / top;
        self.checkpoint();
        let crate::ui::app::Doc { components, levels, .. } = &mut self.doc;
        for c in components.iter_mut().filter(|c| crate::model3d::levels::is_shown(c, levels)) {
            c.height *= k;
            c.base *= k;
            if let Some(limit) = c.shaping.as_mut().and_then(|s| s.limit.as_mut()) {
                *limit *= k;
            }
        }
        self.model_dirty = true;
        self.dirty = true;
        true
    }

    pub(crate) fn scale_z_window(&mut self, ctx: &egui::Context) {
        let Some(mut wanted) = self.model_tools.scale_z else { return };
        let mut open = true;
        let (mut apply, mut cancel) = (false, false);
        let top = self.model.as_ref().map_or(0.0, |m| m.max() as f64);
        let unit = self.doc.job.unit();
        dialog::tool_window(ctx, tr("Scale Model Z Height"), "scale-z", &mut open).show(ctx, |ui| {
            ui.label(tf!("The model's highest point is {} {} now.", crate::cam::toolpath::trim(top), unit));
            ui.horizontal(|ui| {
                ui.label(tr("New height:"));
                crate::ui::number(ui, &mut wanted, 60.0);
                ui.label(unit);
            });
            ui.label(
                egui::RichText::new(tr("Every visible component is scaled up or down by the same amount."))
                    .size(12.0)
                    .color(crate::ui::theme::MUTED()),
            );
            ui.horizontal(|ui| {
                apply = ui.add_enabled(wanted > 0.0, egui::Button::new(tr("OK"))).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        self.model_tools.scale_z = if apply || cancel || !open { None } else { Some(wanted) };
        if apply {
            self.scale_model_height(wanted);
        }
    }

    /// The visible model's lowest and highest points, as a grid at the job's resolution.
    fn model_range(&self) -> Option<(Grid, f64, f64)> {
        let j = &self.doc.job;
        let model = self.doc.model_heights(j.points())?;
        let (lo, hi) = model.data.iter().filter(|h| **h > 0.0).fold((f32::MAX, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
        (hi > 0.0).then_some((model, lo as f64, hi as f64))
    }

    /// Opens the Turn and Spin form.
    pub(crate) fn open_turn_spin(&mut self) {
        let height = self.model_tools.turn_height.unwrap_or(self.doc.job.thickness / 2.0);
        self.model_tools.turn = Some(TurnForm { turn: self.model_tools.turn_mode.unwrap_or(true), scale_to_height: false, height });
    }

    /// Makes a component by turning or spinning the first selected vector.
    pub(crate) fn turn_spin(&mut self, form: TurnForm) -> bool {
        let vectors: Vec<&crate::ui::app::Vector> =
            self.selected.iter().filter_map(|id| self.doc.vectors.iter().find(|v| v.id == *id)).collect();
        let Some(path) = vectors.first().and_then(|v| v.paths.first()).cloned() else {
            self.message = Some(tr("Select a vector to turn or spin.").into());
            return false;
        };
        let j = &self.doc.job;
        let mut grid = match turned_grid(&path, form.turn, j.width, j.height, j.points()) {
            Ok(g) => g,
            Err(why) => {
                self.message = Some(why);
                return false;
            }
        };
        let top = grid.max();
        if form.scale_to_height && top > 0.0 && form.height > 0.0 {
            let k = (form.height / top as f64) as f32;
            grid.data.iter_mut().for_each(|h| *h *= k);
        }
        let Some((surface, height)) = surface_from(&grid) else {
            self.message = Some(tr("The vector makes no shape: draw it on the side above the line between its ends.").into());
            return false;
        };
        self.checkpoint();
        self.doc.components.push(Component {
            name: tr("Turned Component").into(),
            paths: outline_of(&grid),
            profile: Profile::Flat,
            height,
            base: 0.0,
            combine: Combine::Merge,
            visible: true,
            surface: Some(surface),
            whole: false,
            ..Default::default()
        });
        self.selected_comp = Some(self.doc.components.len() - 1);
        self.model_tools.turn_mode = Some(form.turn);
        self.model_tools.turn_height = Some(form.height);
        self.model_dirty = true;
        self.dirty = true;
        true
    }

    pub(crate) fn turn_spin_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.model_tools.turn else { return };
        let mut open = true;
        let (mut apply, mut close) = (false, false);
        let unit = self.doc.job.unit();
        dialog::tool_window(ctx, tr("Turn and Spin"), "turn-spin", &mut open).show(ctx, |ui| {
            ui.radio_value(&mut form.turn, true, tr("Turn (rotate) around line from start point to end point"));
            ui.radio_value(&mut form.turn, false, tr("Spin around left end point"));
            ui.checkbox(&mut form.scale_to_height, tr("Scale To Exact Height"));
            ui.add_enabled_ui(form.scale_to_height, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr("Height:"));
                    crate::ui::number(ui, &mut form.height, 60.0);
                    ui.label(unit);
                });
            });
            ui.horizontal(|ui| {
                apply = ui.button(tr("Apply")).clicked();
                close = ui.button(tr("Close")).clicked();
            });
        });
        if apply {
            self.turn_spin(form);
        }
        self.model_tools.turn = if close || !open { None } else { Some(form) };
    }

    /// Opens the Add Draft form, or says why it can't.
    pub(crate) fn open_draft_model(&mut self) {
        if self.model_top().is_none() {
            self.message =
                Some(tr("There are no components. There must be one or more components visible to be able to add draft.").into());
            return;
        }
        self.model_tools.draft = Some(self.model_tools.last_draft.unwrap_or(DRAFT_ANGLE));
    }

    /// Adds a component that is the visible model with draft.
    pub(crate) fn draft_model(&mut self, angle: f64) -> bool {
        let j = &self.doc.job;
        let Some(model) = self.doc.model_heights(j.points()).filter(|g| g.data.iter().any(|v| *v > 0.0)) else {
            self.message =
                Some(tr("There are no components. There must be one or more components visible to be able to add draft.").into());
            return false;
        };
        let (lo, hi) = model.data.iter().filter(|h| **h > 0.0).fold((f32::MAX, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
        // A grid on which the cone spans at most 32 cells, so a steep model doesn't take minutes.
        let reach = angle.clamp(0.0, DRAFT_MOST).to_radians().tan() * (hi - lo) as f64 * DRAFT_REACH;
        let points = if reach > 0.0 {
            j.points().min((j.width * j.height / (reach / OFFSET_MOST_CELLS).powi(2)) as usize).max(10_000)
        } else {
            j.points()
        };
        let model = if points < j.points() { self.doc.model_heights(points).unwrap_or(model) } else { model };
        let drafted = draft_grid(&model, angle);
        let Some((surface, top)) = surface_from(&drafted) else { return false };
        self.checkpoint();
        let name = tf!("Model With {}° Draft", format!("{angle:.1}"));
        self.doc.components.push(Component {
            name,
            paths: outline_of(&drafted),
            profile: Profile::Flat,
            height: top,
            base: 0.0,
            combine: Combine::Merge,
            visible: true,
            surface: Some(surface),
            whole: false,
            ..Default::default()
        });
        self.selected_comp = Some(self.doc.components.len() - 1);
        self.model_tools.last_draft = Some(angle);
        self.model_dirty = true;
        self.dirty = true;
        true
    }

    pub(crate) fn draft_model_window(&mut self, ctx: &egui::Context) {
        let Some(mut angle) = self.model_tools.draft else { return };
        let mut open = true;
        let (mut apply, mut close) = (false, false);
        dialog::tool_window(ctx, tr("Add Draft to Model"), "draft-model", &mut open).show(ctx, |ui| {
            ui.set_max_width(320.0);
            ui.label(
                egui::RichText::new(tr(
                    "Adjust the angle and press Apply to create a new component: the visible model with the draft angle added.",
                ))
                .size(12.0)
                .color(crate::ui::theme::MUTED()),
            );
            ui.horizontal(|ui| {
                ui.label(tr("Draft Angle"));
                ui.add(egui::Slider::new(&mut angle, 0.0..=DRAFT_SLIDER_MOST).step_by(1.0).suffix("°"));
            });
            ui.horizontal(|ui| {
                apply = ui.add_enabled(angle > 0.0, egui::Button::new(tr("Apply"))).clicked();
                close = ui.button(tr("Close")).clicked();
            });
        });
        if apply {
            self.draft_model(angle);
        }
        self.model_tools.draft = if close || !open { None } else { Some(angle) };
    }

    /// Makes a component from the carve preview.
    pub(crate) fn component_from_preview(&mut self) -> bool {
        let Some(sim) = self.carve.sim.as_ref() else {
            self.message = Some(tr("There's no toolpath preview yet. Preview a toolpath first.").into());
            return false;
        };
        let j = &self.doc.job;
        let model = self.doc.model_heights(j.points());
        let highest = model.as_ref().map_or(0.0, |m| m.max() as f64);
        // The model's height 0, as a depth below the material's top.
        let zero = self.doc.machine.model_top(j.thickness, highest) as f32;
        let g = &sim.grid;
        let mut out = g.clone();
        for iy in 0..g.ny {
            for ix in 0..g.nx {
                let k = iy * g.nx + ix;
                let surface = g.data[k];
                let empty_model = model.as_ref().is_none_or(|m| m.sample(ix as f64 * g.cell, iy as f64 * g.cell) <= 0.0);
                out.data[k] = if surface >= 0.0 && empty_model { 0.0 } else { (surface + zero).max(0.0) };
            }
        }
        let Some((surface, top)) = surface_from(&out) else {
            self.message = Some(tr("The toolpath preview has nothing above the model's zero to make a component from.").into());
            return false;
        };
        self.checkpoint();
        self.doc.components.push(Component {
            name: tr("Toolpath Preview").into(),
            paths: outline_of(&out),
            profile: Profile::Flat,
            height: top,
            base: 0.0,
            combine: Combine::Add,
            visible: true,
            surface: Some(surface),
            whole: false,
            ..Default::default()
        });
        self.selected_comp = Some(self.doc.components.len() - 1);
        self.model_dirty = true;
        self.dirty = true;
        self.status = tr("Made a component from the toolpath preview.").into();
        true
    }

    /// Opens the Slice Model form, or says why there's nothing to slice.
    pub(crate) fn open_slice_model(&mut self) {
        let Some((_, lo, hi)) = self.model_range() else {
            self.message = Some(tr("The model is empty. There is nothing to slice.").into());
            return;
        };
        let thickness = self.doc.job.thickness;
        if hi - lo <= thickness {
            self.message = Some(tr("The model fits into the material thickness. When the model is no taller than the material, there is no need to slice it.").into());
            return;
        }
        let count = slice_bands(lo, hi, thickness).len().max(1);
        self.model_tools.slice =
            Some(SliceForm { by_count: false, thickness, count, boundaries: true, uneven: false, boards: vec![thickness] });
    }

    /// Cuts the visible model into slices, each a component of its own.
    pub(crate) fn slice_model(&mut self, form: SliceForm) -> bool {
        let Some((model, lo, hi)) = self.model_range() else {
            self.message = Some(tr("The model is empty. There is nothing to slice.").into());
            return false;
        };
        let bands = form.bands(lo, hi);
        if bands.is_empty() {
            return false;
        }
        self.checkpoint();
        let last = bands.len() - 1;
        for (i, (bottom, top)) in bands.into_iter().enumerate() {
            let name = tf!("Slice {}", i + 1);
            let slice = slice_of(&model, bottom, top);
            if let Some((surface, height)) = surface_from(&slice) {
                // The slices start hidden, so the model looks as it did.
                self.doc.components.push(Component {
                    name: name.clone(),
                    paths: outline_of(&slice),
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
            if form.boundaries {
                let above = |z: f64| Grid {
                    data: model.data.iter().map(|h| if *h > 0.0 && *h as f64 >= z { 1.0 } else { 0.0 }).collect(),
                    ..model.clone()
                };
                let mut paths = outline_of(&above(bottom));
                if i < last {
                    paths.extend(outline_of(&above(top)));
                }
                if !paths.is_empty() {
                    let layer = match self.doc.layers.iter().position(|l| l.name == name) {
                        Some(k) => k,
                        None => {
                            self.doc.layers.push(crate::ui::app::Layer::named(&name));
                            self.doc.layers.len() - 1
                        }
                    };
                    let id = self.doc.new_id();
                    self.doc.vectors.push(crate::ui::app::Vector {
                        id,
                        paths,
                        layer,
                        prim: crate::ui::app::Prim::Free,
                        construction: false,
                        members: Vec::new(),
                        dimension: None,
                        on_curve: None,
                        turn: 0.0,
                        piece: None,
                        face: self.doc.active_face,
                        sheet: self.doc.active_sheet,
                    });
                }
            }
        }
        self.model_dirty = true;
        self.dirty = true;
        self.status = tr("Sliced the model; the slices are hidden components, one per slice.").into();
        true
    }

    pub(crate) fn slice_model_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.model_tools.slice.clone() else { return };
        let mut open = true;
        let (mut apply, mut cancel) = (false, false);
        let unit = self.doc.job.unit();
        let range = self.model_range().map(|(_, lo, hi)| (lo, hi));
        let height = range.map_or(0.0, |(lo, hi)| hi - lo);
        let material = self.doc.job.thickness;
        dialog::tool_window(ctx, tr("Slice Model"), "slice-model", &mut open).show(ctx, |ui| {
            ui.label(tf!("Model Thickness: {} {}", crate::cam::toolpath::trim(height), unit));
            ui.label(tf!("Material Thickness: {} {}", crate::cam::toolpath::trim(material), unit));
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
            if ui.radio(form.uneven, tr("Boards of different thicknesses")).clicked() {
                form.uneven = true;
            }
            if form.uneven {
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
            let bands = range.map(|(lo, hi)| form.bands(lo, hi)).unwrap_or_default();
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
            ui.checkbox(&mut form.boundaries, tr("Create Boundary Vectors"));
            ui.horizontal(|ui| {
                apply = ui.add_enabled(!bands.is_empty(), egui::Button::new(tr("Slice Model"))).clicked();
                cancel = ui.button(tr("Close")).clicked();
            });
        });
        let done = apply && self.slice_model(form.clone());
        self.model_tools.slice = if done || cancel || !open { None } else { Some(form) };
    }

    /// Opens the Offset Model form, or says why it can't.
    pub(crate) fn open_offset_model(&mut self) {
        let flat = self.model_top().is_none();
        if flat {
            self.message =
                Some(tr("There are no components visible. There must be one or more components visible to be able to offset.").into());
            return;
        }
        let distance = if self.doc.job.units == crate::ui::app::Units::Mm { OFFSET_DISTANCE_MM } else { OFFSET_DISTANCE_INCH };
        self.model_tools.offset = Some(OffsetForm { distance: self.model_tools.last_offset.unwrap_or(distance) });
    }

    /// Adds a component that is the visible model offset by `d`.
    pub(crate) fn offset_model(&mut self, d: f64) -> bool {
        let j = &self.doc.job;
        let (w, h) = (j.width, j.height);
        let most = w.min(h) * OFFSET_MOST_SHARE;
        if d.abs() > most {
            self.message = Some(tf!("The largest offset is 10% of the model's size ({}).", crate::cam::toolpath::trim(most)));
            return false;
        }
        if d == 0.0 {
            return false;
        }
        let fine = (w * h / (d.abs() / OFFSET_MOST_CELLS).powi(2)) as usize;
        let points = j.points().min(fine).max(10_000);
        let Some(model) = self.doc.model_heights(points).filter(|g| g.data.iter().any(|v| *v > 0.0)) else {
            self.message =
                Some(tr("There are no components visible. There must be one or more components visible to be able to offset.").into());
            return false;
        };
        let moved = offset_grid(&model, d);
        let Some((surface, top)) = surface_from(&moved) else {
            self.message = Some(tr("Nothing of the model is left at this offset.").into());
            return false;
        };
        self.checkpoint();
        let combine = if d > 0.0 { Combine::Merge } else { Combine::Low };
        let name = tf!("Model With {} Offset", format!("{d:.3}"));
        self.doc.components.push(Component {
            name,
            paths: outline_of(&moved),
            profile: Profile::Flat,
            height: top,
            base: 0.0,
            combine,
            visible: true,
            surface: Some(surface),
            whole: false,
            ..Default::default()
        });
        self.selected_comp = Some(self.doc.components.len() - 1);
        self.model_tools.last_offset = Some(d);
        self.model_dirty = true;
        self.dirty = true;
        true
    }

    pub(crate) fn offset_model_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.model_tools.offset else { return };
        let mut open = true;
        let (mut apply, mut cancel) = (false, false);
        let unit = self.doc.job.unit();
        dialog::tool_window(ctx, tr("Offset Model"), "offset-model", &mut open).show(ctx, |ui| {
            ui.set_max_width(320.0);
            ui.label(egui::RichText::new(tr("Give the offset distance, then OK makes a new component: the visible model with that offset added. Below 0 it goes inward.")).size(12.0).color(crate::ui::theme::MUTED()));
            ui.horizontal(|ui| {
                ui.label(tr("Offset Distance"));
                crate::ui::number(ui, &mut form.distance, 60.0);
                ui.label(unit);
            });
            let mut clip = true;
            ui.add_enabled(false, egui::Checkbox::new(&mut clip, tr("Clip Z values to Zero Plane"))).on_disabled_hover_text(tr("Burin's offset keeps only what is above zero, so it is always clipped there."));
            ui.horizontal(|ui| {
                apply = ui.add_enabled(form.distance != 0.0, egui::Button::new(tr("OK"))).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        let done = apply && self.offset_model(form.distance);
        self.model_tools.offset = if done || cancel || !open { None } else { Some(form) };
    }

    pub(crate) fn open_scale_z(&mut self) {
        match self.model_top() {
            Some(top) => self.model_tools.scale_z = Some(top),
            None => self.message = Some(tr("There must be shapes in the model to be able to scale it.").into()),
        }
    }
}
