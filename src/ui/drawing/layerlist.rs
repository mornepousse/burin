//! The layers tab: the list of layers, drawn in order, and what can be done with one or several.

use crate::i18n::tr;
use crate::project::Layer;
use crate::ui::app::{App, Work};
use crate::ui::icons::Icon;
use crate::ui::menus::pictured_row;
use crate::ui::panels::note;
use crate::ui::{bold, icon_button, theme, wide};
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
        self.drawing.view2d.sheets_bar(&mut self.work, &mut self.model3d, ui);
        let active = self.work.doc.active_layer;
        let count = self.work.doc.layers.len();
        layers_head(&mut self.work, ui, active, count);
        ui.separator();
        let holds = self.work.doc.shapes_per_layer();
        let mut wanted = None;
        for (i, shapes) in holds.iter().copied().enumerate() {
            if self.layout.shown.full_layers_only && shapes == 0 && i != self.work.doc.active_layer {
                continue;
            }
            layer_row(&mut self.work, ui, i, shapes, &mut wanted);
        }
        if holds.contains(&0) {
            ui.checkbox(&mut self.layout.shown.full_layers_only, tr("Leave out the empty layers"));
        }
        ui.add_space(6.0);
        add_and_fill_layer_buttons(&mut self.work, ui);
        if count > 1 {
            delete_several_menu(&self.work, ui, count, &holds, &mut wanted);
        }
        note(ui, tr("Drag a layer by its dots to move it in the list. A right click on it duplicates or deletes it."));
        do_wanted_of_layer(&mut self.work, wanted);
        self.pictures_section(ui);
        self.machining.pieces_section(&mut self.work, &mut self.model3d, ui);
    }
}

/// The list's title, with the buttons that move the active layer up and down.
fn layers_head(work: &mut Work, ui: &mut Ui, active: usize, count: usize) {
    ui.horizontal(|ui| {
        bold(ui, tr("Layers List"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, Icon::Down, tr("Move layer down"), active + 1 < count, false).clicked() {
                move_layer(work, active, active + 1);
            }
            if icon_button(ui, Icon::Up, tr("Move layer up"), active > 0, false).clicked() {
                move_layer(work, active, active - 1);
            }
        });
    });
}

/// The buttons that add a layer and put the selection on the active one.
fn add_and_fill_layer_buttons(work: &mut Work, ui: &mut Ui) {
    if wide(ui, tr("Add New Layer ..."), ui.available_width() - 16.0).clicked() {
        work.checkpoint();
        let n = work.doc.layers.len() + 1;
        work.doc.layers.push(Layer::named(&tf!("Layer {n}")));
        work.doc.active_layer = n - 1;
    }
    let some = !work.selection.shapes.is_empty();
    if ui.add_enabled(some, egui::Button::new(tr("Move Selection to Active Layer"))).clicked() {
        work.checkpoint();
        let layer = work.doc.active_layer;
        for v in work.doc.vectors.iter_mut().filter(|v| work.selection.shapes.contains(&v.id())) {
            v.layer = layer;
        }
    }
}

/// The menu that deletes several layers at once: the empty ones, the hidden ones, or those shown.
fn delete_several_menu(work: &Work, ui: &mut Ui, count: usize, holds: &[usize], wanted: &mut Option<Wanted>) {
    ui.menu_button(tr("Delete several layers"), |ui| {
        let pick = |f: &dyn Fn(usize) -> bool| (0..count).filter(|i| f(*i)).collect::<Vec<usize>>();
        let (empty, hidden, seen) =
            (pick(&|i| holds[i] == 0), pick(&|i| !work.doc.layers[i].visible), pick(&|i| work.doc.layers[i].visible));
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
fn do_wanted_of_layer(work: &mut Work, wanted: Option<Wanted>) {
    match wanted {
        Some(Wanted::Move(from, to)) => move_layer(work, from, to),
        Some(Wanted::Duplicate(i)) => duplicate_layer(work, i),
        Some(Wanted::Choose(i)) => {
            work.selection.shapes =
                work.doc.vectors.iter().filter(|v| v.layer == i && work.doc.sight().can_pick(v)).map(|v| v.id()).collect();
            work.selection.handles_on = None;
        }
        Some(Wanted::Remove(i)) => remove_layer(work, i),
        Some(Wanted::Delete(which)) => delete_layers(work, &which),
        None => {}
    }
}

/// One layer's line in the list, which holds `shapes` shapes.
fn layer_row(work: &mut Work, ui: &mut Ui, i: usize, shapes: usize, wanted: &mut Option<Wanted>) {
    let count = work.doc.layers.len();
    let row = ui
        .horizontal(|ui| {
            let grip = crate::ui::model::complist::dots(ui, &tf!("Move layer {}", i + 1));
            grip.dnd_set_drag_payload(LayerDrag(i));
            let mut whole = grip.on_hover_cursor(egui::CursorIcon::Grab);
            let on = work.doc.layers[i].visible;
            let tip = tf!("Show or hide {}", work.doc.layers[i].name);
            let eye = icon_button(ui, if on { Icon::Eye } else { Icon::EyeOff }, &tip, true, false);
            if eye.clicked() {
                work.doc.layers[i].visible = !on;
            }
            whole |= eye;
            ui.color_edit_button_srgb(&mut work.doc.layers[i].color).on_hover_text(tr("Line colour"));
            let lock = layer_lock_button(work, ui, i);
            whole |= lock;
            whole |= ui.radio_value(&mut work.doc.active_layer, i, "").on_hover_text(tr("Draw on this layer"));
            // All the room left in the row, keeping some for the delete button. A longer name shows when pointed at.
            let room = (ui.available_width() - if count > 1 { 40.0 } else { 8.0 }).max(34.0);
            let name = work.doc.layers[i].name.clone();
            whole |= ui.add(TextEdit::singleline(&mut work.doc.layers[i].name).desired_width(room)).on_hover_text(name);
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
fn layer_lock_button(work: &mut Work, ui: &mut Ui, i: usize) -> egui::Response {
    let locked = work.doc.layers[i].locked;
    let tip = tf!("Lock {}", work.doc.layers[i].name);
    let lock = icon_button(ui, if locked { Icon::Locked } else { Icon::Unlocked }, &tip, true, locked);
    if lock.clicked() {
        work.doc.layers[i].locked = !locked;
        if !locked {
            let in_layer: Vec<u64> = work.doc.vectors.iter().filter(|v| v.layer == i).map(|v| v.id()).collect();
            work.selection.shapes.retain(|s| !in_layer.contains(s));
        }
    }
    lock
}

/// Moves layer `from` to place `to` in the list.
fn move_layer(work: &mut Work, from: usize, to: usize) {
    let count = work.doc.layers.len();
    if from >= count || to >= count || from == to {
        return;
    }
    work.checkpoint();
    work.doc.move_layer(from, to);
    work.dirty = true;
}

/// Takes layer `gone` out of the list; its shapes go to the first one left.
fn remove_layer(work: &mut Work, gone: usize) {
    let count = work.doc.layers.len();
    if count < 2 || gone >= count {
        return;
    }
    work.checkpoint();
    work.doc.remove_layer(gone);
    work.dirty = true;
}

/// Deletes the layers of `which` and the shapes on them. One layer is always left, empty.
fn delete_layers(work: &mut Work, which: &[usize]) {
    work.checkpoint();
    let (layers, shapes) = work.doc.delete_layers(which);
    work.dirty = true;
    let left: std::collections::HashSet<u64> = work.doc.vectors.iter().map(|v| v.id()).collect();
    work.selection.shapes.retain(|id| left.contains(id));
    let layers = tn!(layers, "{layers} layer", "{layers} layers");
    let shapes = tn!(shapes, "{shapes} shape", "{shapes} shapes");
    work.notices.status = tf!("Deleted: {layers}, {shapes}");
}

/// Copies a layer with all its shapes just below it in the list; the copies are selected and the
/// copy is the layer drawn on.
fn duplicate_layer(work: &mut Work, i: usize) {
    let Some(name) = work.doc.layers.get(i).map(|l| tf!("{} copy", l.name)) else { return };
    work.checkpoint();
    let copies = work.doc.duplicate_layer(i, name);
    work.dirty = true;
    let sight = work.doc.sight();
    work.selection.shapes = work.doc.vectors.iter().filter(|v| copies.contains(&v.id()) && sight.can_pick(v)).map(|v| v.id()).collect();
    work.selection.handles_on = None;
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
