//! A box of jointed panels put on the sheet: each panel a shape, in rows from the sheet's corner,
//! on a layer of its own.

use crate::{Doc, Prim};
use burin_base::i18n::tr;
use burin_geometry::boxes::{BoxProblem, BoxSpec, Panel};
use burin_geometry::geom::Path;

/// How far apart the panels are, and from the sheet's edges, in cutter diameters: room for the
/// cutter to go round each one.
const GAP_IN_CUTTERS: f64 = 2.0;

/// The panels of a box, laid out on the sheet.
pub struct BoxPanels {
    /// Each panel's outline, where it goes on the sheet.
    outlines: Vec<Path>,
    /// Whether they all lie within the sheet.
    fits: bool,
}

impl BoxPanels {
    /// The panels of `spec`, in rows from the sheet's lower left corner, as wide as the sheet.
    pub fn laid_out(spec: &BoxSpec, doc: &Doc) -> Result<BoxPanels, BoxProblem> {
        let panels = spec.panels()?;
        let gap = if spec.cutter > 0.0 { spec.cutter * GAP_IN_CUTTERS } else { spec.thickness };
        let (width, height) = (doc.job.width(), doc.job.height());
        let mut at = [gap, gap];
        let mut row_height: f64 = 0.0;
        let mut outlines = Vec::with_capacity(panels.len());
        let mut fits = true;
        for panel in &panels {
            let [w, h] = panel.size();
            if at[0] + w + gap > width && at[0] > gap {
                at = [gap, at[1] + row_height + gap];
                row_height = 0.0;
            }
            fits &= at[0] + w + gap <= width && at[1] + h + gap <= height;
            outlines.push(placed(panel, at));
            at[0] += w + gap;
            row_height = row_height.max(h);
        }
        Ok(BoxPanels { outlines, fits })
    }

    /// Whether every panel lies within the sheet.
    pub fn fits(&self) -> bool {
        self.fits
    }

    /// Puts the panels in the project, on the box layer, and gives their shapes.
    pub fn add_to(self, doc: &mut Doc) -> Vec<u64> {
        let layer = doc.layer_called(&[tr("Box")]);
        let before = doc.active_layer;
        doc.active_layer = layer;
        let ids = self.outlines.into_iter().map(|p| doc.add_vector(vec![p], Prim::Free)).collect();
        doc.active_layer = before;
        ids
    }
}

/// The panel's outline moved to `at`.
fn placed(panel: &Panel, at: [f64; 2]) -> Path {
    Path::closed(panel.outline().iter().map(|p| [p[0] + at[0], p[1] + at[1]]).collect())
}
