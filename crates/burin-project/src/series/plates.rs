//! Plates from data: one design laid out again and again in rows and columns within margins, each
//! plate's texts filled from a line of data or numbered in turn.

use super::codes::{make_one_size, wrong_code};
use crate::{Doc, Vector};
use burin_base::formula::Separator;
use burin_base::i18n::tr;
use burin_geometry::geom::{self, P};

#[cfg(test)]
#[path = "plates_tests.rs"]
mod tests;

/// What one of the design's texts becomes on each plate.
#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    /// The same on every plate.
    Same,
    /// The value of this column of the plate's line of data.
    Column(usize),
    /// A number counting up from plate to plate.
    Counter { start: f64, step: f64, digits: usize, decimals: usize },
}

/// The plates asked for.
#[derive(Clone, Debug)]
pub struct Plates {
    /// Top, left, right, bottom.
    pub margins: [f64; 4],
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
    /// All the codes as large as the one of the longest text.
    pub same_size: bool,
}

impl Plates {
    /// Plates of this design, all the same until told otherwise.
    pub fn of<'a>(design: impl Iterator<Item = &'a Vector>) -> Self {
        let mut texts = Vec::new();
        for v in design {
            v.each(&mut |m| texts.extend(m.words().map(|words| (m.id(), words.to_string(), Fill::Same))));
        }
        Plates {
            margins: [0.0; 4],
            gaps: [0.0; 2],
            across: 1,
            down: 1,
            auto_count: true,
            data: String::new(),
            separator: Separator::Comma,
            titles: false,
            texts,
            same_size: true,
        }
    }

    /// The lines of data, and the column names (the first line's, or 1, 2, 3...).
    pub fn rows(&self) -> (Vec<String>, Vec<Vec<String>>) {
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
    fn text_of(&self, id: u64, k: usize, rows: &[Vec<String>]) -> Option<String> {
        let (_, now, fill) = self.texts.iter().find(|t| t.0 == id)?;
        Some(match fill {
            Fill::Same => now.clone(),
            Fill::Column(c) => rows.get(k).and_then(|r| r.get(*c)).cloned().unwrap_or_default(),
            Fill::Counter { start, step, digits, decimals } => counted(*start, *step, *digits, *decimals, k),
        })
    }

    /// How many plates there are: one per line of data, or as many as fit.
    pub fn count(&self, sheet: [f64; 2], plate: [f64; 2]) -> usize {
        let (_, rows) = self.rows();
        if !rows.is_empty() {
            return rows.len();
        }
        let (across, down, _) = self.layout(sheet, plate, 0);
        across * down
    }

    /// The plates of this design, laid out and their texts filled, or why they can't be; none when
    /// there's nothing to lay out.
    pub fn prepare(&self, doc: &Doc, template: &[Vector]) -> Result<Option<PlatesToAdd>, String> {
        let Some((lo, hi)) = geom::bbox(template.iter().flat_map(|v| v.paths.iter())) else { return Ok(None) };
        let plate = [hi[0] - lo[0], hi[1] - lo[1]];
        let sheet = [doc.job.width(), doc.job.height()];
        let count = self.count(sheet, plate).min(2000);
        let (_, _, spots) = self.layout(sheet, plate, count);
        let sheets_needed = spots.iter().map(|s| s.1).max().unwrap_or(0) + doc.active_sheet as usize + 1;
        if sheets_needed > u8::MAX as usize {
            return Err(tr("Too many plates for the sheets Burin can hold.").into());
        }
        let shapes = self.filled(template, lo, &spots)?;
        Ok(Some(PlatesToAdd { count, sheets_needed, shapes, spots, per_plate: template.len() }))
    }

    /// Where the plates go: how many across and down fit, and each plate's bottom-left corner and sheet.
    pub fn layout(&self, sheet: [f64; 2], plate: [f64; 2], count: usize) -> (usize, usize, Vec<(P, usize)>) {
        let [top, left, right, bottom] = self.margins;
        let fit = |room: f64, size: f64, gap: f64| if size <= 0.0 { 1 } else { (((room + gap) / (size + gap)).floor().max(0.0)) as usize };
        let (across, down) = if self.auto_count {
            (fit(sheet[0] - left - right, plate[0], self.gaps[0]).max(1), fit(sheet[1] - top - bottom, plate[1], self.gaps[1]).max(1))
        } else {
            (self.across.max(1), self.down.max(1))
        };
        let per_sheet = across * down;
        let spots = (0..count)
            .map(|k| {
                let (i, j) = ((k % per_sheet) % across, (k % per_sheet) / across);
                let x = left + i as f64 * (plate[0] + self.gaps[0]);
                let y = sheet[1] - top - plate[1] - j as f64 * (plate[1] + self.gaps[1]);
                ([x, y], k / per_sheet)
            })
            .collect();
        (across, down, spots)
    }

    /// The shapes of every plate, its texts filled and at its place: the design's bottom left goes
    /// from `from` to each of the `spots`.
    fn filled(&self, template: &[Vector], from: P, spots: &[(P, usize)]) -> Result<Vec<Vector>, String> {
        let (_, rows) = self.rows();
        let mut made = Vec::new();
        for (k, (at, _)) in spots.iter().enumerate() {
            for t in template {
                let mut v = t.clone();
                v.settle_members();
                // A text inside a group is filled in there.
                v.each_mut(&mut |m| {
                    if let Some(words) = self.text_of(m.id(), k, &rows) {
                        m.set_words(words);
                    }
                });
                v.refresh_group_paths();
                v.each_mut(&mut |m| m.shift(at[0] - from[0], at[1] - from[1]));
                if let Some(why) = wrong_code(&v) {
                    return Err(match rows.is_empty() {
                        true => tf!("Plate {}: {}", k + 1, why),
                        false => tf!("Line {} of the data: {}", k + 1 + usize::from(self.titles), why),
                    });
                }
                made.push(v);
            }
        }
        if self.same_size {
            make_one_size(&mut made, template.len());
        }
        Ok(made)
    }
}

/// Plates worked out, to add to the project.
pub struct PlatesToAdd {
    pub count: usize,
    sheets_needed: usize,
    shapes: Vec<Vector>,
    spots: Vec<(P, usize)>,
    per_plate: usize,
}

impl PlatesToAdd {
    /// Adds the plates to the project, the first in the place of the design; gives their shapes.
    pub fn add_to(self, doc: &mut Doc) -> Vec<u64> {
        while doc.sheets().count() < self.sheets_needed {
            doc.extra_sheets += 1;
        }
        let mut made = Vec::new();
        for (n, mut v) in self.shapes.into_iter().enumerate() {
            let k = n / self.per_plate;
            v.sheet = doc.active_sheet + self.spots[k].1 as u8;
            if k > 0 {
                v.set_id(doc.new_id());
            }
            made.push(v.id());
            match doc.vectors.iter_mut().find(|x| x.id() == v.id()) {
                Some(slot) if k == 0 => *slot = v,
                _ => doc.vectors.push(v),
            }
        }
        doc.pieces_mut().sort_out_copies(&made);
        made
    }
}

/// The counter's text for plate `k`.
pub fn counted(start: f64, step: f64, digits: usize, decimals: usize, k: usize) -> String {
    let v = start + step * k as f64;
    let text = format!("{:.*}", decimals, v.abs());
    let (whole, rest) = text.split_once('.').map_or((text.as_str(), None), |(a, b)| (a, Some(b)));
    let padded = format!("{}{:0>width$}", if v < 0.0 { "-" } else { "" }, whole, width = digits.max(1));
    match rest {
        Some(r) => format!("{padded}.{r}"),
        None => padded,
    }
}
