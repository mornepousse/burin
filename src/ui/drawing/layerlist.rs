//! The layers tab: the list of layers, drawn in order, and what can be done with one or several.

use crate::i18n::tr;
use crate::project::{Layer, Vector};
use crate::ui::app::App;
use crate::ui::icons::Icon;
use crate::ui::menus::pictured_row;
use crate::ui::panels::note;
use crate::ui::theme;
use crate::ui::{bold, icon_button, wide};
use egui::{Stroke, TextEdit, Ui};

/// A layer of the list being dragged: which one.
struct LayerDrag(usize);

/// What to do with a layer, once the list is drawn.
enum Wanted {
    /// Puts the first where the second is.
    Move(usize, usize),
    Duplicate(usize),
    Choose(usize),
    /// Its shapes go to another layer.
    Remove(usize),
    Delete(Vec<usize>),
}

impl App {
    pub(crate) fn layers_tab(&mut self, ui: &mut Ui) {
        self.sheets_bar(ui);
        let active = self.work.doc.active_layer;
        let count = self.work.doc.layers.len();
        self.layers_head(ui, active, count);
        ui.separator();
        let holds = self.shapes_per_layer();
        let mut wanted = None;
        for (i, shapes) in holds.iter().copied().enumerate() {
            if self.layout.shown.full_layers_only && shapes == 0 && i != self.work.doc.active_layer {
                continue;
            }
            self.layer_row(ui, i, shapes, &mut wanted);
        }
        if holds.contains(&0) {
            ui.checkbox(&mut self.layout.shown.full_layers_only, tr("Leave out the empty layers"));
        }
        ui.add_space(6.0);
        self.add_and_fill_layer_buttons(ui);
        if count > 1 {
            self.delete_several_menu(ui, count, &holds, &mut wanted);
        }
        note(ui, tr("Drag a layer by its dots to move it in the list. A right click on it duplicates or deletes it."));
        self.do_wanted_of_layer(wanted);
        self.pieces_section(ui);
    }

    /// The list's title, with the buttons that move the active layer up and down.
    fn layers_head(&mut self, ui: &mut Ui, active: usize, count: usize) {
        ui.horizontal(|ui| {
            bold(ui, tr("Layers List"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, Icon::Down, tr("Move layer down"), active + 1 < count, false).clicked() {
                    self.move_layer(active, active + 1);
                }
                if icon_button(ui, Icon::Up, tr("Move layer up"), active > 0, false).clicked() {
                    self.move_layer(active, active - 1);
                }
            });
        });
    }

    /// The buttons that add a layer and put the selection on the active one.
    fn add_and_fill_layer_buttons(&mut self, ui: &mut Ui) {
        if wide(ui, tr("Add New Layer ..."), ui.available_width() - 16.0).clicked() {
            self.work.checkpoint();
            let n = self.work.doc.layers.len() + 1;
            self.work.doc.layers.push(Layer::named(&tf!("Layer {n}")));
            self.work.doc.active_layer = n - 1;
        }
        let some = !self.work.selection.shapes.is_empty();
        if ui.add_enabled(some, egui::Button::new(tr("Move Selection to Active Layer"))).clicked() {
            self.work.checkpoint();
            let layer = self.work.doc.active_layer;
            for v in self.work.doc.vectors.iter_mut().filter(|v| self.work.selection.shapes.contains(&v.id)) {
                v.layer = layer;
            }
        }
    }

    /// The menu that deletes several layers at once: the empty ones, the hidden ones, or those shown.
    fn delete_several_menu(&self, ui: &mut Ui, count: usize, holds: &[usize], wanted: &mut Option<Wanted>) {
        ui.menu_button(tr("Delete several layers"), |ui| {
            let pick = |f: &dyn Fn(usize) -> bool| (0..count).filter(|i| f(*i)).collect::<Vec<usize>>();
            let (empty, hidden, seen) =
                (pick(&|i| holds[i] == 0), pick(&|i| !self.work.doc.layers[i].visible), pick(&|i| self.work.doc.layers[i].visible));
            for (icon, label, which) in [
                (Icon::Layer, tr("Delete the empty layers"), empty),
                (Icon::EyeOff, tr("Delete the hidden layers and their shapes"), hidden),
                (Icon::Eye, tr("Delete the layers shown and their shapes"), seen),
            ] {
                if pictured_row(ui, icon, label, String::new(), !which.is_empty()) {
                    *wanted = Some(Wanted::Delete(which));
                }
            }
        });
    }

    /// Does what was asked of a layer while the list was drawn.
    fn do_wanted_of_layer(&mut self, wanted: Option<Wanted>) {
        match wanted {
            Some(Wanted::Move(from, to)) => self.move_layer(from, to),
            Some(Wanted::Duplicate(i)) => self.duplicate_layer(i),
            Some(Wanted::Choose(i)) => {
                self.work.selection.shapes =
                    self.work.doc.vectors.iter().filter(|v| v.layer == i && self.can_be_selected(v)).map(|v| v.id).collect();
                self.work.selection.handles_on = None;
            }
            Some(Wanted::Remove(i)) => self.remove_layer(i),
            Some(Wanted::Delete(which)) => self.delete_layers(&which),
            None => {}
        }
    }

    /// One layer's line in the list, which holds `shapes` shapes.
    fn layer_row(&mut self, ui: &mut Ui, i: usize, shapes: usize, wanted: &mut Option<Wanted>) {
        let count = self.work.doc.layers.len();
        let row = ui
            .horizontal(|ui| {
                let grip = crate::ui::model::complist::dots(ui, &tf!("Move layer {}", i + 1));
                grip.dnd_set_drag_payload(LayerDrag(i));
                let mut whole = grip.on_hover_cursor(egui::CursorIcon::Grab);
                let on = self.work.doc.layers[i].visible;
                let tip = tf!("Show or hide {}", self.work.doc.layers[i].name);
                let eye = icon_button(ui, if on { Icon::Eye } else { Icon::EyeOff }, &tip, true, false);
                if eye.clicked() {
                    self.work.doc.layers[i].visible = !on;
                }
                whole |= eye;
                ui.color_edit_button_srgb(&mut self.work.doc.layers[i].color).on_hover_text(tr("Line colour"));
                let lock = self.layer_lock_button(ui, i);
                whole |= lock;
                whole |= ui.radio_value(&mut self.work.doc.active_layer, i, "").on_hover_text(tr("Draw on this layer"));
                // All the room left in the row, keeping some for the delete button. A longer name shows when pointed at.
                let room = (ui.available_width() - if count > 1 { 40.0 } else { 8.0 }).max(34.0);
                let name = self.work.doc.layers[i].name.clone();
                whole |= ui.add(TextEdit::singleline(&mut self.work.doc.layers[i].name).desired_width(room)).on_hover_text(name);
                if count > 1 {
                    let bin = icon_button(ui, Icon::Delete, &tf!("Delete layer {}", i + 1), true, false);
                    if bin.clicked() {
                        *wanted = Some(Wanted::Remove(i));
                    }
                    whole |= bin;
                }
                whole.context_menu(|ui| {
                    layer_menu_rows(ui, i, shapes, count, wanted);
                });
            })
            .response;
        layer_drop(ui, &row, i, wanted);
    }

    /// The padlock of a layer; locking it takes its shapes out of the selection.
    fn layer_lock_button(&mut self, ui: &mut Ui, i: usize) -> egui::Response {
        let locked = self.work.doc.layers[i].locked;
        let tip = tf!("Lock {}", self.work.doc.layers[i].name);
        let lock = icon_button(ui, if locked { Icon::Locked } else { Icon::Unlocked }, &tip, true, locked);
        if lock.clicked() {
            self.work.doc.layers[i].locked = !locked;
            if !locked {
                let in_layer: Vec<u64> = self.work.doc.vectors.iter().filter(|v| v.layer == i).map(|v| v.id).collect();
                self.work.selection.shapes.retain(|s| !in_layer.contains(s));
            }
        }
        lock
    }

    /// How many shapes each layer holds, those in groups too.
    fn shapes_per_layer(&self) -> Vec<usize> {
        fn add(v: &Vector, holds: &mut [usize]) {
            if let Some(n) = holds.get_mut(v.layer) {
                *n += 1;
            }
            v.members.iter().for_each(|m| add(m, holds));
        }
        let mut holds = vec![0; self.work.doc.layers.len()];
        self.work.doc.vectors.iter().for_each(|v| add(v, &mut holds));
        holds
    }

    /// Follows the layers to their new places everywhere they're spoken of. `to[i]` is where layer
    /// `i` went; None once it's gone, and what still speaks of it then goes by `instead`.
    fn relabel_layers(&mut self, to: &[Option<usize>], instead: usize) {
        let at = |l: usize| to.get(l).copied().flatten().unwrap_or(instead);
        for v in &mut self.work.doc.vectors {
            v.each_mut(&mut |v| v.layer = at(v.layer));
        }
        for f in self.work.doc.toolpaths.iter_mut().filter_map(|t| t.op.selector.as_mut()) {
            f.layers = f.layers.iter().filter_map(|l| to.get(*l).copied().flatten()).collect();
        }
        self.work.doc.active_layer = at(self.work.doc.active_layer).min(self.work.doc.layers.len().saturating_sub(1));
        self.work.dirty = true;
    }

    /// Moves layer `from` to place `to` in the list.
    fn move_layer(&mut self, from: usize, to: usize) {
        let count = self.work.doc.layers.len();
        if from >= count || to >= count || from == to {
            return;
        }
        self.work.checkpoint();
        let mut order: Vec<usize> = (0..count).collect();
        let moved = order.remove(from);
        order.insert(to, moved);
        let layer = self.work.doc.layers.remove(from);
        self.work.doc.layers.insert(to, layer);
        let places: Vec<Option<usize>> = (0..count).map(|i| order.iter().position(|o| *o == i)).collect();
        self.relabel_layers(&places, 0);
    }

    /// Takes layer `gone` out of the list; its shapes go to the first one left.
    fn remove_layer(&mut self, gone: usize) {
        let count = self.work.doc.layers.len();
        if count < 2 || gone >= count {
            return;
        }
        self.work.checkpoint();
        self.work.doc.layers.remove(gone);
        let places: Vec<Option<usize>> = (0..count).map(|i| (i != gone).then_some(i - usize::from(i > gone))).collect();
        self.relabel_layers(&places, 0);
    }

    /// Deletes the layers of `which` and the shapes on them. One layer is always left, empty.
    fn delete_layers(&mut self, which: &[usize]) {
        let count = self.work.doc.layers.len();
        self.work.checkpoint();
        let before = self.work.doc.vectors.len();
        self.work.doc.vectors.retain(|v| !which.contains(&v.layer));
        let left: std::collections::HashSet<u64> = self.work.doc.vectors.iter().map(|v| v.id).collect();
        self.work.selection.shapes.retain(|id| left.contains(id));
        let mut kept: Vec<usize> = (0..count).filter(|i| !which.contains(i)).collect();
        if kept.is_empty() {
            kept.push(self.work.doc.active_layer.min(count.saturating_sub(1)));
        }
        // What a group holds stays with it, on the group's own layer.
        for v in &mut self.work.doc.vectors {
            let layer = v.layer;
            v.each_mut(&mut |m| {
                if !kept.contains(&m.layer) {
                    m.layer = layer;
                }
            });
        }
        let places: Vec<Option<usize>> = (0..count).map(|i| kept.iter().position(|k| *k == i)).collect();
        let layers = std::mem::take(&mut self.work.doc.layers);
        self.work.doc.layers = layers.into_iter().enumerate().filter(|(i, _)| kept.contains(i)).map(|(_, l)| l).collect();
        self.relabel_layers(&places, 0);
        let (layers, shapes) = (count - kept.len(), before - self.work.doc.vectors.len());
        let layers = tn!(layers, "{layers} layer", "{layers} layers");
        let shapes = tn!(shapes, "{shapes} shape", "{shapes} shapes");
        self.work.notices.status = tf!("Deleted: {layers}, {shapes}");
    }

    /// Copies a layer with all its shapes just below it in the list; the copies are selected and the
    /// copy is the layer drawn on.
    fn duplicate_layer(&mut self, i: usize) {
        let Some(mut layer) = self.work.doc.layers.get(i).cloned() else { return };
        self.work.checkpoint();
        layer.name = tf!("{} copy", layer.name);
        layer.visible = true;
        let new = i + 1;
        self.work.doc.layers.insert(new, layer);
        let count = self.work.doc.layers.len() - 1;
        let places: Vec<Option<usize>> = (0..count).map(|k| Some(k + usize::from(k > i))).collect();
        self.relabel_layers(&places, 0);
        let mut pieces: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
        let mut copies: Vec<Vector> = self.work.doc.vectors.iter().filter(|v| v.layer == i).cloned().collect();
        for c in &mut copies {
            c.each_mut(&mut |m| {
                m.id = self.work.doc.new_id();
                if m.layer == i {
                    m.layer = new;
                }
                if let Some(p) = m.piece {
                    m.piece = Some(*pieces.entry(p).or_insert_with(|| self.work.doc.new_id()));
                }
            });
        }
        for (old, fresh) in &pieces {
            if let Some(name) = self.work.doc.piece_names.get(old).cloned() {
                self.work.doc.piece_names.insert(*fresh, name);
            }
        }
        self.work.doc.active_layer = new;
        self.work.selection.shapes = copies.iter().filter(|v| self.can_be_selected(v)).map(|v| v.id).collect();
        self.work.selection.handles_on = None;
        self.work.doc.vectors.extend(copies);
    }
}

/// What a right click on a layer offers: duplicate it, select its shapes, delete it with or without them.
fn layer_menu_rows(ui: &mut Ui, i: usize, shapes: usize, count: usize, wanted: &mut Option<Wanted>) {
    if pictured_row(ui, Icon::Duplicate, tr("Duplicate the layer and its shapes"), String::new(), true) {
        *wanted = Some(Wanted::Duplicate(i));
    }
    if pictured_row(ui, Icon::Select, tr("Select its shapes"), String::new(), shapes > 0) {
        *wanted = Some(Wanted::Choose(i));
    }
    ui.separator();
    if pictured_row(ui, Icon::Delete, tr("Delete the layer, keeping its shapes"), String::new(), count > 1) {
        *wanted = Some(Wanted::Remove(i));
    }
    if pictured_row(ui, Icon::Trash, tr("Delete the layer and its shapes"), String::new(), count > 1) {
        *wanted = Some(Wanted::Delete(vec![i]));
    }
}

/// Another layer dragged over this one: a line where it would go, above or below, and the move when it's let go.
fn layer_drop(ui: &Ui, row: &egui::Response, i: usize, wanted: &mut Option<Wanted>) {
    // Another layer dragged over it: a line where it would go, above or below.
    let below = ui.input(|inp| inp.pointer.interact_pos()).is_some_and(|p| p.y > row.rect.center().y);
    if row.dnd_hover_payload::<LayerDrag>().is_some_and(|d| d.0 != i) {
        let y = if below { row.rect.bottom() } else { row.rect.top() };
        ui.painter().line_segment([egui::pos2(row.rect.left(), y), egui::pos2(row.rect.right(), y)], Stroke::new(2.0, theme::ACCENT));
    }
    if let Some(d) = row.dnd_release_payload::<LayerDrag>() {
        // Taken out of the list first, what's after it moves up by one.
        let to = i + usize::from(below);
        *wanted = Some(Wanted::Move(d.0, if d.0 < to { to - 1 } else { to }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{rect, Path};
    use crate::project::Prim;

    /// Three layers, "Layer 1", "B" and "C", with a square on each of the first two.
    fn layered() -> App {
        let mut a = crate::ui::ui_tests::new_job();
        for name in ["B", "C"] {
            a.work.doc.layers.push(Layer::named(name));
        }
        for layer in 0..2 {
            a.work.doc.active_layer = layer;
            a.work.doc.add_vector(vec![Path::closed(rect([2.0, 2.0], 1.0, 1.0, 0.0))], Prim::Free);
        }
        a.work.doc.active_layer = 0;
        a
    }

    fn names(a: &App) -> Vec<&str> {
        a.work.doc.layers.iter().map(|l| l.name.as_str()).collect()
    }

    fn on(a: &App) -> Vec<&str> {
        a.work.doc.vectors.iter().map(|v| a.work.doc.layers[v.layer].name.as_str()).collect()
    }

    #[test]
    fn shapes_and_toolpath_filters_follow_a_layer_moved_in_the_list() {
        let mut a = layered();
        let tool = crate::cam::toolpath::default_tools().remove(0);
        let mut op = crate::cam::toolpath::blank_op(crate::cam::toolpath::OpKind::Pocket, "Pocket".into(), tool, 1.0, Vec::new());
        op.selector = Some(crate::cam::toolpath::VectorFilter { layers: vec![1], ..Default::default() });
        a.work.doc.toolpaths.push(crate::project::Toolpath {
            group: None,
            op,
            visible: true,
            color: [0; 3],
            moves: Default::default(),
            kept_moves: None,
            kept_steps: None,
            face: 0,
            sheet: 0,
        });
        let (first, shapes) = (a.work.doc.layers[0].name.clone(), on(&a).len());
        a.move_layer(1, 0);
        assert_eq!(names(&a), ["B", first.as_str(), "C"]);
        assert_eq!((on(&a), shapes), (vec![first.as_str(), "B"], 2));
        assert_eq!(a.work.doc.toolpaths[0].op.selector.as_ref().unwrap().layers, [0]);
        assert_eq!(a.work.doc.active_layer, 1, "still drawing on the first");
        a.move_layer(0, 2);
        assert_eq!(names(&a), [first.as_str(), "C", "B"]);
        assert_eq!(on(&a), [first.as_str(), "B"]);
    }

    #[test]
    fn a_duplicated_layer_brings_its_shapes() {
        let mut a = layered();
        a.duplicate_layer(1);
        assert_eq!(names(&a)[1..], ["B", "B copy", "C"]);
        assert_eq!(on(&a)[1..], ["B", "B copy"]);
        assert_eq!(a.work.selection.shapes, [a.work.doc.vectors[2].id]);
        assert_ne!(a.work.doc.vectors[1].id, a.work.doc.vectors[2].id);
        assert_eq!(a.work.doc.active_layer, 2);
    }

    #[test]
    fn deleting_layers_takes_their_shapes_and_leaves_at_least_one_layer() {
        let mut a = layered();
        let first = a.work.doc.layers[0].name.clone();
        a.delete_layers(&[2]);
        assert_eq!((names(&a), a.work.doc.vectors.len()), (vec![first.as_str(), "B"], 2), "an empty one");
        a.work.doc.layers[0].visible = false;
        a.delete_layers(&[0]);
        assert_eq!((names(&a), on(&a)), (vec!["B"], vec!["B"]));
        a.delete_layers(&[0]);
        assert_eq!((names(&a), a.work.doc.vectors.len()), (vec!["B"], 0));
    }

    #[test]
    fn a_removed_layers_shapes_stay_in_the_drawing() {
        let mut a = layered();
        let first = a.work.doc.layers[0].name.clone();
        a.remove_layer(1);
        assert_eq!((names(&a), on(&a)), (vec![first.as_str(), "C"], vec![first.as_str(), first.as_str()]));
    }
}
