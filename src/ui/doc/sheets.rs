//! The sheets of a project: how many, their names, their material and where each is drawn.

use super::{Doc, Job, Units};

impl Doc {
    /// How many sheets the job has.
    pub(in crate::ui) fn sheet_count(&self) -> usize {
        1 + self.extra_sheets as usize
    }

    /// A sheet's name: the one given it, or "Sheet n".
    pub(in crate::ui) fn sheet_name(&self, k: usize) -> String {
        match self.sheet_names.get(k).map(|n| n.trim()) {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => tf!("Sheet {}", k + 1),
        }
    }

    /// A sheet's material and origin.
    pub(in crate::ui) fn sheet_job(&self, k: usize) -> &Job {
        if k == self.active_sheet as usize {
            &self.job
        } else {
            self.sheet_jobs.get(k).unwrap_or(&self.job)
        }
    }

    /// Puts the active sheet's material back in its place in `sheet_jobs`, with one place for every
    /// sheet (a sheet without one gets the active sheet's).
    pub(in crate::ui) fn keep_active_job(&mut self) {
        let n = self.sheet_count();
        self.sheet_jobs.truncate(n);
        while self.sheet_jobs.len() < n {
            self.sheet_jobs.push(self.job.clone());
        }
        self.sheet_jobs[self.active_sheet as usize] = self.job.clone();
    }

    /// The room left between sheets side by side: a twentieth of the widest, at least a little.
    fn sheet_gap(&self) -> f64 {
        let widest = (0..self.sheet_count()).map(|k| self.sheet_job(k).width).fold(0.0, f64::max);
        (widest / 20.0).max(if self.job.units == Units::Mm { 20.0 } else { 0.8 })
    }

    /// How far to the right of the active sheet sheet `k` is drawn: the sheets lie side by side, in
    /// order, along their bottom edges.
    pub(in crate::ui) fn sheet_shift(&self, k: usize) -> f64 {
        let gap = self.sheet_gap();
        let left = |k: usize| (0..k).map(|j| self.sheet_job(j).width + gap).sum::<f64>();
        left(k) - left(self.active_sheet as usize)
    }

    /// Whether a sheet's material (size, thickness, origin) is the active sheet's.
    pub(in crate::ui) fn same_material(&self, k: usize) -> bool {
        let (a, b) = (self.sheet_job(k), &self.job);
        (a.width, a.height, a.thickness, a.spoil_board, a.z_on_bed, a.datum, a.use_offset, a.offset)
            == (b.width, b.height, b.thickness, b.spoil_board, b.z_on_bed, b.datum, b.use_offset, b.offset)
    }
}
