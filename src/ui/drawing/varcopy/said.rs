//! What the texts of the first and last copies will say, shown before they are made.

use super::copy_data::CopyData;
use super::{filled_in, stepped_context, VarCopyForm};
use crate::formula::{has_marks, read_data};
use crate::i18n::tr;
use crate::project::Vector;
use crate::ui::app::App;
use crate::ui::theme::MUTED;
use egui::RichText;

/// How many texts are shown.
const MOST: usize = 4;

impl App {
    /// The texts to fill in, as the first copy and the last will have them.
    pub(super) fn var_copy_said(&self, ui: &mut egui::Ui, f: &VarCopyForm) {
        let said = self.first_and_last(f);
        if said.is_empty() {
            return;
        }
        ui.label(RichText::new(tr("What the first and the last will say:")).size(12.0).color(MUTED()));
        for (first, last) in said.iter().take(MOST) {
            let shown = if first == last { format!("“{first}”") } else { format!("“{first}” … “{last}”") };
            ui.add(egui::Label::new(RichText::new(shown).size(12.0)).truncate());
        }
    }

    /// Each text with marks in it, filled in as in the first copy and in the last.
    pub(super) fn first_and_last(&self, f: &VarCopyForm) -> Vec<(String, String)> {
        let mut texts: Vec<String> = Vec::new();
        for v in self.chosen_vectors() {
            v.each(&mut |m: &Vector| texts.extend(m.words().filter(|words| has_marks(words)).map(str::to_string)));
        }
        texts.dedup();
        let (names, lines) = read_data(&f.data, f.titles);
        let data = CopyData { names, lines, data_names: self.data_names(), titles: f.titles };
        let base = self.doc.variables.context(&self.doc.job);
        let (first, last) = (usize::from(!f.fill_original), f.count());
        if last < first {
            return Vec::new();
        }
        let says = |words: &str, place: usize| {
            let source = f.source(place);
            filled_in(words, &stepped_context(&base, f, source.steps), data.line(source.line)).replace('\n', " ")
        };
        texts.iter().map(|words| (says(words, first), says(words, last))).collect()
    }
}
