//! A box of jointed panels put on the sheet: each panel a shape, in rows from the sheet's corner,
//! on a layer of its own.

use crate::{Doc, Prim};
use burin_base::i18n::{tr, tr_in};
use burin_geometry::boxes::{BoxProblem, BoxSpec, Panel, PanelKind};
use burin_geometry::geom::{self, Path, P};

/// How far apart the panels are, and from the sheet's edges, in cutter diameters: room for the
/// cutter to go round each one.
const GAP_IN_CUTTERS: f64 = 2.0;
/// How tall a panel's label is, as a share of the panel's narrower side.
const LABEL_HEIGHT: f64 = 0.12;
/// How wide a panel's label may be, as a share of the panel's width.
const LABEL_WIDTH: f64 = 0.6;

/// The panels of a box, laid out on the sheet.
pub struct BoxPanels {
    /// What each panel is called, its outline and slots where it goes on the sheet, and where its label
    /// can go there.
    outlines: Vec<(&'static str, Vec<Path>, [P; 2])>,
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
            let [lo, hi] = panel.label_room();
            outlines.push((name(panel), placed(panel, at), [[lo[0] + at[0], lo[1] + at[1]], [hi[0] + at[0], hi[1] + at[1]]]));
            at[0] += w + gap;
            row_height = row_height.max(h);
        }
        Ok(BoxPanels { outlines, fits })
    }

    /// Whether every panel lies within the sheet.
    pub fn fits(&self) -> bool {
        self.fits
    }

    /// Puts the panels in the project, on the box layer, and gives their outlines. With `labels`, each
    /// has its name written in its middle, and the two make a piece called by that name.
    pub fn add_to(self, doc: &mut Doc, labels: bool) -> Vec<u64> {
        let layer = doc.layer_called(&[tr("Box")]);
        let before = doc.active_layer;
        doc.active_layer = layer;
        let mut ids = Vec::with_capacity(self.outlines.len());
        for (name, paths, room) in self.outlines {
            let label = labels.then(|| label(name, room));
            let id = doc.add_vector(paths, Prim::Free);
            if let Some(prim) = label {
                let text = doc.add_vector(prim.paths(), prim);
                doc.pieces_mut().make_named(&[id, text], name);
            }
            ids.push(id);
        }
        doc.active_layer = before;
        ids
    }
}

/// What a panel is called.
fn name(panel: &Panel) -> &'static str {
    if panel.in_lid() {
        return match panel.kind() {
            PanelKind::Front => tr_in("box panel", "Lid front"),
            PanelKind::Back => tr_in("box panel", "Lid back"),
            PanelKind::Left => tr_in("box panel", "Lid left"),
            PanelKind::Right => tr_in("box panel", "Lid right"),
            _ => tr_in("box panel", "Lid"),
        };
    }
    match panel.kind() {
        PanelKind::Bottom => tr_in("box panel", "Bottom"),
        PanelKind::Top => tr_in("box panel", "Top"),
        PanelKind::Front => tr_in("box panel", "Front"),
        PanelKind::Back => tr_in("box panel", "Back"),
        PanelKind::Left => tr_in("box panel", "Left"),
        PanelKind::Right => tr_in("box panel", "Right"),
        PanelKind::Lid => tr_in("box panel", "Lid"),
        PanelKind::LidPlug => tr_in("box panel", "Lid plug"),
        PanelKind::DividerFrontToBack => tr_in("box panel", "Divider, front to back"),
        PanelKind::DividerSideToSide => tr_in("box panel", "Divider, side to side"),
    }
}

/// The panel's name written in the middle of `room`, as tall as fits.
fn label(text: &str, [lo, hi]: [P; 2]) -> Prim {
    let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
    let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let mut height = w.min(h) * LABEL_HEIGHT;
    let (width, _) = extent(&written(text, [0.0; 2], height));
    if width > w * LABEL_WIDTH {
        height *= w * LABEL_WIDTH / width;
    }
    let first = written(text, [0.0; 2], height);
    let (_, centre) = extent(&first);
    written(text, [middle[0] - centre[0], middle[1] - centre[1]], height)
}

/// A text of this height starting at `at`.
fn written(text: &str, at: P, height: f64) -> Prim {
    Prim::Text { at, height, text: text.to_string(), style: Default::default() }
}

/// How wide a shape's drawing is, and its middle.
fn extent(prim: &Prim) -> (f64, P) {
    geom::bbox(&prim.paths()).map_or((0.0, [0.0; 2]), |(lo, hi)| (hi[0] - lo[0], [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]))
}

/// The panel's outline, then its slots, moved to `at`.
fn placed(panel: &Panel, at: [f64; 2]) -> Vec<Path> {
    let moved = |pts: &[P]| Path::closed(pts.iter().map(|p| [p[0] + at[0], p[1] + at[1]]).collect());
    std::iter::once(panel.outline()).chain(panel.holes().iter().map(Vec::as_slice)).map(moved).collect()
}
