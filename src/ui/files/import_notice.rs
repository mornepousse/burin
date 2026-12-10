//! The window that says what an import left out, and lets a drawing's size be chosen when its file
//! doesn't say it.

use crate::geom::{self, P};
use crate::i18n::tr;
use crate::import::SizeDoubt;
use crate::ui::app::App;
use crate::ui::panels::note;
use egui::{vec2, Align2, RichText, Ui};

/// What there is to say of the files just imported.
#[derive(Default)]
pub(crate) struct ImportNotice {
    files: Vec<FileNotice>,
}

/// What there is to say of one file.
struct FileNotice {
    name: String,
    said: Vec<String>,
    doubt: Option<SizeDoubt>,
    /// Its shapes and its pictures (by their file), which grow or shrink when its size is chosen.
    shapes: Vec<u64>,
    pictures: Vec<String>,
}

impl ImportNotice {
    pub(crate) fn clear(&mut self) {
        self.files.clear();
    }

    /// Another file imported: kept when there is something to say of it.
    pub(in crate::ui) fn add(
        &mut self,
        name: String,
        said: Vec<String>,
        doubt: Option<SizeDoubt>,
        shapes: Vec<u64>,
        pictures: Vec<String>,
    ) {
        if !said.is_empty() || doubt.is_some() {
            self.files.push(FileNotice { name, said, doubt, shapes, pictures });
        }
    }
}

impl App {
    pub(crate) fn import_notice_window(&mut self, ctx: &egui::Context) {
        if self.import_notice.files.is_empty() {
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
                    for (k, file) in self.import_notice.files.iter().enumerate() {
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
            self.import_notice.clear();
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
        if let Some([w, h]) = self.imported_size(file) {
            let trim = crate::cam::toolpath::trim;
            ui.label(RichText::new(tf!("It is now {} × {} {}.", trim(w), trim(h), self.doc.job.unit())).strong());
        }
        note(ui, tr("If that isn't right, choose how its numbers are counted:"));
        for (k, (name, now)) in doubt.choices().enumerate() {
            if ui.radio(now, name).clicked() && !now {
                chosen = Some(k);
            }
        }
        chosen
    }

    /// How wide and high a file's shapes are.
    fn imported_size(&self, file: &FileNotice) -> Option<P> {
        let ids: std::collections::HashSet<u64> = file.shapes.iter().copied().collect();
        let own = self.doc.vectors.iter().filter(|v| ids.contains(&v.id));
        let (lo, hi) = geom::bbox(own.flat_map(|v| v.paths.iter()))?;
        Some([hi[0] - lo[0], hi[1] - lo[1]])
    }

    /// Counts the numbers of an imported file another way: its shapes and pictures grow or shrink
    /// about the job's corner, as if they had been read that way.
    pub(crate) fn choose_import_size(&mut self, file: usize, choice: usize) {
        let Some(file) = self.import_notice.files.get_mut(file) else { return };
        let Some(doubt) = &mut file.doubt else { return };
        let k = doubt.take(choice);
        let (shapes, pictures) = (file.shapes.clone(), file.pictures.clone());
        self.checkpoint();
        let larger = |p: P| [p[0] * k, p[1] * k];
        for v in self.doc.vectors.iter_mut().filter(|v| shapes.contains(&v.id)) {
            for p in v.paths.iter_mut().flat_map(|path| path.pts.iter_mut()) {
                *p = larger(*p);
            }
            v.prim = crate::ui::app::Prim::Free;
        }
        for b in self.doc.bitmaps.iter_mut().filter(|b| pictures.contains(&b.file)) {
            b.at = larger(b.at);
            b.width *= k;
        }
        self.dirty = true;
    }
}
