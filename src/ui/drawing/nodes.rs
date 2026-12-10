//! The node tool's panel: what kind of point the picked curve points are (sharp, smooth or smart),
//! with a button for each kind to change them, and a button to leave the tool.

use crate::bezier::{Joint, Kind};
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use egui::{vec2, Align2, FontId, Sense, Stroke, StrokeKind, Ui};

/// How near the pointer must be to a stretch of line to take hold of it, in pixels on screen.
const REACH: f32 = 7.0;

/// A stretch of a shape's line between two of its points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub id: u64,
    pub path: usize,
    /// Which stretch: the point it starts from.
    pub piece: usize,
    /// How far along it, 0 to 1.
    pub t: f64,
}

/// The ways of joining two ends, with their pictures and names.
pub(crate) fn joints() -> [(Joint, Icon, &'static str); 3] {
    [
        (Joint::Straight, Icon::Lines, tr("Join the ends with a straight line")),
        (Joint::Curved, Icon::Curve, tr("Join the ends with a curve")),
        (Joint::Middle, Icon::Join, tr("Join the ends halfway")),
    ]
}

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
    pub(crate) fn picked_kind(&self) -> Option<Kind> {
        let mut kinds =
            self.live_picked_nodes().into_iter().filter_map(|(id, k)| match &self.doc.vectors.iter().find(|v| v.id == id)?.prim {
                Prim::Bezier { anchors, .. } => Some(anchors[k].kind()),
                _ => None,
            });
        let first = kinds.next()?;
        kinds.all(|k| k == first).then_some(first)
    }

    /// Makes every picked point this kind.
    pub(crate) fn set_picked_kind(&mut self, kind: Kind) {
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

    pub(crate) fn nodes_panel(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            crate::ui::icons::paint(ui.painter(), r, Icon::Nodes, true);
            crate::ui::bold_sized(ui, tr("Edit points"), 15.0, crate::ui::theme::TEXT());
        });
        ui.label(
            egui::RichText::new(tr("Click a point to pick it (Shift for more), then drag it or its handles."))
                .color(crate::ui::theme::MUTED()),
        );
        ui.add_space(6.0);
        let picked = self.live_picked_nodes().len();
        ui.label(egui::RichText::new(tr("Kind of point")).strong());
        let current = self.picked_kind();
        let mut chosen = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (kind, icon, name, tip) in [
                (Kind::Sharp, Icon::NodeSharp, tr("Sharp point"), tr("A corner: the lines meet straight at the point.")),
                (Kind::Smooth, Icon::NodeSmooth, tr("Smooth point"), tr("The line goes through without a bend: its handles stay in line.")),
                (Kind::Smart, Icon::NodeSmart, tr("Smart point"), tr("Smooth, its handles set by themselves from the points beside it.")),
            ] {
                if kind_tile(ui, icon, name, tip, picked > 0, current == Some(kind)).clicked() {
                    chosen = Some(kind);
                }
            }
        });
        if let Some(kind) = chosen {
            self.set_picked_kind(kind);
        }
        let note = match picked {
            0 => tr("No point picked.").to_string(),
            1 => tr("1 point picked.").to_string(),
            n => tr("{n} points picked.").replace("{n}", &n.to_string()),
        };
        ui.label(egui::RichText::new(note).size(12.0).color(crate::ui::theme::MUTED()));
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(tr(
                "Alt while dragging a handle breaks the point into a corner. A double click on a point turns it smooth or sharp.",
            ))
            .size(12.0)
            .color(crate::ui::theme::MUTED()),
        );
        ui.add_space(6.0);
        ui.label(egui::RichText::new(tr("Points of the line")).strong());
        ui.label(
            egui::RichText::new(tr("A double click on the line adds a point there. Delete takes the picked points away."))
                .size(12.0)
                .color(crate::ui::theme::MUTED()),
        );
        ui.label(
            egui::RichText::new(tr("A box drawn from an empty place picks the points inside it; the arrow keys move the picked points."))
                .size(12.0)
                .color(crate::ui::theme::MUTED()),
        );
        ui.label(
            egui::RichText::new(tr("Drag a stretch of the line to move it whole; hold Alt to bend it."))
                .size(12.0)
                .color(crate::ui::theme::MUTED()),
        );
        ui.horizontal_wrapped(|ui| {
            if crate::ui::worded_button(ui, picked > 0, Icon::Delete, tr("Delete the picked points")).clicked() {
                self.delete_picked_nodes();
            }
            if crate::ui::worded_button(ui, picked == 1, Icon::Trim, tr("Cut at the point"))
                .on_hover_text(tr("A closed line opens at the picked point; an open one becomes two."))
                .clicked()
            {
                self.break_at_picked_node();
            }
            let curves = self
                .chosen_vectors()
                .filter_map(|v| if let Prim::Bezier { closed, .. } = &v.prim { Some(*closed) } else { None })
                .collect::<Vec<_>>();
            let label = if !curves.is_empty() && curves.iter().all(|c| *c) { tr("Open the line") } else { tr("Close the line") };
            if crate::ui::worded_button(ui, !curves.is_empty(), Icon::Close, label).clicked() {
                self.toggle_closed_curves();
            }
            let convertible = !self.convertible_to_curves().is_empty();
            if crate::ui::worded_button(ui, convertible, Icon::Curve, tr("Make it a curve with points"))
                .on_hover_text(tr("A rectangle, a circle or a line becomes a curve with points, to move, add or take away."))
                .clicked()
            {
                self.convert_to_curves();
            }
        });
        ui.add_space(6.0);
        ui.label(egui::RichText::new(tr("Two ends of lines")).strong());
        let ends = self.ends_to_join().is_some();
        let mut joint = None;
        ui.horizontal_wrapped(|ui| {
            for (how, icon, name) in joints() {
                if crate::ui::worded_button(ui, ends, icon, name)
                    .on_hover_text(tr("Pick the two ends first: click one, then the other with Shift."))
                    .on_disabled_hover_text(tr("Pick the two ends first: click one, then the other with Shift."))
                    .clicked()
                {
                    joint = Some(how);
                }
            }
        });
        if let Some(how) = joint {
            self.join_ends(how);
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 80.0).max(0.0));
            if crate::ui::wide(ui, tr("Close"), 74.0).clicked() {
                self.leave_nodes();
            }
        });
    }

    /// A double click on a selected curve puts a point there (the curve keeps its shape) and picks
    /// it. False when no selected curve is within `reach`.
    pub(crate) fn add_node_at(&mut self, at: crate::geom::P, reach: f64) -> bool {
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

    /// The selected shapes that can become curves with points: one line each, not curves already,
    /// and with no drawing rule on them.
    pub(crate) fn convertible_to_curves(&self) -> Vec<u64> {
        self.doc
            .vectors
            .iter()
            .filter(|v| {
                self.selected.contains(&v.id)
                    && v.members.is_empty()
                    && v.paths.len() == 1
                    && v.paths[0].pts.len() >= 2
                    && !matches!(v.prim, Prim::Bezier { .. })
            })
            .filter(|v| !self.doc.constraints.iter().any(|c| c.items.iter().any(|e| e.vector_id() == v.id)))
            .map(|v| v.id)
            .collect()
    }

    /// Makes the selected shapes curves with points, to edit with this tool: corners where they
    /// turn sharply, smooth points where they bend.
    pub(crate) fn convert_to_curves(&mut self) {
        let ids = self.convertible_to_curves();
        if ids.is_empty() {
            self.status = tr("Select shapes made of one line, with no drawing rule on them.").into();
            return;
        }
        self.checkpoint();
        for v in self.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
            let path = &v.paths[0];
            let anchors = crate::bezier::from_points(&path.pts, path.closed);
            v.prim = Prim::Bezier { closed: path.closed && anchors.len() >= 3, anchors };
            v.paths = v.prim.paths();
        }
        // What they were drawn with no longer applies.
        for id in &ids {
            self.doc.shape_formulas.remove(id);
        }
        self.doc.fillets.retain(|m| !ids.contains(&m.vector));
        self.status = tf!("{} shapes made curves with points.", ids.len());
    }

    /// Picks the points of the selected curves inside `r` (a rectangle on the screen); with `add`,
    /// as well as those already picked.
    pub(crate) fn pick_nodes_in(&mut self, r: egui::Rect, add: bool) {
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

    /// Cuts the curve at the picked point: a closed curve opens there, an open one becomes two
    /// shapes, each ending at that point.
    pub(crate) fn break_at_picked_node(&mut self) {
        let Some((id, k)) = self.the_picked_node() else {
            self.status = tr("Pick the one point to cut the line at.").into();
            return;
        };
        let Some(vi) = self.doc.vectors.iter().position(|v| v.id == id) else { return };
        let Prim::Bezier { anchors, closed } = self.doc.vectors[vi].prim.clone() else { return };
        let n = anchors.len();
        if closed {
            // Opened at the point: it starts and ends there.
            let mut list: Vec<crate::bezier::Anchor> = anchors[k..].iter().chain(anchors[..k].iter()).copied().collect();
            let mut end = list[0];
            list[0].back = list[0].at;
            list[0].smooth = false;
            end.on = end.at;
            end.smooth = false;
            list.push(end);
            self.checkpoint();
            let v = &mut self.doc.vectors[vi];
            v.prim = Prim::Bezier { anchors: list, closed: false };
            v.paths = v.prim.paths();
            self.picked_nodes.clear();
            self.status = tr("Line opened at the point.").into();
            return;
        }
        if k == 0 || k + 1 >= n {
            self.status = tr("That point already ends the line.").into();
            return;
        }
        let mut first: Vec<crate::bezier::Anchor> = anchors[..=k].to_vec();
        let mut second: Vec<crate::bezier::Anchor> = anchors[k..].to_vec();
        if let Some(a) = first.last_mut() {
            a.on = a.at;
            a.smooth = false;
        }
        second[0].back = second[0].at;
        second[0].smooth = false;
        self.checkpoint();
        let layer = self.doc.vectors[vi].layer;
        let v = &mut self.doc.vectors[vi];
        v.prim = Prim::Bezier { anchors: first, closed: false };
        v.paths = v.prim.paths();
        let prim = Prim::Bezier { anchors: second, closed: false };
        let other = self.doc.add_vector(prim.paths(), prim);
        if let Some(o) = self.doc.vectors.iter_mut().find(|v| v.id == other) {
            o.layer = layer;
        }
        self.selected = vec![id, other];
        self.picked_nodes.clear();
        self.status = tr("Line cut in two at the point.").into();
    }

    /// The two ends of open curves to join: exactly two points picked, each ending a curve.
    pub(crate) fn ends_to_join(&self) -> Option<[(u64, usize); 2]> {
        if self.tool != Tool2::Nodes {
            return None;
        }
        let picked = self.live_picked_nodes();
        let [a, b] = picked.as_slice() else { return None };
        let ends = |(id, k): (u64, usize)| {
            self.doc.vectors.iter().any(|v| {
                v.id == id && matches!(&v.prim, Prim::Bezier { anchors, closed: false } if anchors.len() >= 2 && (k == 0 || k + 1 == anchors.len()))
            })
        };
        (ends(*a) && ends(*b)).then_some([*a, *b])
    }

    /// Joins the two picked ends: two curves become one, or a curve's own ends close it.
    pub(crate) fn join_ends(&mut self, how: Joint) {
        let Some([(a, ka), (b, kb)]) = self.ends_to_join() else { return };
        let anchors_of = |app: &App, id: u64| match app.doc.vectors.iter().find(|v| v.id == id).map(|v| &v.prim) {
            Some(Prim::Bezier { anchors, .. }) => Some(anchors.clone()),
            _ => None,
        };
        let (Some(first), Some(second)) = (anchors_of(self, a), anchors_of(self, b)) else { return };
        let (anchors, closed) = if a == b {
            let Some(loop_) = crate::bezier::close(&first, how) else {
                self.status = tr("These two ends would enclose nothing.").into();
                return;
            };
            (loop_, true)
        } else {
            // The first runs up to its picked end, the second away from its own.
            let first = if ka == 0 { crate::bezier::reversed(&first) } else { first };
            let second = if kb == 0 { second } else { crate::bezier::reversed(&second) };
            (crate::bezier::join(&first, &second, how), false)
        };
        self.checkpoint();
        self.keep_rules(|app| {
            if a != b {
                app.doc.vectors.retain(|v| v.id != b);
            }
            if let Some(v) = app.doc.vectors.iter_mut().find(|v| v.id == a) {
                v.prim = Prim::Bezier { anchors, closed };
                v.paths = v.prim.paths();
            }
        });
        self.selected = vec![a];
        self.picked_nodes.clear();
        self.status = if closed { tr("Line closed.").into() } else { tr("The two lines are now one.").into() };
    }

    /// The stretch of line of a chosen shape under `p`, to drag whole.
    pub(crate) fn stretch_under(&self, p: egui::Pos2) -> Option<Stretch> {
        let at = self.to_world(p);
        let reach = (REACH / self.view2d.scale) as f64;
        let mut best: Option<(f64, Stretch)> = None;
        let mut offer = |d: f64, s: Stretch| {
            if d <= reach && best.as_ref().is_none_or(|b| d < b.0) {
                best = Some((d, s));
            }
        };
        for v in self.chosen_vectors() {
            if let Prim::Bezier { anchors, closed } = &v.prim {
                if let Some((piece, t, _, d)) = crate::bezier::nearest(anchors, *closed, at) {
                    offer(d, Stretch { id: v.id, path: 0, piece, t });
                }
                continue;
            }
            for (path, line) in v.paths.iter().enumerate() {
                let n = line.pts.len();
                for piece in 0..n {
                    let d = crate::geom::dist2_seg(at, line.pts[piece], line.pts[(piece + 1) % n]).sqrt();
                    if d <= reach && is_straight_stretch(line, piece) {
                        offer(d, Stretch { id: v.id, path, piece, t: 0.5 });
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Puts shape `s` drags a stretch of back to `from`, then moves that stretch by `d` (or, with
    /// `bend`, pulls a curve's stretch into a bend).
    pub(crate) fn drag_stretch(&mut self, s: Stretch, from: &(Prim, Vec<crate::geom::Path>), d: crate::geom::P, bend: bool) {
        let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == s.id) else { return };
        (v.prim, v.paths) = from.clone();
        if d == [0.0, 0.0] {
            return;
        }
        if let Prim::Bezier { anchors, closed } = &mut v.prim {
            if bend {
                crate::bezier::bend_piece(anchors, *closed, s.piece, s.t, d);
            } else {
                crate::bezier::shift_piece(anchors, *closed, s.piece, d);
            }
            v.paths = v.prim.paths();
        } else if let Some(line) = v.paths.get_mut(s.path) {
            let n = line.pts.len();
            for k in [s.piece, (s.piece + 1) % n] {
                let q = &mut line.pts[k];
                *q = [q[0] + d[0], q[1] + d[1]];
            }
            v.prim = Prim::Free;
        }
    }

    /// Closes the selected open curves (their ends joined by a straight piece), or opens a closed
    /// one between its last point and its first.
    pub(crate) fn toggle_closed_curves(&mut self) {
        let ids: Vec<u64> =
            self.chosen_vectors().filter(|v| matches!(&v.prim, Prim::Bezier { anchors, .. } if anchors.len() >= 2)).map(|v| v.id).collect();
        if ids.is_empty() {
            return;
        }
        self.checkpoint();
        let mut closed_now = 0;
        for v in self.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
            if let Prim::Bezier { anchors, closed } = &mut v.prim {
                if *closed {
                    // Opened: the piece back to the start goes; a copy of the first point ends it.
                    let mut end = anchors[0];
                    end.on = end.at;
                    end.smooth = false;
                    anchors[0].back = anchors[0].at;
                    anchors[0].smooth = false;
                    if let Some(last) = anchors.last_mut() {
                        last.on = last.at;
                        last.smooth = false;
                    }
                    anchors.push(end);
                    *closed = false;
                } else if anchors.len() >= 3 || anchors.len() == 2 {
                    // Ends on the same spot become one point; otherwise a straight piece joins them.
                    let (s, e) = (anchors[0].at, anchors[anchors.len() - 1].at);
                    if (s[0] - e[0]).hypot(s[1] - e[1]) < crate::geom::SAME && anchors.len() > 2 {
                        // More than two anchors, checked just above.
                        let last = anchors.pop().unwrap();
                        anchors[0].back = last.back;
                    }
                    *closed = anchors.len() >= 2;
                    closed_now += 1;
                }
            }
            v.paths = v.prim.paths();
        }
        self.picked_nodes.clear();
        self.status = if closed_now > 0 { tr("Line closed.").into() } else { tr("Line opened.").into() };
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
    pub(crate) fn leave_nodes(&mut self) {
        self.tool = Tool2::Select;
        self.picked_nodes.clear();
        self.view2d.drag = crate::ui::drawing::canvas::Drag::None;
    }
}

/// Whether stretch `i` of a line drawn as points is a real side: not one of the many short ones
/// that draw a round.
fn is_straight_stretch(line: &crate::geom::Path, i: usize) -> bool {
    let n = line.pts.len();
    if n < 2 || (!line.closed && i + 1 >= n) {
        return false;
    }
    let at = |k: usize| line.pts[k % n];
    let (a, b) = (at(i), at(i + 1));
    let turns = |p: crate::geom::P, q: crate::geom::P, r: crate::geom::P| {
        let (u, w) = ([q[0] - p[0], q[1] - p[1]], [r[0] - q[0], r[1] - q[1]]);
        (u[0] * w[1] - u[1] * w[0]).atan2(u[0] * w[0] + u[1] * w[1]).abs() > 12f64.to_radians()
    };
    let first = (!line.closed && i == 0) || turns(at(i + n - 1), a, b);
    let last = (!line.closed && i + 2 == n) || turns(a, b, at(i + 2));
    first && last
}

/// A button showing a kind of point: its picture above its name, lit when it's the picked points' kind.
fn kind_tile(ui: &mut Ui, icon: Icon, name: &str, tip: &str, enabled: bool, active: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(78.0, 58.0), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let fill = if active {
        crate::ui::theme::ACCENT_SOFT()
    } else if enabled && resp.hovered() {
        crate::ui::theme::BUTTON_HOVER()
    } else {
        crate::ui::theme::BUTTON()
    };
    p.rect_filled(rect, 7.0, fill);
    if active {
        p.rect_stroke(rect, 7.0, Stroke::new(1.2, crate::ui::theme::ACCENT), StrokeKind::Inside);
    }
    let pic = egui::Rect::from_center_size(rect.center_top() + vec2(0.0, 20.0), vec2(28.0, 28.0));
    crate::ui::icons::paint(p, pic, icon, enabled);
    let colour = if enabled { crate::ui::theme::TEXT() } else { crate::ui::theme::MUTED() };
    p.text(rect.center_bottom() - vec2(0.0, 10.0), Align2::CENTER_CENTER, name, FontId::proportional(12.0), colour);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    resp.on_hover_text(tip)
}
