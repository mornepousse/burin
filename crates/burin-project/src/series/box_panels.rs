//! A box of jointed panels put on the sheet: each panel a shape, in rows from the sheet's corner,
//! each kind of shape on a layer of its own.

use super::kind_layers::KindLayers;
use super::types::ShapeKind;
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
    /// Each panel, where it goes on the sheet.
    outlines: Vec<Placed>,
    /// The radius of the holes to drill.
    drill: f64,
    /// How deep the grooves go: half the board.
    groove_depth: f64,
    /// Whether they all lie within the sheet.
    fits: bool,
}

/// A panel where it goes on the sheet.
struct Placed {
    name: &'static str,
    /// Its outline, its slots and the screw holes the cutter can cut.
    paths: Vec<Path>,
    /// Where its label can go: lower and upper corners.
    room: [P; 2],
    /// The middles of its screw holes too narrow for the cutter, to be drilled.
    drilled: Vec<P>,
    /// Its grooves, to be cut halfway into it: lower and upper corners.
    grooves: Vec<[P; 2]>,
    /// The lines a V-bit runs along to cut its edges at 45°.
    chamfers: Vec<[P; 2]>,
}

impl Placed {
    /// Puts this panel in the project, each shape on the layer of its kind, noting them in `made`: holes of radius
    /// `drill`, grooves `groove_depth` deep.
    fn add_to(self, doc: &mut Doc, layers: &KindLayers, labels: bool, [drill, groove_depth]: [f64; 2], made: &mut MadeBox) {
        let Placed { name, paths, room, drilled, grooves, chamfers } = self;
        let id = layers.add(doc, ShapeKind::Outline, paths, Prim::Free);
        let mut piece = vec![id];
        for c in drilled {
            let circle = Prim::Circle { c, r: drill };
            let hole = layers.add(doc, ShapeKind::Hole(2.0 * drill), circle.paths(), circle);
            piece.push(hole);
            made.to_drill.push(hole);
        }
        for [lo, hi] in grooves {
            let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            let rect = Prim::Rect { c, w: hi[0] - lo[0], h: hi[1] - lo[1], corner: 0.0 };
            let groove = layers.add(doc, ShapeKind::Pocket(groove_depth), rect.paths(), rect);
            piece.push(groove);
            made.grooves.push(groove);
        }
        for line in chamfers {
            let chamfer = layers.add(doc, ShapeKind::Mitre, vec![Path::open(line.to_vec())], Prim::Free);
            piece.push(chamfer);
            made.chamfers.push(chamfer);
        }
        if labels {
            let prim = label(name, room);
            piece.push(layers.add(doc, ShapeKind::Label, prim.paths(), prim));
        }
        if piece.len() > 1 {
            doc.pieces_mut().make_named(&piece, name);
        }
        made.panels.push(id);
    }
}

/// The shapes a box was made of.
pub struct MadeBox {
    /// Each panel's outline, with its slots and the screw holes the cutter can cut.
    pub panels: Vec<u64>,
    /// The screw holes narrower than the cutter, each a circle of its own, to drill.
    pub to_drill: Vec<u64>,
    /// The grooves a sliding lid runs in, each a rectangle of its own, to pocket halfway into the board.
    pub grooves: Vec<u64>,
    /// The lines a 90° V-bit runs along a board deep to mitre the walls, each a line of its own.
    pub chamfers: Vec<u64>,
}

impl BoxPanels {
    /// The panels of `spec`, in rows from the sheet's lower left corner, as wide as the sheet.
    pub fn laid_out(spec: &BoxSpec, doc: &Doc) -> Result<BoxPanels, BoxProblem> {
        let panels = spec.panels()?;
        let gap = if spec.cutter > 0.0 { spec.cutter * GAP_IN_CUTTERS } else { spec.thickness };
        // A V-bit a board deep reaches a board's thickness past the line it runs on, at each side and end.
        let gap = if spec.mitred { gap.max(spec.thickness + spec.cutter) } else { gap };
        let (width, height) = (doc.job.width(), doc.job.height());
        let mut at = [gap, gap];
        let mut row_height: f64 = 0.0;
        let mut outlines = Vec::with_capacity(panels.len());
        let mut fits = true;
        let drill = spec.screws.unwrap_or(0.0) / 2.0;
        for panel in &panels {
            let [w, h] = panel.size();
            if at[0] + w + gap > width && at[0] > gap {
                at = [gap, at[1] + row_height + gap];
                row_height = 0.0;
            }
            fits &= at[0] + w + gap <= width && at[1] + h + gap <= height;
            let [lo, hi] = panel.label_room();
            let mut paths = placed(panel, at);
            // A hole wider than the cutter is cut from inside with the outline; a narrower one drilled.
            let middles: Vec<P> = panel.screws().iter().map(|s| [s[0] + at[0], s[1] + at[1]]).collect();
            let drilled = if spec.screws.is_some_and(|d| d > spec.cutter) {
                paths.extend(middles.iter().map(|c| Path::closed(geom::circle(*c, drill))));
                Vec::new()
            } else {
                middles
            };
            let room = [[lo[0] + at[0], lo[1] + at[1]], [hi[0] + at[0], hi[1] + at[1]]];
            let grooves = panel.grooves().iter().map(|[lo, hi]| [[lo[0] + at[0], lo[1] + at[1]], [hi[0] + at[0], hi[1] + at[1]]]).collect();
            let chamfers = panel.chamfers().iter().map(|[a, b]| [[a[0] + at[0], a[1] + at[1]], [b[0] + at[0], b[1] + at[1]]]).collect();
            outlines.push(Placed { name: name(panel), paths, room, drilled, grooves, chamfers });
            at[0] += w + gap;
            row_height = row_height.max(h);
        }
        Ok(BoxPanels { outlines, drill, groove_depth: spec.thickness / 2.0, fits })
    }

    /// Whether every panel lies within the sheet.
    pub fn fits(&self) -> bool {
        self.fits
    }

    /// Puts the panels in the project, each kind of shape on its layer, the layers called after the box. With
    /// `labels`, each has its name written in its middle; the panel, its name and its holes, grooves and mitre lines
    /// make a piece called by that name.
    pub fn add_to(self, doc: &mut Doc, labels: bool) -> MadeBox {
        let layers = KindLayers::new(doc, tr("Box"));
        let mut made =
            MadeBox { panels: Vec::with_capacity(self.outlines.len()), to_drill: Vec::new(), grooves: Vec::new(), chamfers: Vec::new() };
        let (drill, groove_depth) = (self.drill, self.groove_depth);
        for placed in self.outlines {
            placed.add_to(doc, &layers, labels, [drill, groove_depth], &mut made);
        }
        layers.done(doc);
        made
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
        PanelKind::SlidingLid => tr_in("box panel", "Sliding lid"),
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
