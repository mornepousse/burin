//! The sheets of a project: how many, their names, their material and where each is drawn.

use super::Doc;
use crate::project::{Job, Toolpath, Units, Vector};

impl Doc {
    /// How many sheets the job has.
    pub fn sheet_count(&self) -> usize {
        1 + self.extra_sheets as usize
    }

    /// A sheet's name: the one given it, or "Sheet n".
    pub fn sheet_name(&self, k: usize) -> String {
        match self.sheet_names.get(k).map(|n| n.trim()) {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => tf!("Sheet {}", k + 1),
        }
    }

    /// A sheet's material and origin.
    pub fn sheet_job(&self, k: usize) -> &Job {
        if k == self.active_sheet as usize {
            &self.job
        } else {
            self.sheet_jobs.get(k).unwrap_or(&self.job)
        }
    }

    /// Puts the active sheet's material back in its place in `sheet_jobs`, with one place for every
    /// sheet (a sheet without one gets the active sheet's).
    pub fn keep_active_job(&mut self) {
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
    pub fn sheet_shift(&self, k: usize) -> f64 {
        let gap = self.sheet_gap();
        let left = |k: usize| (0..k).map(|j| self.sheet_job(j).width + gap).sum::<f64>();
        left(k) - left(self.active_sheet as usize)
    }

    /// Whether a sheet's material (size, thickness, origin) is the active sheet's.
    pub fn same_material(&self, k: usize) -> bool {
        let (a, b) = (self.sheet_job(k), &self.job);
        (a.width, a.height, a.thickness, a.spoil_board, a.z_on_bed, a.datum, a.use_offset, a.offset)
            == (b.width, b.height, b.thickness, b.spoil_board, b.z_on_bed, b.datum, b.use_offset, b.offset)
    }

    /// Gives sheet `k` a name (an empty one goes back to "Sheet n").
    pub fn rename_sheet(&mut self, k: usize, name: &str) {
        while self.sheet_names.len() <= k {
            self.sheet_names.push(String::new());
        }
        self.sheet_names[k] = name.trim().to_string();
    }

    /// A copy of sheet `k` after the last one: its material and origin, its shapes and its
    /// toolpaths (which work on the copied shapes). Its number.
    pub fn duplicate_sheet(&mut self, k: usize) -> usize {
        self.keep_active_job();
        let new = self.sheet_count() as u8;
        let job = self.sheet_job(k).clone();
        let ids = self.copy_sheet_shapes(k, new);
        self.copy_sheet_toolpaths(k, new, &ids);
        self.extra_sheets += 1;
        self.sheet_jobs.push(job);
        let name = tf!("{} (copy)", self.sheet_name(k));
        while self.sheet_names.len() < new as usize {
            self.sheet_names.push(String::new());
        }
        self.sheet_names.push(name);
        new as usize
    }

    /// Copies the shapes of sheet `k` onto sheet `new`, with new ids for the shapes (and what
    /// groups hold), and new pieces, so nothing is shared. Returns each shape's new id by its old one.
    fn copy_sheet_shapes(&mut self, k: usize, new: u8) -> std::collections::HashMap<u64, u64> {
        let mut ids: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
        let mut pieces: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
        let mut copies: Vec<Vector> = Vec::new();
        for v in self.vectors.clone().into_iter().filter(|v| v.sheet as usize == k) {
            let mut c = v;
            c.each_mut(&mut |m: &mut Vector| {
                let id = self.next_id;
                self.next_id += 1;
                ids.insert(m.id, id);
                m.id = id;
                m.sheet = new;
                if let Some(p) = m.piece {
                    let fresh = *pieces.entry(p).or_insert_with(|| {
                        let id = self.next_id;
                        self.next_id += 1;
                        id
                    });
                    m.piece = Some(fresh);
                }
            });
            copies.push(c);
        }
        for (old, fresh) in &pieces {
            if let Some(name) = self.piece_names.get(old).cloned() {
                self.piece_names.insert(*fresh, name);
            }
        }
        self.vectors.extend(copies);
        ids
    }

    /// Copies the toolpaths of sheet `k` onto sheet `new`, working on the copied shapes.
    fn copy_sheet_toolpaths(&mut self, k: usize, new: u8, ids: &std::collections::HashMap<u64, u64>) {
        let toolpaths: Vec<Toolpath> = self
            .toolpaths
            .iter()
            .filter(|t| t.sheet as usize == k)
            .cloned()
            .map(|mut t| {
                t.sheet = new;
                t.op.source = t.op.source.iter().map(|id| *ids.get(id).unwrap_or(id)).collect();
                t
            })
            .collect();
        self.toolpaths.extend(toolpaths);
    }

    /// Makes sheet `k` the active one without touching the view or what is chosen: for working
    /// something out on each sheet in turn.
    pub fn swap_to_sheet(&mut self, k: usize) {
        if k >= self.sheet_count() || k == self.active_sheet as usize {
            return;
        }
        self.keep_active_job();
        self.active_sheet = k as u8;
        self.job = self.sheet_jobs[k].clone();
    }
}
