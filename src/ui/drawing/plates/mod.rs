//! Plates from data: the selected design laid out again and again on the material, in rows and
//! columns within margins, each plate's texts filled from a line of data (typed in or imported from
//! a file) or numbered in turn. For name plates, labels, tags: one design, many plates.
//! Plates that don't fit on the sheet go on more sheets.

use crate::geom::{self, P};
use crate::i18n::tr;
use crate::project::Vector;
use crate::ui::app::*;
use crate::ui::drawing::codes::series::{make_one_size, wrong_code};

mod plates_form;
#[cfg(test)]
mod tests;
mod window;

pub(crate) use plates_form::{Fill, PlatesForm};

impl App {
    pub(crate) fn open_plates(&mut self) {
        if self.selected.is_empty() {
            self.status = tr("Select the design of one plate first.").into();
            return;
        }
        self.plates = Some(PlatesForm::new(self));
    }

    /// How many plates the form makes: one per line of data, or as many as fit.
    fn plate_count(&self, f: &PlatesForm, plate: [f64; 2]) -> usize {
        let (_, rows) = f.rows();
        if !rows.is_empty() {
            return rows.len();
        }
        let (across, down, _) = layout([self.doc.job.width, self.doc.job.height], plate, f, 0);
        across * down
    }

    /// Lays the plates out and fills their texts, or says why it can't.
    pub(crate) fn make_plates(&mut self, f: &PlatesForm) -> Result<(), String> {
        let template: Vec<Vector> = self.chosen_vectors().cloned().collect();
        let Some((lo, hi)) = geom::bbox(template.iter().flat_map(|v| v.paths.iter())) else { return Ok(()) };
        let plate = [hi[0] - lo[0], hi[1] - lo[1]];
        let count = self.plate_count(f, plate).min(2000);
        let (_, _, spots) = layout([self.doc.job.width, self.doc.job.height], plate, f, count);
        let sheets_needed = spots.iter().map(|s| s.1).max().unwrap_or(0) + self.doc.active_sheet as usize + 1;
        if sheets_needed > u8::MAX as usize {
            return Err(tr("Too many plates for the sheets Burin can hold.").into());
        }
        let plates = filled_plates(f, &template, lo, &spots)?;
        self.checkpoint();
        while self.doc.sheets().count() < sheets_needed {
            self.doc.extra_sheets += 1;
        }
        let mut made = Vec::new();
        for (n, mut v) in plates.into_iter().enumerate() {
            let k = n / template.len();
            v.sheet = self.doc.active_sheet + spots[k].1 as u8;
            if k > 0 {
                v.id = self.doc.new_id();
            }
            made.push(v.id);
            match self.doc.vectors.iter_mut().find(|x| x.id == v.id) {
                Some(slot) if k == 0 => *slot = v,
                _ => self.doc.vectors.push(v),
            }
        }
        self.doc.pieces_mut().sort_out_copies(&made);
        self.selected = made;
        self.status = tn!(count, "{} plate made.", "{} plates made.", count);
        self.note_changed_shapes();
        Ok(())
    }

    /// The size of the design chosen: the plate.
    fn plate_size(&self) -> [f64; 2] {
        let template: Vec<&Vector> = self.chosen_vectors().collect();
        geom::bbox(template.iter().flat_map(|v| v.paths.iter())).map_or([0.0; 2], |(lo, hi)| [hi[0] - lo[0], hi[1] - lo[1]])
    }
}

/// The shapes of every plate, its texts filled and at its place: the design's bottom left goes
/// from `from` to each of the `spots`.
fn filled_plates(f: &PlatesForm, template: &[Vector], from: P, spots: &[(P, usize)]) -> Result<Vec<Vector>, String> {
    let (_, rows) = f.rows();
    let mut made = Vec::new();
    for (k, (at, _)) in spots.iter().enumerate() {
        for t in template {
            let mut v = t.clone();
            v.settle_members();
            // A text inside a group is filled in there.
            v.each_mut(&mut |m| {
                if let Some(words) = f.text_of(m.id, k, &rows) {
                    m.set_words(words);
                }
            });
            v.refresh_group_paths();
            v.each_mut(&mut |m| m.shift(at[0] - from[0], at[1] - from[1]));
            if let Some(why) = wrong_code(&v) {
                return Err(match rows.is_empty() {
                    true => tf!("Plate {}: {}", k + 1, why),
                    false => tf!("Line {} of the data: {}", k + 1 + usize::from(f.titles), why),
                });
            }
            made.push(v);
        }
    }
    if f.same_size {
        make_one_size(&mut made, template.len());
    }
    Ok(made)
}

/// The counter's text for plate `k`.
fn counted(start: f64, step: f64, digits: usize, decimals: usize, k: usize) -> String {
    let v = start + step * k as f64;
    let text = format!("{:.*}", decimals, v.abs());
    let (whole, rest) = text.split_once('.').map_or((text.as_str(), None), |(a, b)| (a, Some(b)));
    let padded = format!("{}{:0>width$}", if v < 0.0 { "-" } else { "" }, whole, width = digits.max(1));
    match rest {
        Some(r) => format!("{padded}.{r}"),
        None => padded,
    }
}

/// Where the plates go: how many across and down fit, and each plate's bottom-left corner and sheet.
fn layout(sheet: [f64; 2], plate: [f64; 2], f: &PlatesForm, count: usize) -> (usize, usize, Vec<(P, usize)>) {
    let [top, left, right, bottom] = f.margins;
    let fit = |room: f64, size: f64, gap: f64| if size <= 0.0 { 1 } else { (((room + gap) / (size + gap)).floor().max(0.0)) as usize };
    let (across, down) = if f.auto_count {
        (fit(sheet[0] - left - right, plate[0], f.gaps[0]).max(1), fit(sheet[1] - top - bottom, plate[1], f.gaps[1]).max(1))
    } else {
        (f.across.max(1), f.down.max(1))
    };
    let per_sheet = across * down;
    let spots = (0..count)
        .map(|k| {
            let (i, j) = ((k % per_sheet) % across, (k % per_sheet) / across);
            let x = left + i as f64 * (plate[0] + f.gaps[0]);
            let y = sheet[1] - top - plate[1] - j as f64 * (plate[1] + f.gaps[1]);
            ([x, y], k / per_sheet)
        })
        .collect();
    (across, down, spots)
}
