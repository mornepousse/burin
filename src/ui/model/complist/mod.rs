//! The list of the 3D model's components, on their levels, and what can be done with them.

use crate::i18n::tr;
use crate::model3d::levels;
use crate::ui::app::App;
use crate::ui::icons::Icon;
use crate::ui::panels::note;
use crate::ui::{bold, icon_button, theme, worded_button};
use egui::{vec2, Sense, Ui};
use types::Wanted;

mod level_changes;
mod moving;
mod rows;
mod types;

impl App {
    fn model_changed(&mut self) {
        self.work.model_dirty = true;
        self.model3d.carve.sim = None;
        self.work.dirty = true;
    }

    /// The list of the components, under the modelling tools.
    pub(crate) fn component_list(&mut self, ui: &mut Ui) {
        self.component_list_head(ui);
        ui.separator();
        if self.work.doc.components.is_empty() {
            note(ui, tr("Draw a closed shape, select it, then use the first tool above to make it 3D."));
        }
        let mut wanted = None;
        let before: Vec<bool> = self.work.doc.components.iter().map(|c| c.visible).collect();
        self.component_rows(ui, before.len(), &mut wanted);
        if before.iter().zip(&self.work.doc.components).any(|(was, c)| *was != c.visible) {
            self.model_changed();
        }
        ui.add_space(4.0);
        if worded_button(ui, true, Icon::Layer, tr("Add a level")).clicked() {
            self.add_level();
        }
        if !self.work.doc.levels.is_empty() {
            note(ui, tr("Drag a component by its dots to another place or level; with Ctrl held, a copy goes there. A right click on a level or a component shows what can be done with it."));
        }
        self.do_wanted_of_component(wanted);
    }

    /// The top of the list: showing or hiding everything, and moving the chosen component.
    fn component_list_head(&mut self, ui: &mut Ui) {
        let comp = self.work.selection.component.is_some();
        ui.horizontal(|ui| {
            let mut all = !self.work.doc.components.is_empty() && self.work.doc.components.iter().all(|c| c.visible);
            if ui.checkbox(&mut all, "").on_hover_text(tr("Show or hide all components")).changed() {
                for c in &mut self.work.doc.components {
                    c.visible = all;
                }
                self.model_changed();
            }
            bold(ui, tr("Components"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, Icon::Down, tr("Move component down"), comp, false).clicked() {
                    self.move_component(1);
                }
                if icon_button(ui, Icon::Up, tr("Move component up"), comp, false).clicked() {
                    self.move_component(-1);
                }
            });
        });
    }

    /// Every row: the components alone, or each level followed by those of the first `count`
    /// components that are on it.
    fn component_rows(&mut self, ui: &mut Ui, count: usize, wanted: &mut Option<Wanted>) {
        if self.work.doc.levels.is_empty() {
            for i in 0..self.work.doc.components.len() {
                self.component_row(ui, i, 0, wanted);
            }
        }
        for k in 0..self.work.doc.levels.len() {
            self.level_row(ui, k, wanted);
            let on_it: Vec<usize> =
                (0..count).filter(|i| levels::level_of(&self.work.doc.components[*i], &self.work.doc.levels) == k).collect();
            for i in on_it {
                self.component_row(ui, i, k, wanted);
            }
        }
    }

    /// Does what a click in the list asked for.
    fn do_wanted_of_component(&mut self, wanted: Option<Wanted>) {
        match wanted {
            Some(Wanted::Move(i, before, level, copy)) => self.put_component(i, before, level, copy),
            Some(Wanted::Edit(i)) => {
                self.work.selection.component = Some(i);
                self.open_shape_form(Some(i));
            }
            Some(Wanted::Copy(i)) => self.copy_component(i),
            Some(Wanted::OtherFace(i)) => self.copy_component_to_other_face(i),
            Some(Wanted::Face(i, only)) => self.put_component_on_face(i, only),
            Some(Wanted::Reread(i)) => self.read_model_again(i),
            Some(Wanted::Below(i)) => {
                self.work.selection.component = Some(i);
                self.open_replace_below();
            }
            Some(Wanted::Bake(i)) => {
                self.work.selection.component = Some(i);
                self.bake_component();
            }
            Some(Wanted::Outline(i)) => {
                self.work.selection.component = Some(i);
                self.boundary_around_component();
            }
            Some(Wanted::Delete(i)) => {
                self.work.selection.component = Some(i);
                self.delete_component();
            }
            Some(Wanted::Level(k, wish)) => self.change_level(k, wish),
            None => {}
        }
    }
}

/// Six dots to drag a line of a list by.
pub(crate) fn dots(ui: &mut Ui, tip: &str) -> egui::Response {
    let (r, grip) = ui.allocate_exact_size(vec2(12.0, 24.0), Sense::click_and_drag());
    let colour = if grip.hovered() || grip.dragged() { theme::TEXT() } else { theme::MUTED() };
    for (x, y) in [(-2.5, -5.0), (2.5, -5.0), (-2.5, 0.0), (2.5, 0.0), (-2.5, 5.0), (2.5, 5.0)] {
        ui.painter().circle_filled(r.center() + vec2(x, y), 1.3, colour);
    }
    grip.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    grip
}
