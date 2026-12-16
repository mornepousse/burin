//! Project templates (a project kept to start others from) and the common sheet sizes of the
//! material's form.

use crate::i18n::tr;
use crate::project::Doc;
use crate::ui::app::{App, ProjectFiles, Screen, Work};
use crate::ui::dialog::FitsTheScreen;
use crate::ui::form_types::Leave;
use crate::ui::menus::scrolling_menu;
use crate::ui::theme::WARNING;
use crate::ui::{folders, wide};
use egui::{Align2, TextEdit, Ui};
use sheet_sizes::SheetSize;
use std::path::{Path, PathBuf};

mod sheet_sizes;
#[cfg(test)]
mod tests;

#[derive(Default)]
pub(crate) struct TemplateState {
    /// The name being typed for a template to keep.
    naming: Option<String>,
    /// The template to start from, once unsaved work has been asked about.
    wanted: Option<PathBuf>,
    /// The sheet sizes kept, once read.
    sizes: Option<Vec<SheetSize>>,
}

impl ProjectFiles {
    /// Keeps the project as a template of this name: what went wrong otherwise.
    pub(in crate::ui) fn keep_template(&mut self, work: &mut Work, name: &str) -> Result<(), String> {
        let path = place(name).ok_or_else(|| tr("Give it a name.").to_string())?;
        work.doc.sheets_mut().keep_active();
        let text = work.doc.to_text()?;
        let wrote = folder().map_or(Ok(()), crate::platform::create_folder).and_then(|()| crate::platform::write(&path, text));
        wrote.map_err(|e| tf!("Could not write {}: {e}", path.display()))?;
        self.thumbs.remove(&path);
        work.notices.status = tf!("Kept as the template {}", title(&path));
        Ok(())
    }

    pub(crate) fn keep_template_window(&mut self, work: &mut Work, ctx: &egui::Context) {
        let Some(mut name) = self.project_templates.naming.take() else { return };
        let mut open = true;
        let (mut keep, mut drop_it) = (false, false);
        egui::Window::new(tr("Save as Template"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show_fitting(ctx, |ui| {
                ui.set_width(300.0);
                ui.label(tr("The whole project is kept: material, shapes, layers and toolpaths. File > New from Template starts from it."));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(tr("Name"));
                    let typed = ui.add(TextEdit::singleline(&mut name).desired_width(220.0));
                    keep = typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                });
                let there = place(&name).is_some_and(|p| p.exists());
                if there {
                    ui.colored_label(WARNING, tr("There is a template of this name already: it will be replaced."));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let label = if there { tr("Replace") } else { tr("Save") };
                    ui.add_enabled_ui(place(&name).is_some(), |ui| keep |= crate::ui::primary(ui, label, 100.0).clicked());
                    drop_it = wide(ui, tr("Cancel"), 90.0).clicked();
                });
            });
        if keep && place(&name).is_some() {
            match self.keep_template(work, &name) {
                Ok(()) => return,
                Err(e) => work.notices.message = Some(e),
            }
        }
        if open && !drop_it {
            self.project_templates.naming = Some(name);
        }
    }

    /// The templates, as cards on the start screen: the one clicked.
    pub(crate) fn template_cards(&mut self, ui: &mut Ui, width: f32) -> Option<PathBuf> {
        let found = templates();
        if found.is_empty() {
            return None;
        }
        let mut chosen = None;
        crate::ui::bold_sized(ui, tr("Your templates"), 12.5, crate::ui::theme::MUTED());
        let card = (width - 2.0 * 10.0) / 3.0;
        for row in found.chunks(3).take(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for path in row {
                    if self.recent_card(ui, path, card) {
                        chosen = Some(path.clone());
                    }
                }
            });
        }
        ui.add_space(10.0);
        chosen
    }
}

impl App {
    /// The File menu's entries about templates.
    pub(crate) fn template_menu(&mut self, ui: &mut Ui, work: bool) {
        if crate::platform::WEB {
            return;
        }
        scrolling_menu(ui, tr("New from Template"), |ui| {
            let found = templates();
            if found.is_empty() {
                ui.label(tr("None yet: keep a project as a template first."));
            }
            for path in found {
                if ui.button(title(&path)).clicked() {
                    ui.close();
                    self.start_from(path);
                }
            }
            ui.separator();
            if ui.button(tr("Show the templates folder")).on_hover_text(tr("To rename or delete them, or give them to someone.")).clicked()
            {
                ui.close();
                if let Some(folder) = folder() {
                    folders::show_folder(&mut self.work.notices, &folder);
                }
            }
        });
        if ui.add_enabled(work, egui::Button::new(tr("Save as Template..."))).clicked() {
            ui.close();
            let name = self.work.path.as_deref().map(title).unwrap_or_default();
            self.files.project_templates.naming = Some(name);
        }
    }

    /// Starts a project from a template, asking first if unsaved work would be lost.
    pub(crate) fn start_from(&mut self, template: PathBuf) {
        self.files.project_templates.wanted = Some(template);
        self.leave_for(Leave::Template);
    }

    /// Opens the template asked for as a project of no name yet, so saving it never changes the template.
    pub(super) fn open_template_wanted(&mut self) {
        let Some(path) = self.files.project_templates.wanted.take() else { return };
        let read = crate::platform::read_to_string(&path).map_err(|e| tf!("Could not open {}: {e}", path.display()));
        match read.and_then(|text| Doc::from_text(&text).map_err(|why| why.say(&path))) {
            Ok(mut doc) => {
                doc.leave_out_impossible();
                self.files.notes_open = doc.notes.starts_with('.');
                self.work.doc = doc;
                self.reset_state();
                self.layout.screen = Screen::Work;
                self.machining.recalculate(&mut self.work, &mut self.model3d, false);
                self.work.dirty = false;
                self.work.notices.status = tf!("A new project from the template {}", title(&path));
            }
            Err(e) => self.work.notices.message = Some(e),
        }
    }
}

/// The templates kept, by name.
pub(crate) fn templates() -> Vec<PathBuf> {
    let Some(entries) = folder().and_then(|f| std::fs::read_dir(f).ok()) else { return Vec::new() };
    let mut found: Vec<PathBuf> =
        entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("burin"))).collect();
    found.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    found
}

/// Where the templates are kept: none in a browser, which has no folders.
fn folder() -> Option<PathBuf> {
    if crate::platform::WEB {
        return None;
    }
    crate::ui::settings::folder().map(|f| f.join("templates"))
}

/// The file a template of this name is kept in: letters no file name can hold are left out.
fn place(name: &str) -> Option<PathBuf> {
    let clean: String = name.chars().filter(|c| !c.is_control() && !r#"/\:*?"<>|"#.contains(*c)).collect();
    let clean = clean.trim().trim_matches('.').trim();
    (!clean.is_empty()).then(|| folder().map(|f| f.join(format!("{clean}.burin"))))?
}

fn title(path: &Path) -> String {
    path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}
