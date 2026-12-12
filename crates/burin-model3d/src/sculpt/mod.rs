//! Sculpting: changing a component's heights brush by brush. Each dab of the six tools (Smooth,
//! Smudge, Deposit, Remove, the Undo Brush and Twiddle), the brushes in a component's shape, and
//! the brushes kept under a name.

mod brush_preset;
mod sculpt_tool;
mod session;
mod shaped_brush;
#[cfg(test)]
mod tests;

pub use brush_preset::{own_presets, BrushPreset};
pub use sculpt_tool::{SculptMode, SculptTool};
pub use session::{falloff, Sculpt};
pub use shaped_brush::ShapedBrush;
