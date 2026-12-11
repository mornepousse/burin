//! The sheet being filled, and putting the nested parts on their sheets.

use super::company::Company;
use crate::cam::nest::Sheet;
use crate::ui::app::{App, XformForm};
use crate::ui::drawing::types::OnSheet;

/// The sheet being filled: which of the job's, and its room.
pub(super) struct Space {
    pub(super) sheet: usize,
    pub(super) room: Sheet,
}

impl App {
    /// The sheet the form asks to fill, made if it's a new one, and what's on it besides `parts`.
    pub(super) fn nest_space(&mut self, f: &XformForm, parts: &[u64]) -> Space {
        self.doc.sheets_mut().keep_active();
        let sheet = match f.nest.sheet {
            OnSheet::Number(k) if k < self.doc.sheets().count() => k,
            OnSheet::New if self.doc.sheets().count() < u8::MAX as usize => {
                let job = self.doc.job.clone();
                self.doc.sheets_mut().add(job);
                self.doc.sheets().count() - 1
            }
            _ => self.doc.active_sheet as usize,
        };
        let there = if f.nest.around {
            let mut there = Vec::new();
            for v in &self.doc.vectors {
                let same_face = !self.doc.job.two_sided || v.face == self.doc.active_face;
                if v.sheet as usize == sheet && same_face && !parts.contains(&v.id) && !v.construction {
                    there.extend(v.paths.iter().filter(|p| p.closed && p.pts.len() > 2).cloned());
                }
            }
            there
        } else {
            Vec::new()
        };
        let job = self.doc.sheets().job(sheet);
        Space { sheet, room: Sheet { w: job.width, h: job.height, there } }
    }

    /// Puts the parts on their sheets: `landed` says each one's, 0 for the sheet being filled and
    /// the others new ones after the job's last.
    pub(super) fn put_on_sheets(&mut self, landed: &[(Vec<u64>, usize)], space: &Space, company: &Company) {
        let first_new = self.doc.sheets().count();
        let more = landed.iter().map(|l| l.1).max().unwrap_or(0);
        for _ in 0..more {
            if self.doc.sheets().count() < u8::MAX as usize {
                let job = self.doc.sheets().job(space.sheet).clone();
                self.doc.sheets_mut().add(job);
            }
        }
        let last = self.doc.sheets().count() - 1;
        for (ids, s) in landed {
            let sheet = if *s == 0 { space.sheet } else { (first_new + s - 1).min(last) };
            let others = company.of(ids).1;
            if sheet != self.doc.active_sheet as usize && !others.is_empty() {
                // The other face of a sheet of another size lies elsewhere.
                let (job, to) = (&self.doc.job, self.doc.sheets().job(sheet));
                let (dx, dy) = if job.flip_around_y { (to.width - job.width, 0.0) } else { (0.0, to.height - job.height) };
                self.doc.vectors.translate(&others, dx, dy);
            }
            for v in self.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id) || others.contains(&v.id)) {
                v.sheet = sheet as u8;
            }
        }
        let away: Vec<u64> = landed.iter().filter(|(_, s)| *s > 0).flat_map(|(ids, _)| ids.iter().copied()).collect();
        self.selected.retain(|id| !away.contains(id));
        if space.sheet != self.doc.active_sheet as usize {
            let chosen = std::mem::take(&mut self.selected);
            self.show_sheet(space.sheet);
            let here: Vec<u64> = self.doc.vectors.iter().filter(|v| v.sheet as usize == space.sheet).map(|v| v.id).collect();
            self.selected = chosen.into_iter().filter(|id| here.contains(id)).collect();
        }
        self.dirty = true;
    }
}
