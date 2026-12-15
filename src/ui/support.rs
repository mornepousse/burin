//! What's useful to know when something is wrong on a computer the author can't see, in one place to
//! copy: never the user's files or folders.

use crate::i18n::tr;
use crate::project::Doc;
use crate::ui::app::*;
use crate::ui::dialog;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::model::view3d::SurfaceState;
use crate::ui::theme::MUTED;

impl ProjectFiles {
    /// The web version's note while a chosen file waits to be opened.
    pub(super) fn opening_window(&mut self, ctx: &egui::Context) {
        let Some(path) = self.web_opening.first() else { return };
        let name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
        egui::Modal::new(egui::Id::NULL.with("web-opening")).show(ctx, |ui| {
            ui.set_width(320.0);
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(20.0));
                ui.label(egui::RichText::new(tf!("Opening {}...", name)).strong());
            });
            ui.label(egui::RichText::new(tr("A large project can take a few seconds in the browser.")).size(11.5).color(MUTED()));
        });
        self.web_opening_shown = self.web_opening_shown.saturating_add(1);
        ctx.request_repaint();
    }

    /// Notes about the job, kept in its file.
    pub(super) fn notes_window(&mut self, work: &mut Work, ctx: &egui::Context) {
        if !self.notes_open {
            return;
        }
        let mut open = true;
        let before = work.doc.notes.clone();
        dialog::tool_window(ctx, tr("Notes"), "notes", &mut open).resizable(true).default_width(440.0).show_fitting(ctx, |ui| {
            ui.add(egui::TextEdit::multiline(&mut work.doc.notes).desired_width(f32::INFINITY).desired_rows(10));
            ui.label(egui::RichText::new(tr("Saved with the job, printed on its job sheet, and written where a post processor asks for them. Start with a dot to see them each time the job opens.")).size(12.0).color(MUTED()));
        });
        if work.doc.notes != before {
            work.dirty = true;
        }
        self.notes_open = open;
    }
}

impl HelpAndKeys {
    pub(super) fn support_window(&mut self, work: &mut Work, surface: &SurfaceState, ctx: &egui::Context) {
        if !self.support_open {
            return;
        }
        let mut open = true;
        let text = support_text(&work.doc, surface);
        dialog::tool_window(ctx, tr("Details for Support"), "support", &mut open).resizable(true).default_width(520.0).show_fitting(
            ctx,
            |ui| {
                let mut shown = text.as_str();
                ui.add(
                    egui::TextEdit::multiline(&mut shown).desired_width(f32::INFINITY).desired_rows(14).font(egui::TextStyle::Monospace),
                );
                ui.add_space(6.0);
                if ui.button(tr("Copy These Details")).clicked() {
                    ui.ctx().copy_text(text.clone());
                    work.notices.status = tr("Copied. Paste this where you were asked for it.").into();
                }
            },
        );
        self.support_open = open;
    }
}

impl App {
    /// A project's file dropped on the window opens as if chosen from the menu. In the web version a
    /// dropped file has no place on disk: its bytes are kept, and any kind Burin reads is opened.
    pub(super) fn files_dropped(&mut self, ctx: &egui::Context) {
        // Each opened on the frame after the note "Opening..." has been drawn, so the page shows
        // something while it works instead of freezing.
        self.files.web_opening.extend(crate::platform::picked());
        if !self.files.web_opening.is_empty() && self.files.web_opening_shown >= 2 {
            let path = self.files.web_opening.remove(0);
            self.files.web_opening_shown = 0;
            self.open_picked(path);
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.first().cloned());
        let Some(file) = dropped else { return };
        if crate::platform::WEB {
            // Read by the browser in a moment; it comes back through `picked`.
            #[cfg(target_arch = "wasm32")]
            wasm_bindgen_futures::spawn_local(async move {
                let name = file.path().file_name().map_or("dropped".into(), |n| n.to_string_lossy().to_string());
                if let Ok(bytes) = file.bytes_async().await {
                    crate::platform::keep_dropped(&name, bytes);
                }
            });
            return;
        }
        let path = file.path().to_path_buf();
        let project = |p: &std::path::Path| ["burin", "crv3d", "crv"].contains(&crate::ui::files::importing::ending(p).as_str());
        if !project(&path) {
            // Anything else goes into the job open now.
            if self.layout.screen == Screen::Work {
                let all = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect::<Vec<_>>());
                self.import_files(&all.into_iter().filter(|p| !project(p)).collect::<Vec<_>>());
            } else {
                self.work.notices.message = Some(tf!(
                    "Burin can open .burin, .crv3d and .crv files, not {}.",
                    path.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string())
                ));
            }
            return;
        }
        self.files.recent_wanted = Some(path);
        self.leave_for(Leave::Recent);
    }
}

/// The details, plain text. The start-up log says how the window was opened.
pub(super) fn support_text(doc: &Doc, surface: &SurfaceState) -> String {
    let moves: usize = doc.toolpaths.iter().map(|t| t.moves().len()).sum();
    // In the tests, what changes from one computer or run to another is left out, so the screen
    // recorded is the same everywhere.
    let seconds = |s: Option<f32>| s.filter(|_| !cfg!(test)).map_or("-".to_string(), |s| format!("{s:.1} s"));
    let log: Vec<String> = if cfg!(test) {
        Vec::new()
    } else {
        crate::ui::startup::previous_log().lines().filter(|l| !l.starts_with("Message box")).map(str::to_string).collect()
    };
    let system = if cfg!(test) { "System: (the computer)".to_string() } else { crate::ui::startup::system_line() };
    let mut out = format!(
        "Burin {}\n{}\n3D quality: {}\nLast picture: {}\nWhole preview: {}\nJob: {} x {} x {} {:?}, {} shapes, {} toolpaths, {} moves, resolution {}\n",
        env!("CARGO_PKG_VERSION"),
        system,
        surface.quality.name(),
        seconds(surface.picture_seconds),
        seconds(surface.preview_seconds),
        doc.job.width(),
        doc.job.height(),
        doc.job.thickness(),
        doc.job.units,
        doc.vectors.len(),
        doc.toolpaths.len(),
        moves,
        doc.job.resolution,
    );
    out.push_str("Last start:\n");
    for line in log {
        out.push_str("  ");
        out.push_str(&line);
        out.push('\n');
    }
    out
}
