//! Leaving, opening, saving, importing and exporting a drawing: the questions asked and the dialogs.

use crate::geom::Path;
use crate::ui::theme::TEXT;
use crate::ui::*;

impl App {
    /// Something in this project that a reopened file wouldn't have.
    pub(crate) fn has_unsaved_work(&self) -> bool {
        let d = &self.work.doc;
        self.work.dirty && !(d.vectors.is_empty() && d.toolpaths.is_empty() && d.components.is_empty() && d.bitmaps.is_empty())
    }

    /// Goes on with this, asking first if unsaved work would be lost.
    pub(crate) fn leave_for(&mut self, leave: Leave) {
        if self.has_unsaved_work() {
            self.files.leave = Some(leave);
        } else {
            match leave {
                Leave::New => self.new_file(),
                Leave::Open => self.dialog_open(),
                Leave::ToStart => self.close_project(),
                Leave::Recent => self.open_recent_wanted(),
                Leave::Template => self.open_template_wanted(),
                // Closing is only asked about once the window has been told to close.
                Leave::Close => {}
            }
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
            self.recalculate_all();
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
                self.dialog_save(false);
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

    pub(crate) fn dialog_save(&mut self, save_as: bool) {
        let target = match (&self.work.path, save_as) {
            (Some(p), false) => Some(p.clone()),
            _ => crate::platform::FileDialog::new()
                .add_filter(crate::i18n::tr("Burin project"), &["burin"])
                .set_file_name("project.burin")
                .save_file(),
        };
        if let Some(path) = target {
            if let Err(e) = self.save_to(path) {
                self.work.notices.message = Some(e);
            }
        }
    }

    pub(crate) fn dialog_export(&mut self) {
        let paths = if self.work.selection.shapes.is_empty() {
            self.work.doc.vectors.iter().filter(|v| !v.construction).flat_map(|v| v.paths.iter().cloned()).collect::<Vec<Path>>()
        } else {
            self.selected_paths()
        };
        if paths.is_empty() {
            self.work.notices.status = crate::i18n::tr("There are no shapes to export.").into();
            return;
        }
        if let Some(path) =
            crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Drawing"), &["dxf"]).set_file_name("shapes.dxf").save_file()
        {
            match crate::platform::write(&path, crate::export::dxf_text(&paths)) {
                Ok(()) => self.work.notices.status = tf!("Exported {}", path.display()),
                Err(e) => self.work.notices.message = Some(tf!("Could not write {}: {e}", path.display())),
            }
        }
    }
}
