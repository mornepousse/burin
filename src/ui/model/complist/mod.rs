//! The list of the 3D model's components, on their levels, and what can be done with them.

use crate::i18n::tr;
use crate::model3d::levels;
use crate::ui::app::{App, Model3d, Work};
use crate::ui::icons::Icon;
use crate::ui::model::modeltools::{bake_component, boundary_around_component};
use crate::ui::model::relief_import::read_model_again;
use crate::ui::panels::note;
use crate::ui::{bold, icon_button, theme, worded_button};
use egui::{vec2, Sense, Ui};
use rows::{component_row, level_row};
use types::Wanted;

mod level_changes;
mod moving;
mod rows;
mod types;

pub(crate) use level_changes::add_level;

impl Model3d {
    fn model_changed(&mut self, work: &mut Work) {
        work.model_dirty = true;
        self.carve.sim = None;
        work.dirty = true;
    }

    /// The top of the list: showing or hiding everything, and moving the chosen component.
    fn component_list_head(&mut self, work: &mut Work, ui: &mut Ui) {
        let comp = work.selection.component.is_some();
        ui.horizontal(|ui| {
            let mut all = !work.doc.components.is_empty() && work.doc.components.iter().all(|c| c.visible);
            if ui.checkbox(&mut all, "").on_hover_text(tr("Show or hide all components")).changed() {
                for c in &mut work.doc.components {
                    c.visible = all;
                }
                self.model_changed(work);
            }
            bold(ui, tr("Components"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, Icon::Down, tr("Move component down"), comp, false).clicked() {
                    self.move_component(work, 1);
                }
                if icon_button(ui, Icon::Up, tr("Move component up"), comp, false).clicked() {
                    self.move_component(work, -1);
                }
            });
        });
    }
}

impl App {
    /// The list of the components, under the modelling tools.
    pub(crate) fn component_list(&mut self, ui: &mut Ui) {
        self.model3d.component_list_head(&mut self.work, ui);
        ui.separator();
        if self.work.doc.components.is_empty() {
            note(ui, tr("Draw a closed shape, select it, then use the first tool above to make it 3D."));
        }
        let mut wanted = None;
        let before: Vec<bool> = self.work.doc.components.iter().map(|c| c.visible).collect();
        component_rows(&mut self.work, ui, before.len(), &mut wanted);
        if before.iter().zip(&self.work.doc.components).any(|(was, c)| *was != c.visible) {
            self.model3d.model_changed(&mut self.work);
        }
        ui.add_space(4.0);
        if worded_button(ui, true, Icon::Layer, tr("Add a level")).clicked() {
            add_level(&mut self.work);
        }
        if !self.work.doc.levels.is_empty() {
            note(ui, tr("Drag a component by its dots to another place or level; with Ctrl held, a copy goes there. A right click on a level or a component shows what can be done with it."));
        }
        self.do_wanted_of_component(wanted);
    }

    /// Does what a click in the list asked for.
    fn do_wanted_of_component(&mut self, wanted: Option<Wanted>) {
        match wanted {
            Some(Wanted::Move(i, before, level, copy)) => self.model3d.put_component(&mut self.work, i, before, level, copy),
            Some(Wanted::Edit(i)) => {
                self.work.selection.component = Some(i);
                self.open_shape_form(Some(i));
            }
            Some(Wanted::Copy(i)) => self.model3d.copy_component(&mut self.work, i),
            Some(Wanted::OtherFace(i)) => self.copy_component_to_other_face(i),
            Some(Wanted::Face(i, only)) => self.put_component_on_face(i, only),
            Some(Wanted::Reread(i)) => read_model_again(&mut self.work, i),
            Some(Wanted::Below(i)) => {
                self.work.selection.component = Some(i);
                self.model3d.open_replace_below(&mut self.work, &mut self.layout);
            }
            Some(Wanted::Bake(i)) => {
                self.work.selection.component = Some(i);
                bake_component(&mut self.work);
            }
            Some(Wanted::Outline(i)) => {
                self.work.selection.component = Some(i);
                boundary_around_component(&mut self.work);
            }
            Some(Wanted::Delete(i)) => {
                self.work.selection.component = Some(i);
                self.delete_component();
            }
            Some(Wanted::Level(k, wish)) => self.model3d.change_level(&mut self.work, k, wish),
            None => {}
        }
    }
}

/// Every row: the components alone, or each level followed by those of the first `count`
/// components that are on it.
fn component_rows(work: &mut Work, ui: &mut Ui, count: usize, wanted: &mut Option<Wanted>) {
    if work.doc.levels.is_empty() {
        for i in 0..work.doc.components.len() {
            component_row(work, ui, i, 0, wanted);
        }
    }
    for k in 0..work.doc.levels.len() {
        level_row(work, ui, k, wanted);
        let on_it: Vec<usize> = (0..count).filter(|i| levels::level_of(&work.doc.components[*i], &work.doc.levels) == k).collect();
        for i in on_it {
            component_row(work, ui, i, k, wanted);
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
