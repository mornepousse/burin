//! The levels of the component list: their menu, adding one and changing one.

use super::types::LevelWish;
use crate::i18n::tr;
use crate::model3d::levels::{Clip, ModelLevel};
use crate::ui::app::App;
use crate::ui::icon_button;
use crate::ui::icons::Icon;
use crate::ui::menus::pictured_row;
use egui::Ui;

impl App {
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
    pub(super) fn chosen_clip(&self) -> Option<Clip> {
        let paths: Vec<_> = self.chosen_vectors().flat_map(|v| v.paths.iter().cloned()).filter(|p| p.closed).collect();
        (!paths.is_empty()).then(|| Clip { shapes: self.chosen_vectors().map(|v| v.id).collect(), paths })
    }

    pub(super) fn change_level(&mut self, k: usize, wish: LevelWish) {
        // Its name is typed letter by letter, and showing it isn't a change to undo.
        if self.rename_or_show_level(k, &wish) {
            return;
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
                if !self.clip_level_again(k) {
                    return;
                }
            }
            LevelWish::Unclip => self.doc.levels[k].clip = None,
            LevelWish::Up => self.doc.levels.swap(k, k - 1),
            LevelWish::Down => self.doc.levels.swap(k, k + 1),
            LevelWish::Remove => self.remove_level_keeping_components(k, id),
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

    /// Gives level `k` its new name, or shows or hides it. True when `wish` was one of these two.
    fn rename_or_show_level(&mut self, k: usize, wish: &LevelWish) -> bool {
        match wish {
            LevelWish::Rename(name) => {
                self.doc.levels[k].name = name.clone();
                self.dirty = true;
                true
            }
            LevelWish::Show(on) => {
                self.doc.levels[k].visible = *on;
                self.model_changed();
                true
            }
            _ => false,
        }
    }

    /// Clips level `k` to its shapes as they are now. False when it wasn't clipped at all.
    fn clip_level_again(&mut self, k: usize) -> bool {
        let Some(old) = self.doc.levels[k].clip.clone() else { return false };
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
        true
    }

    /// Takes level `k`, whose number is `id`, out of the list; its components go to the level before it.
    fn remove_level_keeping_components(&mut self, k: usize, id: u64) {
        self.doc.levels.remove(k);
        let to = self.doc.levels.get(k.saturating_sub(1)).map(|l| l.id);
        for c in self.doc.components.iter_mut().filter(|c| c.level == Some(id)) {
            c.level = to;
        }
    }
}
