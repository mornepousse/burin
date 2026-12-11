//! 3D clipart: components written to a file and brought back.

use super::{clip3d_text, read_clip3d, shift_component, CLIP3D_EXTENSION};
use crate::i18n::tr;
use crate::model3d::clip3d::components_bbox;
use crate::model3d::relief::Component;
use crate::ui::app::App;

impl App {
    /// Export as 3D Clipart: the whole model, every component in its order, to a
    /// file that File > Import, dropping it on the window or the Clipart tab bring into any job.
    /// The component tree is walked from its top, and it refuses when the
    /// composite model is empty. The name offered is the job's.
    pub(crate) fn export_3d_clipart(&mut self) {
        self.model3d.refresh_model(&mut self.work);
        let empty =
            self.work.model.as_ref().is_none_or(|m| m.data.iter().all(|v| *v == 0.0)) && !self.work.doc.components.iter().any(|c| c.whole);
        if self.work.doc.components.is_empty() || empty {
            self.work.notices.message = Some(
                tr("There are no visible components. There must be shapes in the model to be able to export it as 3D clipart.").into(),
            );
            return;
        }
        let stem = self
            .work
            .path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map_or_else(|| tr("model").to_string(), |s| s.to_string_lossy().to_string());
        let name = format!("{stem}.{CLIP3D_EXTENSION}");
        let Some(path) =
            crate::platform::FileDialog::new().add_filter(tr("3D Clipart"), &[CLIP3D_EXTENSION]).set_file_name(&name).save_file()
        else {
            return;
        };
        match crate::platform::write(&path, clip3d_text(&self.work.doc.components)) {
            Ok(()) => self.work.notices.status = tf!("Exported {}", path.display()),
            Err(e) => {
                self.work.notices.message = Some(tr("Failed to write clipart data").to_string() + &format!(" ({}: {e})", path.display()))
            }
        }
    }

    /// Adds a piece of 3D clipart to the job: its components, together in the middle of the job,
    /// after the ones already there; the last one is chosen.
    pub(crate) fn insert_3d_clipart(&mut self, mut cs: Vec<Component>) {
        if cs.is_empty() {
            return;
        }
        if let Some((lo, hi)) = components_bbox(&cs) {
            let (j, mid) = (&self.work.doc.job, [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]);
            let d = [j.width / 2.0 - mid[0], j.height / 2.0 - mid[1]];
            for c in &mut cs {
                shift_component(c, d);
            }
        }
        cs.iter_mut().for_each(|c| c.level = None);
        self.work.checkpoint();
        self.work.doc.components.extend(cs);
        self.work.selection.component = Some(self.work.doc.components.len() - 1);
        self.work.model_dirty = true;
        self.model3d.carve.sim = None;
    }

    pub(crate) fn import_3d_clipart(&mut self, path: &std::path::Path) -> Result<(), String> {
        let bytes = crate::platform::read(path).map_err(|e| tf!("Could not read {}: {e}", path.display()))?;
        let cs = read_clip3d(&String::from_utf8_lossy(&bytes))?;
        self.insert_3d_clipart(cs);
        Ok(())
    }
}
