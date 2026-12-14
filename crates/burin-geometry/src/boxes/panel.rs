//! One panel of a box: which it is, and its outline with fingers and cleared inside corners.

use super::edge::Edge;
use super::spec::BoxSpec;
use crate::geom::{corner_points, FilletKind, P};

/// How much wider than the cutter the relief at an inside corner is, as a share of its radius
/// (whatever the job's unit).
const RELIEF_ROOM: f64 = 0.02;

/// Which panel of the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PanelKind {
    Bottom,
    Top,
    Front,
    Back,
    Left,
    Right,
    /// A set-on lid.
    Lid,
    /// The plug glued under a set-on lid, that fits inside the box.
    LidPlug,
    /// A flat lid that slides in grooves in the back and the sides.
    SlidingLid,
    /// A divider standing across the width, from the front to the back.
    DividerFrontToBack,
    /// A divider standing across the depth, from side to side.
    DividerSideToSide,
}

/// A panel of a box, drawn from its own origin, lying flat.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    kind: PanelKind,
    /// Its closed outline, anticlockwise.
    outline: Vec<P>,
    /// Its width and height, fingers included.
    size: [f64; 2],
    /// Whether it is part of a slip-on lid rather than of the box itself.
    in_lid: bool,
    /// Slots through it, each a closed outline going clockwise.
    holes: Vec<Vec<P>>,
    /// Where a label can go without crossing a slot: its lower and upper corners.
    room: [P; 2],
    /// The middles of its screw holes.
    screws: Vec<P>,
    /// Grooves cut halfway into it from the face up, each from its lower to its upper corner.
    grooves: Vec<[P; 2]>,
    /// Lines a 90° V-bit runs along a board deep, its tip on them: the edges cut at 45° for a mitre.
    chamfers: Vec<[P; 2]>,
}

impl Panel {
    /// Which panel it is.
    pub fn kind(&self) -> PanelKind {
        self.kind
    }

    /// Whether it is part of a slip-on lid: the lid's bottom is its top, seen from outside.
    pub fn in_lid(&self) -> bool {
        self.in_lid
    }

    /// The same panel, as part of a slip-on lid.
    pub(super) fn of_lid(self) -> Panel {
        Panel { in_lid: true, ..self }
    }

    /// Its closed outline, anticlockwise, from the origin up and to the right.
    pub fn outline(&self) -> &[P] {
        &self.outline
    }

    /// Its width and height.
    pub fn size(&self) -> [f64; 2] {
        self.size
    }

    /// The slots through it, each a closed outline.
    pub fn holes(&self) -> &[Vec<P>] {
        &self.holes
    }

    /// The middles of its screw holes, each as wide as the box's screws.
    pub fn screws(&self) -> &[P] {
        &self.screws
    }

    /// Where a label can go on it without crossing a slot: lower and upper corners.
    pub fn label_room(&self) -> [P; 2] {
        self.room
    }

    /// A panel of this outline, anticlockwise from its origin, its inside corners cleared for the cutter.
    pub(super) fn shaped(kind: PanelKind, outline: &[P], size: [f64; 2], spec: &BoxSpec) -> Panel {
        let outline = cleared(&straightened(outline), relief(spec));
        Panel {
            kind,
            outline,
            size,
            in_lid: false,
            holes: Vec::new(),
            room: [[0.0; 2], size],
            screws: Vec::new(),
            grooves: Vec::new(),
            chamfers: Vec::new(),
        }
    }

    /// Cuts rectangular slots through it, `lo` to `hi`, their corners cleared for the cutter.
    pub(super) fn add_slots(&mut self, slots: &[[P; 2]], spec: &BoxSpec) {
        for [lo, hi] in slots {
            // Clockwise, so every corner turns the way an inside corner does.
            let hole = [[lo[0], lo[1]], [lo[0], hi[1]], [hi[0], hi[1]], [hi[0], lo[1]]];
            self.holes.push(cleared(&hole, relief(spec)));
        }
    }

    /// The grooves cut halfway into it from the face up, each from its lower to its upper corner.
    pub fn grooves(&self) -> &[[P; 2]] {
        &self.grooves
    }

    /// Adds a groove, from its lower to its upper corner.
    pub(super) fn add_groove(&mut self, groove: [P; 2]) {
        self.grooves.push(groove);
    }

    /// The lines a 90° V-bit runs along a board deep, its tip on them, from the face up.
    pub fn chamfers(&self) -> &[[P; 2]] {
        &self.chamfers
    }

    /// Adds a line for the V-bit, from one end to the other.
    pub(super) fn add_chamfer(&mut self, line: [P; 2]) {
        self.chamfers.push(line);
    }

    /// Moves everything on it by `by`.
    pub(super) fn translate(&mut self, by: P) {
        let moved = |p: &P| [p[0] + by[0], p[1] + by[1]];
        self.outline = self.outline.iter().map(moved).collect();
        for hole in &mut self.holes {
            *hole = hole.iter().map(moved).collect();
        }
        self.screws = self.screws.iter().map(moved).collect();
        self.room = [moved(&self.room[0]), moved(&self.room[1])];
        for g in &mut self.grooves {
            *g = [moved(&g[0]), moved(&g[1])];
        }
        for c in &mut self.chamfers {
            *c = [moved(&c[0]), moved(&c[1])];
        }
    }

    /// The same panel seen from its other face: turned over from left to right.
    pub(super) fn mirror(&mut self) {
        let w = self.size[0];
        let flip = |p: &P| [w - p[0], p[1]];
        // Turned over, an outline goes round the other way: put back as it went.
        self.outline = self.outline.iter().rev().map(flip).collect();
        for hole in &mut self.holes {
            *hole = hole.iter().rev().map(flip).collect();
        }
        self.screws = self.screws.iter().map(flip).collect();
        let [lo, hi] = self.room;
        self.room = [[w - hi[0], lo[1]], [w - lo[0], hi[1]]];
        for g in &mut self.grooves {
            *g = [[w - g[1][0], g[0][1]], [w - g[0][0], g[1][1]]];
        }
        for c in &mut self.chamfers {
            *c = [flip(&c[0]), flip(&c[1])];
        }
    }

    /// Cuts a hole of this outline, going clockwise, through it.
    pub(super) fn cut_hole(&mut self, hole: Vec<P>) {
        self.holes.push(hole);
    }

    /// Sets where a label can go.
    pub(super) fn set_label_room(&mut self, room: [P; 2]) {
        self.room = room;
    }

    /// The panel whose four edges, bottom, right, top and left (anticlockwise), are `edges`:
    /// each edge's fingers, then every inside corner cleared for the cutter.
    pub(super) fn traced(kind: PanelKind, edges: [Edge; 4], spec: &BoxSpec) -> Panel {
        let (w, h) = (edges[0].length(), edges[1].length());
        let corners: [P; 4] = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
        // Along each edge, and into the panel from it.
        let ways: [(P, P); 4] =
            [([1.0, 0.0], [0.0, 1.0]), ([0.0, 1.0], [-1.0, 0.0]), ([-1.0, 0.0], [0.0, -1.0]), ([0.0, -1.0], [1.0, 0.0])];
        let mut outline: Vec<P> = Vec::new();
        let slot = spec.nut_slot();
        for i in 0..4 {
            let start = BoxSpec::corner(&edges[(i + 3) % 4], &edges[i]);
            let end = BoxSpec::corner(&edges[i], &edges[(i + 1) % 4]);
            let (c, (u, v)) = (corners[i], ways[i]);
            for [along, depth] in edges[i].profile(spec.play, start, end, slot.as_ref()) {
                let p = [c[0] + u[0] * along + v[0] * depth, c[1] + u[1] * along + v[1] * depth];
                if !outline.last().is_some_and(|q| same(*q, p)) {
                    outline.push(p);
                }
            }
        }
        if outline.len() > 1 && outline.first().zip(outline.last()).is_some_and(|(a, b)| same(*a, *b)) {
            outline.pop();
        }
        let mut panel = Panel::shaped(kind, &outline, [w, h], spec);
        if spec.screws.is_some() {
            // Halfway into the board's thickness from the edge: the middle of the other panel's end.
            let depth = spec.thickness / 2.0;
            for (i, edge) in edges.iter().enumerate() {
                let (c, (u, v)) = (corners[i], ways[i]);
                for along in edge.screw_spots() {
                    panel.screws.push([c[0] + u[0] * along + v[0] * depth, c[1] + u[1] * along + v[1] * depth]);
                }
            }
        }
        panel
    }
}

/// The radius of the relief at an inside corner: a little wider than the cutter, so it cuts it whole.
fn relief(spec: &BoxSpec) -> f64 {
    if spec.cutter > 0.0 {
        spec.cutter / 2.0 * (1.0 + RELIEF_ROOM)
    } else {
        0.0
    }
}

/// Whether two points are one.
fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
}

/// The closed outline without the points that lie straight between their neighbours.
fn straightened(pts: &[P]) -> Vec<P> {
    let n = pts.len();
    (0..n)
        .filter(|&i| {
            let (a, c, b) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            ((c[0] - a[0]) * (b[1] - c[1]) - (c[1] - a[1]) * (b[0] - c[0])).abs() > 1e-9
        })
        .map(|i| pts[i])
        .collect()
}

/// The closed anticlockwise outline with every inside corner cleared by a dog-bone of radius `r`,
/// so a round cutter going round the outside leaves the corner square for the finger that goes in.
fn cleared(pts: &[P], r: f64) -> Vec<P> {
    let n = pts.len();
    if r <= 0.0 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(n * 4);
    for i in 0..n {
        let (a, c, b) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        // Turning right on an anticlockwise outline: an inside corner.
        let inside = (c[0] - a[0]) * (b[1] - c[1]) - (c[1] - a[1]) * (b[0] - c[0]) < 0.0;
        match corner_points(a, c, b, r, FilletKind::DogBone, true).filter(|_| inside) {
            Some(bone) => out.extend(bone),
            None => out.push(c),
        }
    }
    out
}
