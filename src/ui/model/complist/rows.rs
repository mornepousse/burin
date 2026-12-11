//! The rows of the component list: one per component, one per level.

use super::dots;
use super::types::{CompDrag, LevelWish, Wanted};
use crate::i18n::tr;
use crate::model3d::levels::ModelLevel;
use crate::model3d::relief::Combine;
use crate::ui::app::App;
use crate::ui::icons::{self, Icon};
use crate::ui::menus::pictured_row;
use crate::ui::{icon_caps, pictured_pills, theme, Pic};
use egui::{vec2, Sense, Stroke, TextEdit, Ui};

impl App {
    /// One component's line in the list, on level `k`.
    pub(super) fn component_row(&mut self, ui: &mut Ui, i: usize, k: usize, wanted: &mut Option<Wanted>) {
        // What's on the other face only is listed there.
        if !self.work.doc.side().has_component(&self.work.doc.components[i]) {
            return;
        }
        let chosen = self.work.selection.component == Some(i);
        let from_file = self.work.doc.components[i].file.is_some() && !crate::platform::WEB;
        let (two, here) = (self.work.doc.job.two_sided, self.work.doc.components[i].face.is_some());
        let row = ui
            .horizontal(|ui| {
                if !self.work.doc.levels.is_empty() {
                    ui.add_space(10.0);
                }
                let grip = dots(ui, &tf!("Move {}", self.work.doc.components[i].name));
                grip.dnd_set_drag_payload(CompDrag(i));
                let mut whole = grip.on_hover_cursor(egui::CursorIcon::Grab);
                let c = &mut self.work.doc.components[i];
                ui.checkbox(&mut c.visible, "");
                let name = ui.selectable_label(chosen, c.name.as_str());
                if name.clicked() {
                    self.work.selection.component = Some(i);
                }
                whole |= name;
                whole.context_menu(|ui| Self::component_menu(ui, i, from_file, (two, here), wanted));
            })
            .response;
        self.component_dropped_on_row(ui, &row, i, k, wanted);
    }

    /// What a right click on component `i` offers. `faces` says whether the job has two faces, and
    /// whether the component is on this one only.
    fn component_menu(ui: &mut Ui, i: usize, from_file: bool, faces: (bool, bool), wanted: &mut Option<Wanted>) {
        let (two, here) = faces;
        for (icon, label, wish) in [
            (Icon::Edit, tr("Change its shape..."), Wanted::Edit(i)),
            (Icon::Duplicate, tr("Copy shape"), Wanted::Copy(i)),
            (Icon::Dome, tr("Bake its shape and heights into it"), Wanted::Bake(i)),
            (Icon::ZeroPlane, tr("Replace what's below a height..."), Wanted::Below(i)),
            (Icon::Select, tr("Draw its outline"), Wanted::Outline(i)),
            (Icon::Trash, tr("Delete shape"), Wanted::Delete(i)),
        ] {
            if pictured_row(ui, icon, label, String::new(), true) {
                *wanted = Some(wish);
            }
        }
        if from_file && pictured_row(ui, Icon::Recalc, tr("Read its file again"), String::new(), true) {
            *wanted = Some(Wanted::Reread(i));
        }
        if two {
            ui.separator();
            if pictured_row(ui, Icon::SideBottom, tr("Copy to the other face"), String::new(), true) {
                *wanted = Some(Wanted::OtherFace(i));
            }
            let label = if here { tr("Put on both faces") } else { tr("Keep on this face only") };
            if pictured_row(ui, Icon::SideTop, label, String::new(), true) {
                *wanted = Some(Wanted::Face(i, !here));
            }
        }
    }

    /// A component dragged over the row of component `i` on level `k`: the line that shows where
    /// it would go, and the move when it is let go.
    fn component_dropped_on_row(&self, ui: &Ui, row: &egui::Response, i: usize, k: usize, wanted: &mut Option<Wanted>) {
        let below = ui.input(|inp| inp.pointer.interact_pos()).is_some_and(|p| p.y > row.rect.center().y);
        if row.dnd_hover_payload::<CompDrag>().is_some() {
            let y = if below { row.rect.bottom() } else { row.rect.top() };
            ui.painter().line_segment([egui::pos2(row.rect.left(), y), egui::pos2(row.rect.right(), y)], Stroke::new(2.0, theme::ACCENT));
        }
        if let Some(d) = row.dnd_release_payload::<CompDrag>() {
            let level = self.work.doc.levels.get(k).map_or(0, |l| l.id);
            *wanted = Some(Wanted::Move(d.0, Some(i + usize::from(below)), level, ui.input(|i| i.modifiers.command)));
        }
    }

    /// A level's line in the list, above its components.
    pub(super) fn level_row(&mut self, ui: &mut Ui, k: usize, wanted: &mut Option<Wanted>) {
        let count = self.work.doc.levels.len();
        let closed = self.chosen_clip().is_some();
        let level = self.work.doc.levels[k].clone();
        let mut wish = None;
        let row = ui
            .horizontal(|ui| {
                let mut shown = level.visible;
                if ui.checkbox(&mut shown, "").on_hover_text(tf!("Show or hide {}", level.name)).changed() {
                    wish = Some(LevelWish::Show(shown));
                }
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                icons::paint(ui.painter(), r, Icon::Layer, true);
                let name = ui
                    .selectable_label(self.work.doc.active_level == level.id, egui::RichText::new(&level.name).strong())
                    .on_hover_text(tr("New components go on the level chosen."));
                if name.clicked() {
                    self.work.doc.active_level = level.id;
                }
                if level.clip.is_some() {
                    let (r, clip) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                    icons::paint(ui.painter(), r, Icon::Trim, true);
                    clip.on_hover_text(tr("Clipped to the inside of some shapes."));
                }
                name.context_menu(|ui| Self::level_row_menu(ui, &level, (k, count), closed, &mut wish));
            })
            .response;
        if row.dnd_hover_payload::<CompDrag>().is_some() {
            ui.painter().rect_stroke(row.rect, 4.0, Stroke::new(2.0, theme::ACCENT), egui::StrokeKind::Inside);
        }
        if let Some(d) = row.dnd_release_payload::<CompDrag>() {
            *wanted = Some(Wanted::Move(d.0, None, level.id, ui.input(|i| i.modifiers.command)));
        }
        if let Some(wish) = wish {
            *wanted = Some(Wanted::Level(k, wish));
        }
    }

    /// What a right click on a level offers: its name, how it joins the levels above, and what can
    /// be done with it. `place` is its place in the list and how many levels there are; `closed`
    /// says that closed shapes are selected to clip it to.
    fn level_row_menu(ui: &mut Ui, level: &ModelLevel, place: (usize, usize), closed: bool, wish: &mut Option<LevelWish>) {
        let (k, count) = place;
        let mut called = level.name.clone();
        ui.add(TextEdit::singleline(&mut called).desired_width(220.0));
        if called != level.name {
            *wish = Some(LevelWish::Rename(called));
        }
        icon_caps(ui, Icon::Layer, tr("Over the levels above it in the list"));
        let ways = [Combine::Add, Combine::Subtract, Combine::Merge, Combine::Low];
        let choices = [
            (Some(Pic::CombineAdd), tr("Add")),
            (Some(Pic::CombineSubtract), tr("Subtract")),
            (Some(Pic::CombineHighest), tr("Keep highest")),
            (Some(Pic::CombineLowest), tr("Keep lowest")),
        ];
        if let Some(at) = pictured_pills(ui, &choices, ways.iter().position(|w| *w == level.combine).unwrap_or(0)) {
            *wish = Some(LevelWish::Combine(ways[at]));
        }
        ui.separator();
        for (icon, label, able, what) in [
            (Icon::Trim, tr("Clip it to the selected shapes"), closed, LevelWish::Clip),
            (Icon::Recalc, tr("Clip it again, the shapes having changed"), level.clip.is_some(), LevelWish::ClipAgain),
            (Icon::ReleasePiece, tr("Stop clipping it"), level.clip.is_some(), LevelWish::Unclip),
            (Icon::Up, tr("Move it up"), k > 0, LevelWish::Up),
            (Icon::Down, tr("Move it down"), k + 1 < count, LevelWish::Down),
            (Icon::Delete, tr("Delete the level, keeping its components"), true, LevelWish::Remove),
            (Icon::Trash, tr("Delete the level and its components"), count > 1, LevelWish::Delete),
        ] {
            if pictured_row(ui, icon, label, String::new(), able) {
                *wish = Some(what);
            }
        }
    }
}
