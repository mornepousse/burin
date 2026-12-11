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

mod clipart3d;
mod components;
mod draft;
mod emboss;
mod offset_form;
mod scale_z;
mod slice_form;
mod smooth_form;
mod texture_area;
mod turn_form;

pub(crate) use components::{bake_component, boundary_around_component, replace_heights, reset_component, split_component};
#[cfg(test)]
pub(crate) use slice_form::slice_model;
#[cfg(test)]
pub(crate) use smooth_form::smooth_component;

// The calculations are in the core (gridtools, clip3d); the rest of the program still asks for these here.
pub(crate) use crate::model3d::clip3d::{clip3d_text, read_clip3d, shift_component, CLIP3D_EXTENSION};
pub(crate) use crate::model3d::gridtools::{outline_of, surface_from, EmbossForm, TextureForm};
pub(crate) use offset_form::OffsetForm;
pub(crate) use slice_form::SliceForm;
pub(crate) use smooth_form::SmoothForm;
pub(crate) use turn_form::TurnForm;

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

/// Burin works the offset out on a grid where the ball spans at most this many cells, so a large offset
/// doesn't take minutes. **Chosen for Burin.**
const OFFSET_MOST_CELLS: f64 = 32.0;

/// The draft angle the form starts at, in degrees.
pub(crate) const DRAFT_ANGLE: f64 = 10.0;

/// The Offset Model form's first distance on a job in inches, in inches.
pub(crate) const OFFSET_DISTANCE_INCH: f64 = 0.125;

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
