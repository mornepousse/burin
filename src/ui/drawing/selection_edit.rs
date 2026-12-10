//! Choosing shapes and editing them: the selection, copy and paste, moving and aligning, groups and pieces, welding and subtracting, and adding a 3D component.

use crate::geom::{self, BoolOp, Path, P};
use crate::model3d::relief::Component;
use crate::ui::app::*;
use std::sync::Arc;

/// The ids of the shapes chosen, to look shapes up in.
#[derive(Clone)]
pub(super) struct Chosen(Arc<std::collections::HashSet<u64>>);

impl Chosen {
    pub(super) fn has(&self, id: u64) -> bool {
        self.0.contains(&id)
    }
}

impl App {
    /// The shapes chosen, in the drawing's order.
    pub(crate) fn chosen_vectors(&self) -> impl Iterator<Item = &Vector> + Clone {
        let chosen = self.chosen();
        self.doc.vectors.iter().filter(move |v| chosen.has(v.id))
    }

    /// What is chosen, to look shapes up in: quick however many there are.
    pub(super) fn chosen(&self) -> Chosen {
        Chosen(Arc::new(self.selected.iter().copied().collect()))
    }

    pub(crate) fn selected_paths(&self) -> Vec<Path> {
        self.chosen_vectors().flat_map(|v| v.paths.iter().cloned()).collect()
    }

    pub(crate) fn selected_bbox(&self) -> Option<(P, P)> {
        geom::bbox(self.chosen_vectors().flat_map(|v| v.paths.iter()))
    }

    pub(crate) fn apply_draw(&mut self) {
        let LeftForm::Draw(form) = &self.left else { return };
        let form = form.clone();
        if matches!(form.kind, DrawKind::Polyline | DrawKind::Curve) {
            self.finish_line(false);
            return;
        }
        let Some(prim) = form.prim() else { return };
        let paths = prim.paths();
        if paths.is_empty() {
            self.status = crate::i18n::tr("Type some text first.").into();
            return;
        }
        self.checkpoint();
        let existing = form.editing.filter(|id| self.doc.vectors.iter().any(|v| v.id == *id));
        let id = match existing.and_then(|id| self.doc.vectors.iter_mut().find(|v| v.id == id)) {
            Some(v) => {
                v.paths = paths.clone();
                v.prim = prim;
                v.id
            }
            None => self.doc.add_vector(paths.clone(), prim),
        };
        // The sums it was typed with stay with it, so a variable changed later redraws it.
        let sums: std::collections::BTreeMap<String, String> =
            form.formulas.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| (k.clone(), v.clone())).collect();
        if sums.is_empty() {
            self.doc.shape_formulas.remove(&id);
        } else {
            self.doc.shape_formulas.insert(id, ShapeFormulas { values: sums, anchor: form.anchor });
        }
        self.selected = vec![id];
        if let LeftForm::Draw(f) = &mut self.left {
            f.editing = Some(id);
        }
        if existing.is_none() {
            return;
        }
        // A rule on the shape has the last word; say so rather than quietly undoing the typing.
        let ruled = self.doc.constraints.iter().any(|c| c.items.iter().any(|e| e.vector_id() == id));
        if ruled {
            self.maintain_constraints();
        }
        let now = self.doc.vectors.iter().find(|v| v.id == id).cloned();
        if let Some(v) = now.filter(|v| ruled && v.paths != paths) {
            if let LeftForm::Draw(f) = &mut self.left {
                f.load_shape(&v);
            }
            self.status = crate::i18n::tr("A rule on this shape kept its size. Change the rule's dimension, or remove the rule.").into();
        }
    }

    /// Turns the clicked points of the line tools into a shape.
    pub(crate) fn finish_line(&mut self, close: bool) {
        let LeftForm::Draw(form) = &mut self.left else { return };
        let pts = std::mem::take(&mut form.points);
        let curve = form.kind == DrawKind::Curve;
        let bent = self.bent_line(&pts).filter(|_| !curve);
        self.line_tool.bends.clear();
        self.line_tool.pulling = false;
        if pts.len() < 2 {
            return;
        }
        self.checkpoint();
        let id = if let Some(anchors) = bent {
            let prim = Prim::Bezier { anchors, closed: close };
            self.doc.add_vector(prim.paths(), prim)
        } else if curve {
            // A curve keeps its clicked points as anchors with handles, for the node tool.
            let prim = Prim::Bezier { anchors: crate::bezier::through(&pts, close), closed: close };
            self.doc.add_vector(prim.paths(), prim)
        } else {
            self.doc.add_vector(vec![Path { pts, closed: close }], Prim::Free)
        };
        self.selected = vec![id];
    }

    pub(crate) fn delete_selected(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        self.checkpoint();
        let sel = std::mem::take(&mut self.selected);
        self.doc.vectors.retain(|v| !sel.contains(&v.id));
    }

    /// Keeps the selected shapes for pasting, and puts them on the computer's clipboard too, as an
    /// SVG drawing at their real size. Two reasons: on a computer the window library only passes
    /// Ctrl+V on when that clipboard holds text, so with nothing there pasting did nothing (the
    /// person's report); and the shapes can then be pasted into a drawing program. Burin's own.
    pub(crate) fn copy_selected(&mut self) {
        self.clipboard = self.chosen_vectors().cloned().collect();
        if self.clipboard.is_empty() {
            return;
        }
        let paths: Vec<Path> = self.clipboard.iter().flat_map(|v| v.paths.iter().cloned()).collect();
        let unit = if self.doc.job.units == Units::Mm { "mm" } else { "in" };
        let svg = crate::export::svg_text(&paths, self.doc.job.width, self.doc.job.height, unit);
        self.clipboard_sent = Some(svg.clone());
        self.clipboard_out = Some(svg);
    }

    /// Ctrl+V with what the computer's clipboard holds: an SVG drawing another program put there
    /// comes in as shapes, selected, where it was drawn; anything else (Burin's own copy, other
    /// text, a picture, nothing) pastes the shapes Burin copied.
    pub(crate) fn paste_from(&mut self, text: Option<String>) {
        let foreign_svg = text.filter(|t| Some(t) != self.clipboard_sent.as_ref() && t.contains("<svg"));
        let Some(svg) = foreign_svg else {
            self.paste();
            return;
        };
        let per_inch = if self.doc.job.units == Units::Mm { 25.4 } else { 1.0 };
        match crate::import::svg::read(&svg, per_inch) {
            Ok(d) if !d.objects.is_empty() => {
                self.checkpoint();
                self.selected.clear();
                for paths in d.objects {
                    let id = self.doc.add_vector(paths, Prim::Free);
                    self.selected.push(id);
                }
                self.view3d = false;
                self.handles_on = Some(self.selected.clone());
                self.status = tf!("Pasted {} shapes from the clipboard's drawing.", self.selected.len());
            }
            _ => self.paste(),
        }
    }

    pub(crate) fn paste(&mut self) {
        if self.clipboard.is_empty() {
            return;
        }
        self.checkpoint();
        // The copy goes exactly where the original is, to be moved from there by a known
        // distance (the person's way: copy, paste, move in relative).
        let items = self.clipboard.clone();
        self.selected.clear();
        let mut pairs = Vec::new();
        for mut v in items {
            let original = v.id;
            v.id = self.doc.new_id();
            pairs.push((original, v.id));
            v.layer = self.doc.active_layer;
            // Pasted onto the sheet and side showing, wherever it was copied from.
            v.sheet = self.doc.active_sheet;
            v.face = self.doc.active_face;
            self.selected.push(v.id);
            self.doc.vectors.push(v);
        }
        let pasted = self.selected.clone();
        self.doc.sort_out_copied_pieces(&pasted);
        self.doc.join_copies_to_toolpaths(&pairs);
        // The copy comes selected with its handles showing, ready to be moved or sized, as the
        // second click on a shape gives (seen by the person).
        self.handles_on = Some(self.selected.clone());
    }

    pub(crate) fn map_selected(&mut self, f: impl Fn(P) -> P) {
        for v in self.doc.vectors.iter_mut().filter(|v| self.selected.contains(&v.id)) {
            v.carry_turn(&f);
            // A curve keeps its anchors and handles, moved the same way.
            if matches!(v.prim, Prim::Bezier { .. }) {
                v.prim = v.prim.mapped(&f);
                v.paths = v.prim.paths();
                continue;
            }
            for p in v.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                *p = f(*p);
            }
            v.prim = Prim::Free;
        }
    }

    /// What moves when the selection does: the rest of its pieces too, unless adjusting within one.
    pub(super) fn moving_ids(&self) -> Vec<u64> {
        if self.adjust_piece {
            self.selected.clone()
        } else {
            self.doc.with_their_pieces(&self.selected)
        }
    }

    /// The box of what moves when the selection does.
    pub(super) fn moving_bbox(&self) -> Option<(P, P)> {
        let ids: std::collections::HashSet<u64> = self.moving_ids().into_iter().collect();
        geom::bbox(self.doc.vectors.iter().filter(|v| ids.contains(&v.id)).flat_map(|v| v.paths.iter()))
    }

    /// Reshapes what moves when the selection does: for what turns or flips a piece as one.
    pub(super) fn map_moving(&mut self, f: impl Fn(P) -> P) {
        let moving = self.moving_ids();
        let keep = std::mem::replace(&mut self.selected, moving);
        self.map_selected(f);
        self.selected = keep;
    }

    pub(crate) fn translate_selected(&mut self, dx: f64, dy: f64) {
        let ids = self.moving_ids();
        self.translate_ids(&ids, dx, dy);
        // Its rotation centre goes along with it.
        let key = self.centre_key();
        if let Some(c) = self.rotate_centres.get_mut(&key) {
            *c = [c[0] + dx, c[1] + dy];
        }
    }

    /// What the selection's rotation centre is kept under: its shapes, in order of their ids.
    pub(super) fn centre_key(&self) -> Vec<u64> {
        let mut ids = self.selected.clone();
        ids.sort_unstable();
        ids
    }

    /// Moves the selection's rotation centre (or, with None, puts it back in the middle).
    pub(crate) fn set_rotation_centre(&mut self, at: Option<P>) {
        let key = self.centre_key();
        match at {
            Some(p) => {
                self.rotate_centres.insert(key, p);
            }
            None => {
                self.rotate_centres.remove(&key);
            }
        }
    }

    pub(crate) fn translate_ids(&mut self, ids: &[u64], dx: f64, dy: f64) {
        for v in self.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
            for p in v.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                p[0] += dx;
                p[1] += dy;
            }
            v.prim.translate(dx, dy);
        }
    }

    /// `ax`/`ay`: -1 left/bottom, 0 centre, 1 right/top of the job; `None` leaves that axis alone.
    pub(crate) fn align_selected(&mut self, ax: Option<i32>, ay: Option<i32>) {
        let Some((lo, hi)) = self.moving_bbox() else { return };
        self.checkpoint();
        let (w, h) = (self.doc.job.width, self.doc.job.height);
        let dx = match ax {
            Some(-1) => -lo[0],
            Some(1) => w - hi[0],
            Some(_) => w / 2.0 - (lo[0] + hi[0]) / 2.0,
            None => 0.0,
        };
        let dy = match ay {
            Some(-1) => -lo[1],
            Some(1) => h - hi[1],
            Some(_) => h / 2.0 - (lo[1] + hi[1]) / 2.0,
            None => 0.0,
        };
        self.translate_selected(dx, dy);
    }

    /// Draws the outline `distance` outside the selected closed shapes (or inside them), its
    /// corners `sharp` or rounded.
    pub(crate) fn offset_selected(&mut self, distance: f64, outward: bool, sharp: bool) {
        let loops: Vec<Vec<P>> = self.selected_paths().into_iter().filter(|p| p.closed && p.pts.len() >= 3).map(|p| p.pts).collect();
        if loops.is_empty() {
            self.status = crate::i18n::tr("Offset needs a closed shape.").into();
            return;
        }
        let by = if outward { distance.abs() } else { -distance.abs() };
        // Rounds drawn to a two hundredth of a millimetre.
        let sag = geom::arc_sag(self.doc.job.units == Units::Mm);
        let loops = crate::model3d::solid::grown(&loops, by, sharp, sag);
        if loops.is_empty() {
            self.status = crate::i18n::tr("That offset leaves nothing: try a smaller distance.").into();
            return;
        }
        self.checkpoint();
        let piece = self.doc.shared_piece(&self.selected);
        let id = self.doc.add_vector(loops.into_iter().map(Path::closed).collect(), Prim::Free);
        self.doc.put_in_piece(&[id], piece);
        self.selected = vec![id];
    }

    pub(crate) fn group_selected(&mut self) {
        self.keep_rules(App::group_inner);
    }

    fn group_inner(&mut self) {
        let chosen: Vec<u64> = self.selected.iter().copied().filter(|id| self.doc.vectors.iter().any(|v| v.id == *id)).collect();
        if chosen.len() < 2 {
            self.status = crate::i18n::tr("Select two or more shapes to group.").into();
            return;
        }
        self.checkpoint();
        self.group_now(chosen);
    }

    /// Puts these shapes in a new group, which ends up selected.
    pub(super) fn group_now(&mut self, chosen: Vec<u64>) {
        self.selected.clear();
        let mut members = Vec::with_capacity(chosen.len());
        for id in chosen {
            if let Some(at) = self.doc.vectors.iter().position(|v| v.id == id) {
                members.push(self.doc.vectors.remove(at));
            }
        }
        // On the layer they share, or else on the active one; either way one that can be seen.
        let layer = if members.iter().all(|m| m.layer == members[0].layer) { members[0].layer } else { self.doc.active_layer };
        self.show_layer(layer);
        let id = self.doc.new_id();
        let paths = members.iter().flat_map(|m| m.paths.iter().cloned()).collect();
        let construction = members.iter().all(|m| m.construction);
        let turn = crate::ui::drawing::turnedbox::shared_turn(members.iter());
        let piece = members[0].piece.filter(|p| members.iter().all(|m| m.piece == Some(*p)));
        self.doc.vectors.push(Vector {
            id,
            paths,
            layer,
            prim: Prim::Free,
            construction,
            members,
            dimension: None,
            on_curve: None,
            turn,
            piece,
            face: self.doc.active_face,
            sheet: self.doc.active_sheet,
        });
        self.selected = vec![id];
    }

    fn show_layer(&mut self, layer: usize) {
        if let Some(l) = self.doc.layers.get_mut(layer) {
            l.visible = true;
        }
    }

    /// Makes a piece of the selection. Groups in it come apart first, so each shape can be chosen.
    pub(crate) fn make_piece(&mut self) {
        if !self.can_make_piece() {
            self.status = crate::i18n::tr("Select two or more shapes, or a group, to make a piece.").into();
            return;
        }
        self.keep_rules(|a| {
            a.checkpoint();
            let groups: Vec<u64> = a.chosen_vectors().filter(|v| v.is_group()).map(|v| v.id).collect();
            a.selected.retain(|id| !groups.contains(id));
            for id in groups {
                if let Some(at) = a.doc.vectors.iter().position(|v| v.id == id) {
                    let group = a.doc.vectors.remove(at);
                    let released = a.release(group, true, true);
                    a.selected.extend(released);
                }
            }
            let name = a.doc.next_piece_name();
            let piece = a.doc.new_id();
            a.doc.piece_names.insert(piece, name);
            let count = a.selected.len();
            for v in a.doc.vectors.iter_mut().filter(|v| a.selected.contains(&v.id)) {
                v.piece = Some(piece);
            }
            a.status = tf!("Made a piece of {count} shapes: each can be selected alone, and they move together.");
        });
    }

    pub(crate) fn can_make_piece(&self) -> bool {
        self.selected.len() >= 2 || self.chosen_vectors().any(|v| v.is_group())
    }

    pub(crate) fn selection_in_piece(&self) -> bool {
        self.chosen_vectors().any(|v| v.piece.is_some())
    }

    /// The shapes stay as they are, but no longer move together.
    pub(crate) fn release_piece(&mut self) {
        if !self.selection_in_piece() {
            return;
        }
        self.checkpoint();
        let ids = self.doc.with_their_pieces(&self.selected);
        for v in self.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
            v.piece = None;
        }
        self.adjust_piece = false;
    }

    pub(crate) fn select_piece(&mut self) {
        self.selected = self.doc.with_their_pieces(&self.selected);
    }

    /// Whether something selected can be taken apart.
    pub(crate) fn can_ungroup(&self) -> bool {
        self.chosen_vectors().any(|v| v.is_group() || v.paths.len() > 1)
    }

    /// Takes the selected groups apart by one level, each shape back on its own layer.
    pub(crate) fn ungroup_selected(&mut self) {
        self.ungroup_with(false, true);
    }

    /// `deep` takes apart the groups inside as well. Without `own_layers` everything stays on the
    /// layer the group was on.
    pub(crate) fn ungroup_with(&mut self, deep: bool, own_layers: bool) {
        self.keep_rules(|a| a.ungroup_inner(deep, own_layers));
    }

    fn ungroup_inner(&mut self, deep: bool, own_layers: bool) {
        let chosen: Vec<u64> = self.chosen_vectors().filter(|v| v.is_group() || v.paths.len() > 1).map(|v| v.id).collect();
        if chosen.is_empty() {
            self.status = crate::i18n::tr("Select a group to ungroup.").into();
            return;
        }
        self.checkpoint();
        self.selected.retain(|id| !chosen.contains(id));
        for id in chosen {
            if let Some(at) = self.doc.vectors.iter().position(|v| v.id == id) {
                let group = self.doc.vectors.remove(at);
                let released = self.release(group, deep, own_layers);
                self.selected.extend(released);
            }
        }
    }

    /// Puts what a group holds back on the sheet, and says what's there now.
    fn release(&mut self, group: Vector, deep: bool, own_layers: bool) -> Vec<u64> {
        let members = match group.members_now() {
            Some(members) => members,
            // Lines that were never separate shapes, or a group whose lines have since been changed.
            None => group
                .paths
                .iter()
                .map(|p| Vector {
                    id: self.doc.new_id(),
                    paths: vec![p.clone()],
                    layer: group.layer,
                    prim: Prim::Free,
                    construction: group.construction,
                    members: Vec::new(),
                    dimension: None,
                    on_curve: None,
                    turn: 0.0,
                    piece: None,
                    face: group.face,
                    sheet: group.sheet,
                })
                .collect(),
        };
        let mut ids = Vec::with_capacity(members.len());
        for mut member in members {
            if deep && member.is_group() {
                ids.extend(self.release(member, deep, own_layers));
                continue;
            }
            // A copy of a group holds shapes that go by the same names as the first one's.
            if self.doc.top_of(member.id).is_some() {
                member.id = self.doc.new_id();
            }
            if !own_layers || member.layer >= self.doc.layers.len() {
                member.layer = group.layer;
            }
            self.show_layer(member.layer);
            ids.push(member.id);
            self.doc.vectors.push(member);
        }
        // A toolpath made from the group goes on with what was in it.
        for t in &mut self.doc.toolpaths {
            if let Some(at) = t.op.source.iter().position(|s| *s == group.id) {
                t.op.source.splice(at..=at, ids.iter().copied());
            }
        }
        ids
    }

    pub(super) fn close_selected(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        self.checkpoint();
        for v in self.doc.vectors.iter_mut().filter(|v| self.selected.contains(&v.id)) {
            for p in &mut v.paths {
                if p.pts.len() >= 3 {
                    p.closed = true;
                }
            }
            v.prim = Prim::Free;
        }
    }

    /// Whether the selection can be welded, subtracted or kept where it overlaps: two shapes, or
    /// to weld, one text or group whose own letters or shapes become one.
    pub(super) fn can_combine(&self, op: BoolOp) -> bool {
        match self.selected.as_slice() {
            [] => false,
            [one] => {
                op == BoolOp::Weld && self.doc.vectors.iter().any(|v| v.id == *one && (v.is_group() || matches!(v.prim, Prim::Text { .. })))
            }
            _ => true,
        }
    }

    pub(crate) fn boolean_selected(&mut self, op: BoolOp) {
        self.keep_rules(|a| a.boolean_inner(op));
    }

    fn boolean_inner(&mut self, op: BoolOp) {
        let items: Vec<Vector> = self.chosen_vectors().cloned().collect();
        if !self.can_combine(op) || items.iter().any(|v| v.paths.iter().all(|p| !p.closed)) {
            self.status = crate::i18n::tr("Select two or more closed shapes.").into();
            return;
        }
        let mut result = items[0].solid_outline();
        for v in &items[1..] {
            result = geom::boolean(&result, &v.solid_outline(), op);
        }
        if result.is_empty() {
            self.status = crate::i18n::tr("Those shapes don't overlap, so nothing is left.").into();
            return;
        }
        self.checkpoint();
        let sel = std::mem::take(&mut self.selected);
        let piece = self.doc.shared_piece(&sel);
        self.doc.vectors.retain(|v| !sel.contains(&v.id));
        self.selected = vec![self.doc.add_vector(result, Prim::Free)];
        self.doc.put_in_piece(&self.selected.clone(), piece);
    }

    pub(crate) fn add_component(&mut self, form: ShapeForm) {
        if let Some(i) = form.editing.filter(|i| *i < self.doc.components.len()) {
            self.checkpoint();
            let c = &mut self.doc.components[i];
            form.give(c);
        } else {
            let cut = self.cut_ids();
            let paths: Vec<Path> = self
                .doc
                .vectors
                .iter()
                .filter(|v| cut.contains(&v.id))
                .flat_map(|v| v.paths.iter().cloned())
                .filter(|p| p.closed)
                .collect();
            if paths.is_empty() {
                self.status = crate::i18n::tr("Select a closed shape in the 2D view first.").into();
                return;
            }
            self.checkpoint();
            let n = self.doc.components.len() + 1;
            self.doc.components.push(Component {
                name: tf!("Shape {n}"),
                paths,
                profile: form.profile,
                height: form.height,
                base: form.base,
                combine: form.combine,
                visible: true,
                surface: None,
                whole: false,
                shaping: form.shaping.boxed(),
                ..Default::default()
            });
            self.selected_comp = Some(n - 1);
        }
        self.model_dirty = true;
        self.carve.sim = None;
        self.view3d = true;
    }

    pub(crate) fn refresh_model(&mut self) {
        if !self.model_dirty {
            return;
        }
        self.model_dirty = false;
        self.doc.put_on_levels();
        // Coarser while one of its handles is dragged, to keep up with it.
        let points = self.doc.job.points();
        self.model =
            self.doc.model_heights(if self.shape_handles.held.is_some() || self.replace_below.as_ref().is_some_and(|r| r.is_held()) {
                points.min(80_000)
            } else {
                points
            });
        self.bump_surface();
    }
}
