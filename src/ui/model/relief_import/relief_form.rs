//! The form that brings a picture or a model in as a 3D shape.

use crate::model3d::mesh::{ModelFile, Triangle};
use crate::model3d::relief::Combine;
use crate::model3d::top_view::laid_view;
use crate::project::Job;
use std::sync::Arc;

/// The values of the open relief form.
#[derive(Clone, Debug)]
pub(crate) struct ReliefForm {
    pub name: String,
    pub is_picture: bool,
    pub w: usize,
    pub h: usize,
    pub heights: Arc<Vec<u16>>,
    /// The height that keeps a model's true proportions, as a share of its width.
    pub true_ratio: Option<f64>,
    pub at: [f64; 2],
    pub width: f64,
    pub height: f64,
    pub base: f64,
    pub combine: Combine,
    pub invert: bool,
    pub smooth: usize,
    /// The model's triangles as they are in its file, for a model.
    pub model: Option<Arc<Vec<Triangle>>>,
    /// Its separate pieces, when it has several.
    pub pieces: Arc<Vec<Vec<usize>>>,
    /// Each piece as a 3D shape of its own.
    pub apart: bool,
    /// Where it comes from, and how it's laid.
    pub file: ModelFile,
}

impl ReliefForm {
    /// Reads the model's heights again, its laying having changed. When it can't be, it stays as it was.
    pub(super) fn lay_again(&mut self, j: &Job) -> Result<(), String> {
        let Some(tris) = self.model.clone() else { return Ok(()) };
        let view = laid_view(&tris, &self.pieces, &self.file, super::MOST_GRID_SIDE)?;
        self.file.size = view.size;
        (self.w, self.h, self.heights) = (view.w, view.h, Arc::new(view.heights));
        self.true_ratio = Some(view.size[2] / view.size[0]);
        let ratio = self.h as f64 / self.w as f64;
        self.width = j.width().min(j.height() / ratio);
        self.height = (view.size[2] / view.size[0] * self.width).min(j.thickness());
        self.at = [(j.width() - self.width) / 2.0, (j.height() - self.width * ratio) / 2.0];
        Ok(())
    }
}
