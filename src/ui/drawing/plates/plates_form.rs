//! The values of the open plates form.

use super::counted;
use crate::formula::Separator;
use crate::ui::app::*;

/// What one of the design's texts becomes on each plate.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Fill {
    /// The same on every plate.
    Same,
    /// The value of this column of the plate's line of data.
    Column(usize),
    /// A number counting up from plate to plate.
    Counter { start: f64, step: f64, digits: usize, decimals: usize },
}

#[derive(Clone, Debug)]
pub(crate) struct PlatesForm {
    /// Top, left, right, bottom.
    pub margins: [f64; 4],
    pub equal_margins: bool,
    /// Across, up and down.
    pub gaps: [f64; 2],
    pub across: usize,
    pub down: usize,
    /// As many as fit.
    pub auto_count: bool,
    pub data: String,
    pub separator: Separator,
    pub titles: bool,
    /// The design's texts (by shape id, with what they say now) and what each becomes.
    pub texts: Vec<(u64, String, Fill)>,
    pub chosen_text: usize,
    /// All the codes as large as the one of the longest text.
    pub same_size: bool,
    pub problem: Option<String>,
}

impl PlatesForm {
    pub(super) fn new(app: &App) -> Self {
        let mut texts = Vec::new();
        for v in app.chosen_vectors() {
            v.each(&mut |m| texts.extend(m.words().map(|words| (m.id, words.to_string(), Fill::Same))));
        }
        PlatesForm {
            margins: [0.0; 4],
            equal_margins: true,
            gaps: [0.0; 2],
            across: 1,
            down: 1,
            auto_count: true,
            data: String::new(),
            separator: Separator::Comma,
            titles: false,
            texts,
            chosen_text: 0,
            same_size: true,
            problem: None,
        }
    }

    /// The lines of data, and the column names (the first line's, or 1, 2, 3...).
    pub(super) fn rows(&self) -> (Vec<String>, Vec<Vec<String>>) {
        let mut lines: Vec<Vec<String>> = self.separator.lines(&self.data);
        let width = lines.iter().map(Vec::len).max().unwrap_or(0);
        let names = if self.titles && !lines.is_empty() {
            let mut first = lines.remove(0);
            first.resize(width, String::new());
            first
        } else {
            (1..=width).map(|k| k.to_string()).collect()
        };
        (names, lines)
    }

    /// What the text of the shape `id` says on plate `k`; none for a shape without one.
    pub(super) fn text_of(&self, id: u64, k: usize, rows: &[Vec<String>]) -> Option<String> {
        let (_, now, fill) = self.texts.iter().find(|t| t.0 == id)?;
        Some(match fill {
            Fill::Same => now.clone(),
            Fill::Column(c) => rows.get(k).and_then(|r| r.get(*c)).cloned().unwrap_or_default(),
            Fill::Counter { start, step, digits, decimals } => counted(*start, *step, *digits, *decimals, k),
        })
    }
}
