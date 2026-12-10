//! The values of the open plates form.

use super::separator::Separator;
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
}

impl PlatesForm {
    pub(super) fn new(app: &App) -> Self {
        let texts = app
            .chosen_vectors()
            .filter_map(|v| match &v.prim {
                Prim::Text { text, .. } => Some((v.id, text.clone(), Fill::Same)),
                _ => None,
            })
            .collect();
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
        }
    }

    /// The lines of data, and the column names (the first line's, or 1, 2, 3...).
    pub(super) fn rows(&self) -> (Vec<String>, Vec<Vec<String>>) {
        let mut lines: Vec<Vec<String>> = self.data.lines().filter(|l| !l.trim().is_empty()).map(|l| self.separator.split(l)).collect();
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
}
