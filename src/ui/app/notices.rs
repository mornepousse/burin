//! `Notices`: what Burin has to say to the person.
use crate::ui::dialog::FitsTheScreen;
use crate::ui::widgets::primary;

/// What Burin has to say to the person about what was just done. Any part of the program may write
/// here; the status bar and the message window show it.
pub(in crate::ui) struct Notices {
    /// The line at the foot of the window.
    pub status: String,
    /// A message in a window of its own, until it is closed.
    pub message: Option<String>,
}

impl Default for Notices {
    fn default() -> Self {
        Notices { status: crate::i18n::tr("Ready").into(), message: None }
    }
}

impl Notices {
    /// The message to read and close with OK, in the middle of the window.
    pub(in crate::ui) fn message_window(&mut self, ctx: &egui::Context) {
        if let Some(text) = self.message.clone() {
            egui::Window::new("Burin")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show_fitting(ctx, |ui| {
                    ui.label(text);
                    ui.vertical_centered(|ui| {
                        if primary(ui, "OK", 74.0).clicked() {
                            self.message = None;
                        }
                    });
                });
        }
    }
}
