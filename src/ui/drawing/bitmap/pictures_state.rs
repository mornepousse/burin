//! The pictures placed on the job: their pixels, and the one being traced.

use crate::geom::Path;
use crate::ui::drawing::pictures::Held;
use std::sync::Arc;

/// The pictures placed on the job: their pixels, and the one being traced.
pub(crate) struct PicturesState {
    pub pixels: std::collections::HashMap<String, crate::project::pictures::Image>,
    pub(super) textures: std::collections::HashMap<String, egui::TextureHandle>,
    pub(super) missing: std::collections::HashSet<String>,
    /// A picture being chosen in the web version goes on the drawing.
    pub placing: bool,
    /// The picture chosen on the drawing, and what's being dragged of it.
    pub chosen: Option<usize>,
    pub held: Option<Held>,
    pub active: usize,
    pub trace_preview: Arc<Vec<Path>>,
}

impl Default for PicturesState {
    fn default() -> Self {
        PicturesState {
            pixels: std::collections::HashMap::new(),
            textures: std::collections::HashMap::new(),
            missing: std::collections::HashSet::new(),
            placing: false,
            chosen: None,
            held: None,
            active: 0,
            trace_preview: Arc::new(Vec::new()),
        }
    }
}
