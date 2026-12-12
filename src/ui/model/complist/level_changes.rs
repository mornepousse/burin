//! The levels of the component list: their menu, adding one and changing one.

use super::types::LevelWish;
use crate::i18n::tr;
use crate::model3d::levels::{Clip, ModelLevel};
use crate::project::Doc;
use crate::ui::app::{Model3d, Work};
use crate::ui::icon_button;
use crate::ui::icons::Icon;
use crate::ui::menus::pictured_row;
use egui::Ui;

impl Model3d {
    /// The level in use and the others, in the view's bar.
    pub(crate) fn level_menu(&mut self, work: &mut Work, ui: &mut Ui) {
        let name = |l: &ModelLevel| l.name.clone();
        let now = work.doc.levels.iter().find(|l| l.id == work.doc.active_level).map(name).unwrap_or_default();
        let mut add = false;
        let mut shown = None;
        egui::ComboBox::from_id_salt("model-level")
            .selected_text(now)
            .truncate()
            .width(78.0)
            .show_ui(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                for (k, l) in work.doc.levels.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let eye = if l.visible { Icon::Eye } else { Icon::EyeOff };
                        if icon_button(ui, eye, &tf!("Show or hide {}", l.name), true, false).clicked() {
                            shown = Some((k, !l.visible));
                        }
                        ui.selectable_value(&mut work.doc.active_level, l.id, l.name.as_str());
                    });
                }
                add = pictured_row(ui, Icon::Layer, tr("Add a level"), String::new(), true);
            })
            .response
            .on_hover_text(tr("The level new components go on"));
        if let Some((k, on)) = shown {
            self.change_level(work, k, LevelWish::Show(on));
        }
        if add {
            add_level(work);
        }
    }

    pub(super) fn change_level(&mut self, work: &mut Work, k: usize, wish: LevelWish) {
        // Its name is typed letter by letter, and showing it isn't a change to undo.
        if self.rename_or_show_level(work, k, &wish) {
            return;
        }
        let clip = chosen_clip(work);
        work.checkpoint();
        work.doc.put_on_levels();
        let id = work.doc.levels[k].id;
        match wish {
            LevelWish::Combine(how) => work.doc.levels[k].combine = how,
            LevelWish::Clip => {
                if clip.is_some() {
                    work.doc.levels[k].clip = clip;
                    work.notices.status = tr("The level is clipped to the inside of the shapes.").into();
                }
            }
            LevelWish::ClipAgain => {
                if !clip_level_again(work, k) {
                    return;
                }
            }
            LevelWish::Unclip => work.doc.levels[k].clip = None,
            LevelWish::Up => work.doc.levels.swap(k, k - 1),
            LevelWish::Down => work.doc.levels.swap(k, k + 1),
            LevelWish::Remove => remove_level_keeping_components(&mut work.doc, k, id),
            LevelWish::Delete => {
                work.doc.levels.remove(k);
                work.doc.components.retain(|c| c.level != Some(id));
                work.selection.component = None;
            }
            LevelWish::Rename(_) | LevelWish::Show(_) => {}
        }
        if !work.doc.levels.iter().any(|l| l.id == work.doc.active_level) {
            work.doc.active_level = work.doc.levels.first().map_or(0, |l| l.id);
        }
        self.model_changed(work);
    }

    /// Gives level `k` its new name, or shows or hides it. True when `wish` was one of these two.
    fn rename_or_show_level(&mut self, work: &mut Work, k: usize, wish: &LevelWish) -> bool {
        match wish {
            LevelWish::Rename(name) => {
                work.doc.levels[k].name = name.clone();
                work.dirty = true;
                true
            }
            LevelWish::Show(on) => {
                work.doc.levels[k].visible = *on;
                self.model_changed(work);
                true
            }
            _ => false,
        }
    }
}

/// A new level over the others, where what's made next goes.
pub(crate) fn add_level(work: &mut Work) {
    work.checkpoint();
    if work.doc.levels.is_empty() {
        work.doc.levels.push(ModelLevel::new(0, tf!("Level {}", 1)));
        for c in &mut work.doc.components {
            c.level = Some(0);
        }
    }
    let id = work.doc.levels.iter().map(|l| l.id + 1).max().unwrap_or(0);
    let mut n = work.doc.levels.len() + 1;
    while work.doc.levels.iter().any(|l| l.name == tf!("Level {}", n)) {
        n += 1;
    }
    work.doc.levels.push(ModelLevel::new(id, tf!("Level {}", n)));
    work.doc.active_level = id;
    work.dirty = true;
}

/// The closed shapes selected, to clip a level by.
pub(super) fn chosen_clip(work: &Work) -> Option<Clip> {
    let paths: Vec<_> = work.chosen_vectors().flat_map(|v| v.paths.iter().cloned()).filter(|p| p.closed).collect();
    (!paths.is_empty()).then(|| Clip { shapes: work.chosen_vectors().map(|v| v.id()).collect(), paths })
}

/// Clips level `k` to its shapes as they are now. False when it wasn't clipped at all.
fn clip_level_again(work: &mut Work, k: usize) -> bool {
    let Some(old) = work.doc.levels[k].clip.clone() else { return false };
    let paths: Vec<_> = work
        .doc
        .vectors
        .iter()
        .filter(|v| old.shapes.contains(&v.id()))
        .flat_map(|v| v.paths.iter().cloned())
        .filter(|p| p.closed)
        .collect();
    if paths.is_empty() {
        work.notices.status = tr("The shapes it was clipped to are gone: select others, and clip it to those.").into();
    } else {
        work.doc.levels[k].clip = Some(Clip { paths, ..old });
    }
    true
}

/// Takes level `k`, whose number is `id`, out of the list; its components go to the level before it.
fn remove_level_keeping_components(doc: &mut Doc, k: usize, id: u64) {
    doc.levels.remove(k);
    let to = doc.levels.get(k.saturating_sub(1)).map(|l| l.id);
    for c in doc.components.iter_mut().filter(|c| c.level == Some(id)) {
        c.level = to;
    }
}
