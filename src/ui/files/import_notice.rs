//! The window that says what an import left out, and lets a drawing's size be chosen when its file
//! doesn't say it.

use crate::geom::P;
use crate::i18n::tr;
use crate::import::SizeDoubt;
use crate::ui::app::App;
use crate::ui::panels::note;
use egui::{vec2, Align2, RichText, Ui};

/// What there is to say of the files just imported.
#[derive(Default)]
pub(crate) struct ImportNotice {
    files: Vec<FileNotice>,
    /// The window is open.
    shown: bool,
    /// How many files have been imported, each having its number.
    count: u64,
}

/// What there is to say of one file.
#[derive(Default)]
pub(in crate::ui) struct FileNotice {
    pub(super) name: String,
    pub(super) said: Vec<String>,
    pub(super) doubt: Option<SizeDoubt>,
    /// Its shapes and its pictures (by their file), which grow or shrink when its size is chosen.
    pub(super) shapes: Vec<u64>,
    pub(super) pictures: Vec<String>,
    /// A drill file's text: counted another way, it is read again.
    pub(super) drill: Option<String>,
    /// The number of its import, the size taken then, and the lowest corner it had.
    pub(super) number: u64,
    pub(super) first: usize,
    pub(super) corner: Option<P>,
}

impl FileNotice {
    /// Nothing to say yet of the file at `path`.
    pub(in crate::ui) fn of(path: &std::path::Path) -> FileNotice {
        let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().to_string());
        FileNotice { name, ..Default::default() }
    }
}

impl ImportNotice {
    pub(crate) fn clear(&mut self) {
        self.files.clear();
        self.shown = false;
    }

    /// Another file imported: kept when there is something to say of it, and said at once if `show`.
    pub(in crate::ui) fn add(&mut self, mut file: FileNotice, show: bool) {
        self.count += 1;
        if !file.said.is_empty() || file.doubt.is_some() {
            file.number = self.count;
            file.first = file.doubt.as_ref().map_or(0, SizeDoubt::taken);
            self.files.push(file);
            self.shown |= show;
        }
    }

    /// Whether there is something to show.
    pub(in crate::ui) fn any(&self) -> bool {
        !self.files.is_empty()
    }

    /// Opens the window.
    pub(in crate::ui) fn show(&mut self) {
        self.shown = true;
    }

    pub(super) fn file_mut(&mut self, k: usize) -> Option<&mut FileNotice> {
        self.files.get_mut(k)
    }

    /// The sizes in force after undoing or redoing: those chosen, or the first ones.
    pub(super) fn follow(&mut self, chosen: &std::collections::BTreeMap<u64, usize>) {
        for file in &mut self.files {
            if let Some(doubt) = &mut file.doubt {
                doubt.take(chosen.get(&file.number).copied().unwrap_or(file.first));
            }
        }
    }
}

impl App {
    pub(crate) fn import_notice_window(&mut self, ctx: &egui::Context) {
        if !self.files.import_notice.shown || !self.files.import_notice.any() {
            return;
        }
        let (mut open, mut done, mut chosen) = (true, false, None);
        let top = ctx.content_rect().center_top() + vec2(0.0, 150.0);
        egui::Window::new(tr("About the import"))
            .id(egui::Id::unique("import-notice"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(380.0)
            .pivot(Align2::CENTER_TOP)
            .default_pos(top)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    for (k, file) in self.files.import_notice.files.iter().enumerate() {
                        if let Some(choice) = self.file_notice_ui(ui, file) {
                            chosen = Some((k, choice));
                        }
                        ui.add_space(8.0);
                    }
                });
                done = crate::ui::primary(ui, tr("OK"), 74.0).clicked();
            });
        if let Some((k, choice)) = chosen {
            self.choose_import_size(k, choice);
        }
        if done || !open {
            self.files.import_notice.shown = false;
        }
    }

    /// What there is to say of one file. Gives the size chosen, if another has just been.
    fn file_notice_ui(&self, ui: &mut Ui, file: &FileNotice) -> Option<usize> {
        ui.label(RichText::new(&file.name).strong());
        for sentence in &file.said {
            ui.label(sentence);
        }
        let doubt = file.doubt.as_ref()?;
        let mut chosen = None;
        ui.add_space(4.0);
        ui.label(&doubt.said);
        // Gone from the drawing, there is nothing to choose.
        let (lo, hi) = self.imported_box(file)?;
        let trim = crate::cam::toolpath::trim;
        ui.label(RichText::new(tf!("It is now {} × {} {}.", trim(hi[0] - lo[0]), trim(hi[1] - lo[1]), self.work.doc.job.unit())).strong());
        note(ui, tr("If that isn't right, choose how its numbers are counted:"));
        for (k, (name, now)) in doubt.choices().enumerate() {
            if ui.radio(now, name).clicked() && !now {
                chosen = Some(k);
            }
        }
        chosen
    }
}
