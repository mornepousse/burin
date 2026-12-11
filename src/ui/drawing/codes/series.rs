//! Codes filled in one after another, by copies with variables or plates from data: each looked
//! over before anything is drawn, and all of a size.

use crate::codes::CodeRemark;
use crate::i18n::tr;
use crate::project::Vector;
use crate::ui::app::App;

/// How many letters of a text a message shows.
const MOST_SHOWN: usize = 40;

impl App {
    /// Whether one of the chosen shapes, or of those in them, is a code.
    pub(in crate::ui::drawing) fn codes_are_chosen(&self) -> bool {
        self.chosen_vectors().any(Vector::holds_a_code)
    }

    /// Whether one of the chosen shapes, or of those in them, is a code whose size can be that of
    /// a longer text.
    pub(in crate::ui::drawing) fn codes_can_be_one_size(&self) -> bool {
        self.chosen_vectors().any(|v| sizes(v).iter().any(Option::is_some))
    }
}

/// A quiet line for a series of codes, to try one first.
pub(in crate::ui::drawing) fn try_one_first(ui: &mut egui::Ui) {
    ui.label(egui::RichText::new(CodeRemark::Unverified.text()).size(11.5).color(crate::ui::theme::MUTED()));
}

/// Why one of a shape's codes can't be made from what it says now, if one can't.
pub(in crate::ui::drawing) fn wrong_code(v: &Vector) -> Option<String> {
    let mut wrong = None;
    v.each(&mut |m| {
        let Some(code) = m.prim.code().filter(|_| wrong.is_none()) else { return };
        let made = code.symbol().and_then(|symbol| symbol.shapes(&code.look));
        wrong = made.err().map(|why| format!("“{}”: {}", shortened(&code.text), why.text()));
    });
    wrong
}

/// Makes each code of the copies of `per_copy` shapes as many squares across as the one of the
/// copies that needs the most.
pub(in crate::ui::drawing) fn make_one_size(copies: &mut [Vector], per_copy: usize) {
    for first in 0..per_copy.min(copies.len()) {
        let of_shape: Vec<Vec<Option<usize>>> = copies.iter().skip(first).step_by(per_copy).map(sizes).collect();
        let most = |k: usize| of_shape.iter().filter_map(|sizes| sizes.get(k).copied().flatten()).max();
        for v in copies.iter_mut().skip(first).step_by(per_copy) {
            let mut k = 0;
            let mut changed = false;
            v.each_mut(&mut |m| {
                let (now, wanted) = (own_size(m), most(k));
                k += 1;
                if let Some(wanted) = wanted.filter(|w| now.is_some_and(|now| now < *w)) {
                    m.change_code(&|code| code.options.smallest_columns = wanted);
                    changed = true;
                }
            });
            if changed {
                v.refresh_group_paths();
            }
        }
    }
}

/// The box to tick for codes all of a size.
pub(in crate::ui::drawing) fn one_size_box(ui: &mut egui::Ui, ticked: &mut bool) {
    ui.checkbox(ticked, tr("All the codes the same size"))
        .on_hover_text(tr("A shorter text would make a code of fewer squares: each is made of as many as the longest text needs."));
}

/// How many squares across the codes of a shape and those in it are, in their order.
fn sizes(v: &Vector) -> Vec<Option<usize>> {
    let mut out = Vec::new();
    v.each(&mut |m| out.push(own_size(m)));
    out
}

/// The same of the shape alone; none when it isn't a code whose size can be chosen.
fn own_size(v: &Vector) -> Option<usize> {
    let code = v.prim.code().filter(|code| code.kind.size_is_a_choice())?;
    Some(code.symbol().map_or(0, |symbol| symbol.columns()))
}

/// The start of a text too long to show.
fn shortened(text: &str) -> String {
    if text.chars().count() > MOST_SHOWN {
        text.chars().take(MOST_SHOWN).chain(['…']).collect()
    } else {
        text.into()
    }
}
