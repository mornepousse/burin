//! The list of the 3D model's components, on their levels, and what can be done with them.

use crate::i18n::tr;
use crate::model3d::levels::{self, Clip, ModelLevel};
use crate::model3d::relief::{Combine, Grid};
use crate::ui::app::{App, Doc};
use crate::ui::icons::{self, Icon};
use crate::ui::menus::pictured_row;
use crate::ui::panels::note;
use crate::ui::theme;
use crate::ui::{bold, icon_button, icon_caps, pictured_pills, worded_button, Pic};
use egui::{vec2, Sense, Stroke, TextEdit, Ui};

/// A component of the list being dragged: which one.
struct CompDrag(usize);

/// What to do once the list is drawn.
enum Wanted {
    /// Component, the one it goes before (or the end), its level; a copy of it rather than itself.
    Move(usize, Option<usize>, u64, bool),
    Edit(usize),
    Copy(usize),
    Below(usize),
    /// Its file read again.
    Reread(usize),
    /// Copied to the other face of a two-sided job.
    OtherFace(usize),
    /// On the face worked on only, or on both.
    Face(usize, bool),
    Bake(usize),
    Outline(usize),
    Delete(usize),
    Level(usize, LevelWish),
}

enum LevelWish {
    Combine(Combine),
    Clip,
    ClipAgain,
    Unclip,
    Up,
    Down,
    /// Its components go to the level beside it.
    Remove,
    Delete,
    Rename(String),
    Show(bool),
}

impl Doc {
    /// The model's heights, as everything in it makes them; none without anything shown.
    pub(crate) fn model_heights(&self, points: usize) -> Option<Grid> {
        self.model_heights_on(self.active_face, points)
    }

    /// Whether a component is part of the model: shown, on a level that's shown.
    pub(crate) fn is_in_model(&self, c: &crate::model3d::relief::Component) -> bool {
        levels::is_shown(c, &self.levels) && self.component_on_side(c)
    }

    /// Components just made go on the level in use.
    pub(crate) fn put_on_levels(&mut self) {
        if self.levels.is_empty() {
            return;
        }
        let at = if self.levels.iter().any(|l| l.id == self.active_level) { self.active_level } else { self.levels[0].id };
        self.active_level = at;
        for c in self.components.iter_mut().filter(|c| c.level.is_none()) {
            c.level = Some(at);
        }
    }
}

impl App {
    fn model_changed(&mut self) {
        self.model_dirty = true;
        self.carve.sim = None;
        self.dirty = true;
    }

    /// The list of the components, under the modelling tools.
    pub(crate) fn component_list(&mut self, ui: &mut Ui) {
        let comp = self.selected_comp.is_some();
        ui.horizontal(|ui| {
            let mut all = !self.doc.components.is_empty() && self.doc.components.iter().all(|c| c.visible);
            if ui.checkbox(&mut all, "").on_hover_text(tr("Show or hide all components")).changed() {
                for c in &mut self.doc.components {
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
        ui.separator();
        if self.doc.components.is_empty() {
            note(ui, tr("Draw a closed shape, select it, then use the first tool above to make it 3D."));
        }
        let mut wanted = None;
        let before: Vec<bool> = self.doc.components.iter().map(|c| c.visible).collect();
        if self.doc.levels.is_empty() {
            for i in 0..self.doc.components.len() {
                self.component_row(ui, i, 0, &mut wanted);
            }
        }
        for k in 0..self.doc.levels.len() {
            self.level_row(ui, k, &mut wanted);
            let on_it: Vec<usize> =
                (0..before.len()).filter(|i| levels::level_of(&self.doc.components[*i], &self.doc.levels) == k).collect();
            for i in on_it {
                self.component_row(ui, i, k, &mut wanted);
            }
        }
        if before.iter().zip(&self.doc.components).any(|(was, c)| *was != c.visible) {
            self.model_changed();
        }
        ui.add_space(4.0);
        if worded_button(ui, true, Icon::Layer, tr("Add a level")).clicked() {
            self.add_level();
        }
        if !self.doc.levels.is_empty() {
            note(ui, tr("Drag a component by its dots to another place or level; with Ctrl held, a copy goes there. A right click on a level or a component shows what can be done with it."));
        }
        match wanted {
            Some(Wanted::Move(i, before, level, copy)) => self.put_component(i, before, level, copy),
            Some(Wanted::Edit(i)) => {
                self.selected_comp = Some(i);
                self.open_shape_form(Some(i));
            }
            Some(Wanted::Copy(i)) => self.copy_component(i),
            Some(Wanted::OtherFace(i)) => self.copy_component_to_other_face(i),
            Some(Wanted::Face(i, only)) => self.put_component_on_face(i, only),
            Some(Wanted::Reread(i)) => self.read_model_again(i),
            Some(Wanted::Below(i)) => {
                self.selected_comp = Some(i);
                self.open_replace_below();
            }
            Some(Wanted::Bake(i)) => {
                self.selected_comp = Some(i);
                self.bake_component();
            }
            Some(Wanted::Outline(i)) => {
                self.selected_comp = Some(i);
                self.boundary_around_component();
            }
            Some(Wanted::Delete(i)) => {
                self.selected_comp = Some(i);
                self.delete_component();
            }
            Some(Wanted::Level(k, wish)) => self.change_level(k, wish),
            None => {}
        }
    }

    /// One component's line in the list, on level `k`.
    fn component_row(&mut self, ui: &mut Ui, i: usize, k: usize, wanted: &mut Option<Wanted>) {
        // What's on the other face only is listed there.
        if !self.doc.component_on_side(&self.doc.components[i]) {
            return;
        }
        let chosen = self.selected_comp == Some(i);
        let from_file = self.doc.components[i].file.is_some() && !crate::platform::WEB;
        let (two, here) = (self.doc.job.two_sided, self.doc.components[i].face.is_some());
        let row = ui
            .horizontal(|ui| {
                if !self.doc.levels.is_empty() {
                    ui.add_space(10.0);
                }
                let grip = dots(ui, &tf!("Move {}", self.doc.components[i].name));
                grip.dnd_set_drag_payload(CompDrag(i));
                let mut whole = grip.on_hover_cursor(egui::CursorIcon::Grab);
                let c = &mut self.doc.components[i];
                ui.checkbox(&mut c.visible, "");
                let name = ui.selectable_label(chosen, c.name.as_str());
                if name.clicked() {
                    self.selected_comp = Some(i);
                }
                whole |= name;
                whole.context_menu(|ui| {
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
                });
            })
            .response;
        let below = ui.input(|inp| inp.pointer.interact_pos()).is_some_and(|p| p.y > row.rect.center().y);
        if row.dnd_hover_payload::<CompDrag>().is_some() {
            let y = if below { row.rect.bottom() } else { row.rect.top() };
            ui.painter().line_segment([egui::pos2(row.rect.left(), y), egui::pos2(row.rect.right(), y)], Stroke::new(2.0, theme::ACCENT));
        }
        if let Some(d) = row.dnd_release_payload::<CompDrag>() {
            let level = self.doc.levels.get(k).map_or(0, |l| l.id);
            *wanted = Some(Wanted::Move(d.0, Some(i + usize::from(below)), level, ui.input(|i| i.modifiers.command)));
        }
    }

    /// A level's line in the list, above its components.
    fn level_row(&mut self, ui: &mut Ui, k: usize, wanted: &mut Option<Wanted>) {
        let count = self.doc.levels.len();
        let closed = self.chosen_clip().is_some();
        let level = self.doc.levels[k].clone();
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
                    .selectable_label(self.doc.active_level == level.id, egui::RichText::new(&level.name).strong())
                    .on_hover_text(tr("New components go on the level chosen."));
                if name.clicked() {
                    self.doc.active_level = level.id;
                }
                if level.clip.is_some() {
                    let (r, clip) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                    icons::paint(ui.painter(), r, Icon::Trim, true);
                    clip.on_hover_text(tr("Clipped to the inside of some shapes."));
                }
                name.context_menu(|ui| {
                    let mut called = level.name.clone();
                    ui.add(TextEdit::singleline(&mut called).desired_width(220.0));
                    if called != level.name {
                        wish = Some(LevelWish::Rename(called));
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
                        wish = Some(LevelWish::Combine(ways[at]));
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
                            wish = Some(what);
                        }
                    }
                });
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

    /// The level in use and the others, in the view's bar.
    pub(crate) fn level_menu(&mut self, ui: &mut Ui) {
        let name = |l: &ModelLevel| l.name.clone();
        let now = self.doc.levels.iter().find(|l| l.id == self.doc.active_level).map(name).unwrap_or_default();
        let mut add = false;
        let mut shown = None;
        egui::ComboBox::from_id_salt("model-level")
            .selected_text(now)
            .truncate()
            .width(78.0)
            .show_ui(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                for (k, l) in self.doc.levels.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let eye = if l.visible { Icon::Eye } else { Icon::EyeOff };
                        if icon_button(ui, eye, &tf!("Show or hide {}", l.name), true, false).clicked() {
                            shown = Some((k, !l.visible));
                        }
                        ui.selectable_value(&mut self.doc.active_level, l.id, l.name.as_str());
                    });
                }
                add = pictured_row(ui, Icon::Layer, tr("Add a level"), String::new(), true);
            })
            .response
            .on_hover_text(tr("The level new components go on"));
        if let Some((k, on)) = shown {
            self.change_level(k, LevelWish::Show(on));
        }
        if add {
            self.add_level();
        }
    }

    /// A new level over the others, where what's made next goes.
    pub(crate) fn add_level(&mut self) {
        self.checkpoint();
        if self.doc.levels.is_empty() {
            self.doc.levels.push(ModelLevel::new(0, tf!("Level {}", 1)));
            for c in &mut self.doc.components {
                c.level = Some(0);
            }
        }
        let id = self.doc.levels.iter().map(|l| l.id + 1).max().unwrap_or(0);
        let mut n = self.doc.levels.len() + 1;
        while self.doc.levels.iter().any(|l| l.name == tf!("Level {}", n)) {
            n += 1;
        }
        self.doc.levels.push(ModelLevel::new(id, tf!("Level {}", n)));
        self.doc.active_level = id;
        self.dirty = true;
    }

    /// The closed shapes selected, to clip a level by.
    fn chosen_clip(&self) -> Option<Clip> {
        let paths: Vec<_> = self.chosen_vectors().flat_map(|v| v.paths.iter().cloned()).filter(|p| p.closed).collect();
        (!paths.is_empty()).then(|| Clip { shapes: self.chosen_vectors().map(|v| v.id).collect(), paths })
    }

    fn change_level(&mut self, k: usize, wish: LevelWish) {
        // Its name is typed letter by letter, and showing it isn't a change to undo.
        match &wish {
            LevelWish::Rename(name) => {
                self.doc.levels[k].name = name.clone();
                self.dirty = true;
                return;
            }
            LevelWish::Show(on) => {
                self.doc.levels[k].visible = *on;
                self.model_changed();
                return;
            }
            _ => {}
        }
        let clip = self.chosen_clip();
        self.checkpoint();
        self.doc.put_on_levels();
        let id = self.doc.levels[k].id;
        match wish {
            LevelWish::Combine(how) => self.doc.levels[k].combine = how,
            LevelWish::Clip => {
                if clip.is_some() {
                    self.doc.levels[k].clip = clip;
                    self.status = tr("The level is clipped to the inside of the shapes.").into();
                }
            }
            LevelWish::ClipAgain => {
                let Some(old) = self.doc.levels[k].clip.clone() else { return };
                let paths: Vec<_> = self
                    .doc
                    .vectors
                    .iter()
                    .filter(|v| old.shapes.contains(&v.id))
                    .flat_map(|v| v.paths.iter().cloned())
                    .filter(|p| p.closed)
                    .collect();
                if paths.is_empty() {
                    self.status = tr("The shapes it was clipped to are gone: select others, and clip it to those.").into();
                } else {
                    self.doc.levels[k].clip = Some(Clip { paths, ..old });
                }
            }
            LevelWish::Unclip => self.doc.levels[k].clip = None,
            LevelWish::Up => self.doc.levels.swap(k, k - 1),
            LevelWish::Down => self.doc.levels.swap(k, k + 1),
            LevelWish::Remove => {
                self.doc.levels.remove(k);
                let to = self.doc.levels.get(k.saturating_sub(1)).map(|l| l.id);
                for c in self.doc.components.iter_mut().filter(|c| c.level == Some(id)) {
                    c.level = to;
                }
            }
            LevelWish::Delete => {
                self.doc.levels.remove(k);
                self.doc.components.retain(|c| c.level != Some(id));
                self.selected_comp = None;
            }
            LevelWish::Rename(_) | LevelWish::Show(_) => {}
        }
        if !self.doc.levels.iter().any(|l| l.id == self.doc.active_level) {
            self.doc.active_level = self.doc.levels.first().map_or(0, |l| l.id);
        }
        self.model_changed();
    }

    /// Puts component `i`, or a copy of it, on a level, before another component or last.
    fn put_component(&mut self, i: usize, before: Option<usize>, level: u64, copy: bool) {
        let Some(mut c) = self.doc.components.get(i).cloned() else { return };
        self.checkpoint();
        c.level = (!self.doc.levels.is_empty()).then_some(level);
        let mut to = before.unwrap_or(self.doc.components.len());
        if copy {
            c.name += tr(" copy");
        } else {
            self.doc.components.remove(i);
            to -= usize::from(to > i);
        }
        let to = to.min(self.doc.components.len());
        self.doc.components.insert(to, c);
        self.selected_comp = Some(to);
        self.model_changed();
    }

    /// A copy of component `i`, just after it.
    pub(crate) fn copy_component(&mut self, i: usize) {
        let Some(c) = self.doc.components.get(i) else { return };
        let level = c.level.unwrap_or(0);
        self.put_component(i, Some(i + 1), level, true);
    }

    /// Moves the chosen component up or down, among those of its level.
    fn move_component(&mut self, by: i32) {
        let Some(i) = self.selected_comp.filter(|i| *i < self.doc.components.len()) else { return };
        let level = |i: usize| levels::level_of(&self.doc.components[i], &self.doc.levels);
        let beside = |j: &usize| level(*j) == level(i);
        let found = if by < 0 { (0..i).rev().find(beside) } else { (i + 1..self.doc.components.len()).find(beside) };
        let Some(j) = found else { return };
        self.checkpoint();
        self.doc.components.swap(i, j);
        self.selected_comp = Some(j);
        self.model_changed();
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
