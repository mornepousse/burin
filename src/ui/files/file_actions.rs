//! Leaving, opening, saving, importing and exporting a drawing: the questions asked and the dialogs.

use crate::geom::Path;
use crate::ui::theme::TEXT;
use crate::ui::*;

impl ProjectFiles {
    pub(crate) fn dialog_save(&mut self, work: &mut Work, save_as: bool) {
        let target = match (&work.path, save_as) {
            (Some(p), false) => Some(p.clone()),
            _ => crate::platform::FileDialog::new()
                .add_filter(crate::i18n::tr("Burin project"), &["burin"])
                .set_file_name(format!("{}.burin", self.came_from.as_deref().unwrap_or("project")))
                .save_file(),
        };
        if let Some(path) = target {
            if let Err(e) = self.save_to(work, path) {
                work.notices.message = Some(e);
            }
        }
    }

    /// Saves under the next number. A project with no file yet is named first.
    pub(in crate::ui) fn increment_and_save(&mut self, work: &mut Work) {
        match work.path.clone() {
            Some(path) => match incremented(&path) {
                Some(next) => {
                    if let Err(why) = self.save_to(work, next) {
                        work.notices.message = Some(why);
                    }
                }
                None => self.dialog_save(work, true),
            },
            None => self.dialog_save(work, true),
        }
    }
}

impl App {
    /// Goes on with this, asking first if unsaved work would be lost.
    /// Another project opened or started doesn't drop this one: it stays in its tab, so nothing
    /// is asked.
    pub(crate) fn leave_for(&mut self, leave: Leave) {
        let kept_in_a_tab = matches!(leave, Leave::New | Leave::Open | Leave::Recent | Leave::Template);
        if self.work.has_unsaved_work() && !kept_in_a_tab {
            self.files.leave = Some(leave);
            return;
        }
        match leave {
            Leave::New => {
                self.files.keep_in_a_tab(&mut self.work);
                self.new_file();
            }
            // Kept in its tab once another has really been opened.
            Leave::Open => self.dialog_open(),
            Leave::ToStart => self.close_project(),
            Leave::Recent => self.open_recent_wanted(),
            Leave::Template => {
                self.files.keep_in_a_tab(&mut self.work);
                self.open_template_wanted();
            }
            Leave::CloseTab => {
                if self.files.drop_tab_here(&mut self.work) {
                    self.after_tab_change();
                } else {
                    self.close_project();
                }
            }
            // Closing is only asked about once the window has been told to close.
            Leave::Close => {}
        }
    }

    pub(crate) fn recalc_question(&mut self, ctx: &egui::Context) {
        if !self.machining.stale.ask {
            return;
        }
        let (mut now, mut later) = (false, false);
        let shown = egui::Modal::new(egui::Id::NULL.with("material-changed")).show(ctx, |ui| {
            ui.set_width(350.0);
            bold_sized(ui, crate::i18n::tr("Recalculate the toolpaths?"), 14.0, TEXT());
            ui.add_space(6.0);
            match &self.machining.stale.note {
                Some(note) => ui.label(note.as_str()),
                None => ui.label(crate::i18n::tr(
                    "The material's settings have changed, so all the toolpaths have to be worked out again to be right.",
                )),
            };
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                now = primary(ui, crate::i18n::tr("Recalculate Now"), 120.0).clicked();
                ui.add_space((ui.available_width() - 74.0).max(0.0));
                later = ui.add_sized([74.0, 24.0], egui::Button::new(crate::i18n::tr("Later"))).clicked();
            });
        });
        if now {
            self.machining.stale.ask = false;
            self.machining.stale.note = None;
            self.machining.recalculate_all(&mut self.work, &mut self.model3d);
        } else if later || shown.should_close() {
            self.machining.stale.ask = false;
            self.machining.stale.note = None;
            self.machining.stale.all = true;
        }
    }

    pub(crate) fn leave_window(&mut self, ctx: &egui::Context) {
        let Some(leave) = self.files.leave else { return };
        let (mut save, mut drop_it, mut cancel) = (false, false, false);
        let shown = egui::Modal::new(egui::Id::NULL.with("unsaved-work")).show(ctx, |ui| {
            ui.set_width(350.0);
            bold_sized(ui, crate::i18n::tr("Save your changes first?"), 14.0, TEXT());
            ui.add_space(6.0);
            ui.label(crate::i18n::tr("This project has changes that haven't been saved. They'll be lost if you go on without saving."));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                save = primary(ui, crate::i18n::tr("Save"), 74.0).clicked();
                drop_it = ui.button(crate::i18n::tr("Don't Save")).clicked();
                ui.add_space((ui.available_width() - 74.0).max(0.0));
                cancel = ui.add_sized([74.0, 24.0], egui::Button::new(crate::i18n::tr("Cancel"))).clicked();
            });
        });
        if cancel || shown.should_close() {
            self.files.leave = None;
        } else if save || drop_it {
            self.files.leave = None;
            if save {
                self.files.dialog_save(&mut self.work, false);
                // Its file window was closed without choosing, or it couldn't be written.
                if self.work.dirty {
                    return;
                }
            }
            match leave {
                Leave::New => self.new_file(),
                // The project stays until another has really been opened.
                Leave::Open => self.dialog_open(),
                Leave::ToStart => self.close_project(),
                Leave::Recent => self.open_recent_wanted(),
                Leave::Template => self.open_template_wanted(),
                Leave::CloseTab => {
                    if self.files.drop_tab_here(&mut self.work) {
                        self.after_tab_change();
                    } else {
                        self.close_project();
                    }
                }
                Leave::Close => {
                    self.work.dirty = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn dialog_open(&mut self) {
        if let Some(path) = crate::platform::FileDialog::new()
            .add_filter(crate::i18n::tr("Projects"), &["burin", "crv3d", "crv"])
            .add_filter(crate::i18n::tr("Burin project"), &["burin"])
            .add_filter(crate::i18n::tr(".crv3d project"), &["crv3d", "crv"])
            .pick_file()
        {
            if let Err(e) = self.open_path(path) {
                self.work.notices.message = Some(e);
            }
        }
    }
}

pub(crate) fn dialog_export(work: &mut Work) {
    let paths = if work.selection.shapes.is_empty() {
        work.doc.vectors.iter().filter(|v| !v.construction).flat_map(|v| v.paths.iter().cloned()).collect::<Vec<Path>>()
    } else {
        work.selected_paths()
    };
    if paths.is_empty() {
        work.notices.status = crate::i18n::tr("There are no shapes to export.").into();
        return;
    }
    if let Some(path) =
        crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Drawing"), &["dxf"]).set_file_name("shapes.dxf").save_file()
    {
        match crate::platform::write(&path, crate::export::dxf_text(&paths)) {
            Ok(()) => work.notices.status = tf!("Exported {}", path.display()),
            Err(e) => work.notices.message = Some(tf!("Could not write {}: {e}", path.display())),
        }
    }
}

/// The next name of a numbered project: a number after a hyphen, an underscore or a space goes up by
/// one, with no zeros kept in front, and any other name gets `_1`. Taken names are passed over, up to
/// a hundred of them. After that it gives up, and the project is named by hand.
pub(in crate::ui) fn incremented(path: &std::path::Path) -> Option<std::path::PathBuf> {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let digits = stem.chars().rev().take_while(char::is_ascii_digit).count();
    let (head, number) = stem.split_at(stem.len() - digits);
    let numbered = digits > 0 && head.chars().count() >= 2 && head.ends_with(|c: char| c == '-' || c == '_' || c.is_whitespace());
    let (head, mut n) = if numbered { (head.to_string(), number.parse::<u64>().unwrap_or(0) + 1) } else { (format!("{stem}_"), 1) };
    let extension = path.extension().map_or_else(|| "burin".to_string(), |e| e.to_string_lossy().into_owned());
    for _ in 0..=100 {
        let next = path.with_file_name(format!("{head}{n}.{extension}"));
        if !next.exists() {
            return Some(next);
        }
        n += 1;
    }
    None
}
