//! Mirroring, turning, lining up and spacing the chosen shapes, each piece moving as one block.

use crate::geom::{self, P};
use crate::ui::app::*;
use crate::ui::drawing::turnedbox::TurnedBox;
use crate::ui::drawing::types::Edge;

/// Shapes that move as one, with the box around them.
pub(in crate::ui::drawing) struct Block {
    pub ids: Vec<u64>,
    pub lo: P,
    pub hi: P,
}

impl App {
    /// What these shapes move as: each on its own, but a whole piece only once, by the box around
    /// all of it. Shapes in the piece `within`, or any with adjusting on, are arranged inside their
    /// piece and move alone.
    pub(in crate::ui::drawing) fn blocks(&self, items: &[Vector], within: Option<u64>) -> Vec<Block> {
        let mut done = Vec::new();
        let mut blocks = Vec::new();
        for v in items {
            let ids = match v.piece.filter(|p| !self.adjust_piece && Some(*p) != within) {
                Some(piece) if done.contains(&piece) => continue,
                Some(piece) => {
                    done.push(piece);
                    self.doc.vectors.iter().filter(|o| o.piece == Some(piece)).map(|o| o.id).collect()
                }
                None => vec![v.id],
            };
            let lines = self.doc.vectors.iter().filter(|o| ids.contains(&o.id)).flat_map(|o| o.paths.iter());
            if let Some((lo, hi)) = geom::bbox(lines) {
                blocks.push(Block { ids, lo, hi });
            }
        }
        blocks
    }

    pub(in crate::ui::drawing) fn selection_in_click_order(&self) -> Vec<Vector> {
        self.selected.iter().filter_map(|id| self.doc.vectors.iter().find(|v| v.id == *id).cloned()).collect()
    }

    /// Mirrors about the selection's own centre, the job's centre, or one of its edges.
    pub(crate) fn mirror(&mut self, horizontal: bool, edge: Option<Edge>, about_job: bool, copy: bool) {
        let Some((lo, hi)) = self.moving_bbox() else { return };
        self.checkpoint();
        let line = match edge {
            Some(Edge::Left) => lo[0],
            Some(Edge::Right) => hi[0],
            Some(Edge::Top) => hi[1],
            Some(Edge::Bottom) => lo[1],
            None if about_job && horizontal => self.doc.job.width / 2.0,
            None if about_job => self.doc.job.height / 2.0,
            None if horizontal => (lo[0] + hi[0]) / 2.0,
            None => (lo[1] + hi[1]) / 2.0,
        };
        let flip = move |p: P| if horizontal { [2.0 * line - p[0], p[1]] } else { [p[0], 2.0 * line - p[1]] };
        if copy {
            let made = self.copy_selection(flip, false);
            self.selected = made;
        } else {
            self.map_moving(flip);
        }
    }

    /// Mirrors the chosen shapes within their own turned box, about its middle or one of its edges.
    pub(crate) fn mirror_in_box(&mut self, b: TurnedBox, horizontal: bool, edge: Option<Edge>, copy: bool) {
        self.checkpoint();
        let line = match edge {
            Some(Edge::Left) => b.lo[0],
            Some(Edge::Right) => b.hi[0],
            Some(Edge::Top) => b.hi[1],
            Some(Edge::Bottom) => b.lo[1],
            None if horizontal => b.middle()[0],
            None => b.middle()[1],
        };
        let flip = b.along(move |p: P| if horizontal { [2.0 * line - p[0], p[1]] } else { [p[0], 2.0 * line - p[1]] });
        if copy {
            self.selected = self.copy_selection(flip, false);
        } else {
            self.map_moving(flip);
        }
    }

    /// Turns the selection about the middle of its box. A positive angle goes anticlockwise.
    pub(crate) fn turn_selected(&mut self, degrees: f64) {
        let Some((lo, hi)) = self.moving_bbox() else { return };
        self.checkpoint();
        let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let (s, k) = degrees.to_radians().sin_cos();
        self.map_moving(|p| {
            let (x, y) = (p[0] - c[0], p[1] - c[1]);
            [c[0] + x * k - y * s, c[1] + x * s + y * k]
        });
    }

    /// Lines up the other selected shapes with the last one selected. `axis` picks which directions.
    pub(in crate::ui::drawing) fn align_to_last_center(&mut self, x: bool, y: bool) {
        self.align_to_last_center_as(x, y, false);
    }

    /// What moves when lining up with the last selected: each shape by its own box, or all of them
    /// by the box around them, so they stay as they are to each other. A shape in the same piece as
    /// the last one is arranged inside that piece, so it moves alone.
    fn blocks_to_align(&self, items: &[Vector], together: bool) -> Vec<Block> {
        let within = items.last().and_then(|v| v.piece);
        let mut blocks = self.blocks(&items[..items.len() - 1], within);
        if together {
            let lo = blocks.iter().fold([f64::MAX; 2], |m, b| [m[0].min(b.lo[0]), m[1].min(b.lo[1])]);
            let hi = blocks.iter().fold([f64::MIN; 2], |m, b| [m[0].max(b.hi[0]), m[1].max(b.hi[1])]);
            for block in &mut blocks {
                (block.lo, block.hi) = (lo, hi);
            }
        }
        blocks
    }

    pub(crate) fn align_to_last_center_as(&mut self, x: bool, y: bool, together: bool) {
        let items = self.selection_in_click_order();
        let Some(target) = items.last().and_then(|v| geom::bbox(&v.paths)) else { return };
        if items.len() < 2 {
            self.status = crate::i18n::tr("Select the shapes to move, then the one to align to.").into();
            return;
        }
        self.checkpoint();
        let c = [(target.0[0] + target.1[0]) / 2.0, (target.0[1] + target.1[1]) / 2.0];
        for Block { ids, lo, hi } in self.blocks_to_align(&items, together) {
            let dx = if x { c[0] - (lo[0] + hi[0]) / 2.0 } else { 0.0 };
            let dy = if y { c[1] - (lo[1] + hi[1]) / 2.0 } else { 0.0 };
            self.translate_ids(&ids, dx, dy);
        }
    }

    /// Moves the others to an edge of the last selected shape, inside it or just outside it.
    pub(crate) fn align_to_last_edge(&mut self, edge: Edge, inside: bool) {
        self.align_to_last_edge_as(edge, inside, false);
    }

    pub(crate) fn align_to_last_edge_as(&mut self, edge: Edge, inside: bool, together: bool) {
        let items = self.selection_in_click_order();
        let Some((tlo, thi)) = items.last().and_then(|v| geom::bbox(&v.paths)) else { return };
        if items.len() < 2 {
            self.status = crate::i18n::tr("Select the shapes to move, then the one to align to.").into();
            return;
        }
        self.checkpoint();
        for Block { ids, lo, hi } in self.blocks_to_align(&items, together) {
            let (dx, dy) = match (edge, inside) {
                (Edge::Left, true) => (tlo[0] - lo[0], 0.0),
                (Edge::Left, false) => (tlo[0] - hi[0], 0.0),
                (Edge::Right, true) => (thi[0] - hi[0], 0.0),
                (Edge::Right, false) => (thi[0] - lo[0], 0.0),
                (Edge::Top, true) => (0.0, thi[1] - hi[1]),
                (Edge::Top, false) => (0.0, thi[1] - lo[1]),
                (Edge::Bottom, true) => (0.0, tlo[1] - lo[1]),
                (Edge::Bottom, false) => (0.0, tlo[1] - hi[1]),
            };
            self.translate_ids(&ids, dx, dy);
        }
    }

    /// Spaces the selected shapes evenly between the outermost two.
    pub(crate) fn space_selection(&mut self, horizontal: bool) {
        // Shapes all in one piece are arranged inside it.
        let within = self.doc.shared_piece(&self.selected);
        let items = self.selection_in_click_order();
        let mut blocks = self.blocks(&items, within);
        if blocks.len() < 3 {
            self.status = crate::i18n::tr("Select three or more shapes to space them.").into();
            return;
        }
        let axis = if horizontal { 0 } else { 1 };
        blocks.sort_by(|a, b| (a.lo[axis] + a.hi[axis]).total_cmp(&(b.lo[axis] + b.hi[axis])));
        let first = (blocks[0].lo[axis] + blocks[0].hi[axis]) / 2.0;
        let last = (blocks[blocks.len() - 1].lo[axis] + blocks[blocks.len() - 1].hi[axis]) / 2.0;
        let gap = (last - first) / (blocks.len() - 1) as f64;
        self.checkpoint();
        for (i, block) in blocks.iter().enumerate() {
            let shift = first + gap * i as f64 - (block.lo[axis] + block.hi[axis]) / 2.0;
            if horizontal {
                self.translate_ids(&block.ids, shift, 0.0);
            } else {
                self.translate_ids(&block.ids, 0.0, shift);
            }
        }
    }
}
