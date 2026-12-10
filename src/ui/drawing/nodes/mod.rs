//! The node tool's panel: what kind of point the picked curve points are (sharp, smooth or smart),
//! with a button for each kind to change them, and a button to leave the tool.

use crate::bezier::Kind;
use crate::i18n::tr;
use crate::ui::app::*;

mod curves;
mod joining;
mod panel;
mod stretch;

pub(crate) use joining::joints;
pub(crate) use stretch::Stretch;

impl App {
    /// The picked points still on a selected curve, as (shape, anchor).
    pub(crate) fn live_picked_nodes(&self) -> Vec<(u64, usize)> {
        self.picked_nodes
            .iter()
            .copied()
            .filter(|(id, k)| {
                self.selected.contains(id)
                    && self.doc.vectors.iter().any(|v| v.id == *id && matches!(&v.prim, Prim::Bezier { anchors, .. } if *k < anchors.len()))
            })
            .collect()
    }

    /// The kind the picked points share, or None when they differ or none is picked.
    fn picked_kind(&self) -> Option<Kind> {
        let mut kinds =
            self.live_picked_nodes().into_iter().filter_map(|(id, k)| match &self.doc.vectors.iter().find(|v| v.id == id)?.prim {
                Prim::Bezier { anchors, .. } => Some(anchors[k].kind()),
                _ => None,
            });
        let first = kinds.next()?;
        kinds.all(|k| k == first).then_some(first)
    }

    /// Makes every picked point this kind.
    fn set_picked_kind(&mut self, kind: Kind) {
        let picked = self.live_picked_nodes();
        if picked.is_empty() {
            return;
        }
        self.checkpoint();
        for v in self.doc.vectors.iter_mut() {
            let mine: Vec<usize> = picked.iter().filter(|n| n.0 == v.id).map(|n| n.1).collect();
            if mine.is_empty() {
                continue;
            }
            if let Prim::Bezier { anchors, closed } = &mut v.prim {
                for k in mine {
                    crate::bezier::set_kind(anchors, *closed, k, kind);
                }
                crate::bezier::refresh_smart(anchors, *closed);
            }
            v.paths = v.prim.paths();
        }
    }

    /// A double click on a selected curve puts a point there (the curve keeps its shape) and picks
    /// it. False when no selected curve is within `reach`.
    pub(super) fn add_node_at(&mut self, at: crate::geom::P, reach: f64) -> bool {
        let mut best: Option<(f64, u64, usize, f64)> = None;
        for v in self.chosen_vectors() {
            if let Prim::Bezier { anchors, closed } = &v.prim {
                if let Some((i, t, _, d)) = crate::bezier::nearest(anchors, *closed, at) {
                    if d <= reach && best.is_none_or(|b| d < b.0) {
                        best = Some((d, v.id, i, t));
                    }
                }
            }
        }
        let Some((_, id, i, t)) = best else { return false };
        self.checkpoint();
        let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == id) else { return false };
        let Prim::Bezier { anchors, closed } = &mut v.prim else { return false };
        let Some(k) = crate::bezier::insert(anchors, *closed, i, t) else { return false };
        v.paths = v.prim.paths();
        self.picked_nodes = vec![(id, k)];
        self.status = tr("Point added.").into();
        true
    }

    /// Takes the picked points away; each curve is fitted again where they were. A curve keeps two
    /// points at least (three round a loop).
    pub(crate) fn delete_picked_nodes(&mut self) {
        let picked = self.live_picked_nodes();
        if picked.is_empty() {
            return;
        }
        self.checkpoint();
        let (mut gone, mut kept) = (0, 0);
        let mut ids: Vec<u64> = picked.iter().map(|n| n.0).collect();
        ids.dedup();
        for id in ids {
            let mut mine: Vec<usize> = picked.iter().filter(|n| n.0 == id).map(|n| n.1).collect();
            mine.sort_unstable_by(|a, b| b.cmp(a));
            let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == id) else { continue };
            if let Prim::Bezier { anchors, closed } = &mut v.prim {
                for k in mine {
                    if crate::bezier::remove(anchors, *closed, k) {
                        gone += 1;
                    } else {
                        kept += 1;
                    }
                }
                crate::bezier::refresh_smart(anchors, *closed);
            }
            v.paths = v.prim.paths();
        }
        self.picked_nodes.clear();
        self.status = if kept > 0 {
            tf!("{} points taken away; {} kept, the line needs them.", gone, kept)
        } else {
            tf!("{} points taken away.", gone)
        };
    }

    /// Picks the points of the selected curves inside `r` (a rectangle on the screen); with `add`,
    /// as well as those already picked.
    pub(super) fn pick_nodes_in(&mut self, r: egui::Rect, add: bool) {
        if !add {
            self.picked_nodes.clear();
        }
        let mut found = Vec::new();
        for v in self.chosen_vectors() {
            if let Prim::Bezier { anchors, .. } = &v.prim {
                for (k, a) in anchors.iter().enumerate() {
                    if r.contains(self.to_screen(a.at)) {
                        found.push((v.id, k));
                    }
                }
            }
        }
        for n in found {
            if !self.picked_nodes.contains(&n) {
                self.picked_nodes.push(n);
            }
        }
    }

    /// Moves the picked points by `d`, their handles with them.
    pub(crate) fn nudge_picked_nodes(&mut self, d: crate::geom::P) {
        let picked = self.live_picked_nodes();
        if picked.is_empty() {
            return;
        }
        self.checkpoint();
        for v in self.doc.vectors.iter_mut() {
            let mine: Vec<usize> = picked.iter().filter(|n| n.0 == v.id).map(|n| n.1).collect();
            if mine.is_empty() {
                continue;
            }
            if let Prim::Bezier { anchors, closed } = &mut v.prim {
                for k in mine {
                    let a = anchors[k];
                    crate::bezier::drag(&mut anchors[k], 0, [a.at[0] + d[0], a.at[1] + d[1]], false);
                }
                crate::bezier::refresh_smart(anchors, *closed);
            }
            v.paths = v.prim.paths();
        }
    }

    /// The one picked point, when exactly one is picked.
    fn the_picked_node(&self) -> Option<(u64, usize)> {
        match self.live_picked_nodes().as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }

    /// From a shape's form straight to editing its points: the form closes, and a shape that can
    /// be is made a curve with points. False when the form open holds no shape of the drawing.
    pub(crate) fn form_to_nodes(&mut self) -> bool {
        let LeftForm::Draw(f) = &self.left else { return false };
        let Some(id) = f.editing.filter(|id| self.doc.vectors.iter().any(|v| v.id == *id)) else { return false };
        self.left = LeftForm::None;
        self.selected = vec![id];
        self.picked_nodes.clear();
        self.tool = Tool2::Nodes;
        if !self.convertible_to_curves().is_empty() {
            self.convert_to_curves();
        }
        true
    }

    /// Back to choosing shapes.
    fn leave_nodes(&mut self) {
        self.tool = Tool2::Select;
        self.picked_nodes.clear();
        self.view2d.drag = crate::ui::drawing::types::Drag::None;
    }
}
