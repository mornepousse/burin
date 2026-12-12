//! The sheets of a project: how many, their names, their material and where each is drawn.

use crate::{Job, Units};

/// The sheets, to read.
#[derive(Clone, Copy)]
pub struct Sheets<'a> {
    /// The active sheet's material and origin.
    pub(super) active_job: &'a Job,
    pub(super) active: u8,
    /// How many there are beyond the first.
    pub(super) extra: u8,
    /// Each one's material and origin; the active one's place here may be behind.
    pub(super) jobs: &'a [Job],
    pub(super) names: &'a [String],
}

impl<'a> Sheets<'a> {
    /// How many sheets the job has.
    pub fn count(self) -> usize {
        1 + self.extra as usize
    }

    /// A sheet's name: the one given it, or "Sheet n".
    pub fn name(self, k: usize) -> String {
        match self.names.get(k).map(|n| n.trim()) {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => tf!("Sheet {}", k + 1),
        }
    }

    /// A sheet's material and origin.
    pub fn job(self, k: usize) -> &'a Job {
        if k == self.active as usize {
            self.active_job
        } else {
            self.jobs.get(k).unwrap_or(self.active_job)
        }
    }

    /// The room left between sheets side by side: a twentieth of the widest, at least a little.
    fn gap(self) -> f64 {
        let widest = (0..self.count()).map(|k| self.job(k).width()).fold(0.0, f64::max);
        (widest / 20.0).max(if self.active_job.units == Units::Mm { 20.0 } else { 0.8 })
    }

    /// How far to the right of the active sheet sheet `k` is drawn: the sheets lie side by side, in
    /// order, along their bottom edges.
    pub fn shift(self, k: usize) -> f64 {
        let gap = self.gap();
        let left = |k: usize| (0..k).map(|j| self.job(j).width() + gap).sum::<f64>();
        left(k) - left(self.active as usize)
    }

    /// Whether a sheet's material (size, thickness, origin) is the active sheet's.
    pub fn same_material(self, k: usize) -> bool {
        let (a, b) = (self.job(k), self.active_job);
        (a.width(), a.height(), a.thickness(), a.spoil_board(), a.z_on_bed, a.datum, a.use_offset(), a.offset())
            == (b.width(), b.height(), b.thickness(), b.spoil_board(), b.z_on_bed, b.datum, b.use_offset(), b.offset())
    }
}

/// The sheets, to change. What is on them is the project's to move: see `Doc`.
pub struct SheetsMut<'a> {
    pub(super) active_job: &'a mut Job,
    pub(super) active: &'a mut u8,
    pub(super) extra: &'a mut u8,
    pub(super) jobs: &'a mut Vec<Job>,
    pub(super) names: &'a mut Vec<String>,
}

impl SheetsMut<'_> {
    fn count(&self) -> usize {
        1 + *self.extra as usize
    }

    /// Puts the active sheet's material back in its place in `jobs`, with one place for every
    /// sheet (a sheet without one gets the active sheet's).
    pub fn keep_active(&mut self) {
        let n = self.count();
        self.jobs.truncate(n);
        while self.jobs.len() < n {
            self.jobs.push(self.active_job.clone());
        }
        self.jobs[*self.active as usize] = self.active_job.clone();
    }

    /// Makes sheet `k` the active one, its material being the job's.
    pub fn activate(&mut self, k: usize) {
        if k >= self.count() || k == *self.active as usize {
            return;
        }
        self.keep_active();
        *self.active = k as u8;
        *self.active_job = self.jobs[k].clone();
    }

    /// Adds a sheet of this material after the others.
    pub fn add(&mut self, job: Job) {
        *self.extra += 1;
        self.jobs.push(job);
    }

    /// Takes the active sheet away; the one that takes its place becomes the active one.
    pub(super) fn remove_active(&mut self) {
        let gone = *self.active as usize;
        self.keep_active();
        self.jobs.remove(gone);
        if gone < self.names.len() {
            self.names.remove(gone);
        }
        *self.extra -= 1;
        *self.active = (*self.active).min(*self.extra);
        *self.active_job = self.jobs[*self.active as usize].clone();
    }

    /// Gives sheet `k` a name (an empty one goes back to "Sheet n").
    pub fn rename(&mut self, k: usize, name: &str) {
        while self.names.len() <= k {
            self.names.push(String::new());
        }
        self.names[k] = name.trim().to_string();
    }
}
