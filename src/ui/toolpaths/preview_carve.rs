//! The carve preview: stepping the simulated cut through the toolpaths, rewinding, finishing, and previewing both sides of a two-sided job.

use crate::cam::toolpath::{self};
use crate::model3d::relief::{self, Sim, ToolKind};
use crate::project::{Doc, Job, Toolpath};
use crate::ui::app::*;
use crate::ui::toolpaths::opdialogs;

impl View3d {
    /// How many points the carve preview uses: fine enough for the job's smallest tool to look like
    /// itself, however big the sheet, up to what a modest computer can hold.
    pub(crate) fn sim_points(&self, doc: &Doc) -> usize {
        let j = &doc.job;
        let finest = doc
            .toolpaths
            .iter()
            .map(|t| {
                let tool = &t.op.tool;
                // A V-bit's point is far finer than its width.
                let per_tool = if matches!(tool.kind, ToolKind::VBit | ToolKind::Engraving) { 32.0 } else { 8.0 };
                tool.dia / per_tool
            })
            .filter(|c| *c > 0.0)
            .fold(f64::MAX, f64::min);
        let wanted = if finest == f64::MAX { 0.0 } else { j.width() * j.height() / (finest * finest) };
        (wanted.ceil() as usize).clamp(1_000_000, self.surface.quality.most_points())
    }

    fn ensure_sim(&mut self, doc: &Doc) {
        if self.carve.sim.is_none() {
            let points = self.sim_points(doc);
            let j = &doc.job;
            let sim = Sim::new(j.width(), j.height(), j.thickness(), points);
            self.carve.tag = vec![255; sim.grid.data.len()];
            self.carve.sim = Some(sim);
        }
    }

    pub(super) fn rewind_preview(&mut self, doc: &Doc) {
        let queue = std::mem::take(&mut self.carve.anim.queue);
        let staged = std::mem::take(&mut self.carve.anim.staged);
        self.carve.sim = self.carve.undo.clone();
        self.carve.tag.clear();
        if let Some(s) = &self.carve.sim {
            self.carve.tag = vec![255; s.grid.data.len()];
        }
        self.ensure_sim(doc);
        self.carve.anim = Anim { queue, at: 0, step: 0, playing: false, tool_at: None, rush: false, staged };
        self.bump_surface();
    }

    /// Goes to the end of the carve: at once for the tests, otherwise a little at each frame.
    pub(crate) fn rush_preview(&mut self, doc: &Doc) {
        if self.surface.in_background {
            self.carve.anim.playing = true;
            self.carve.anim.rush = true;
        } else {
            self.finish_preview(doc);
        }
    }

    /// Carves only this share (0 to 1) of the moves of the preview just started, and stops there
    /// with the tool where it got to: for pictures of the carving under way (the website's).
    pub(crate) fn carve_share(&mut self, doc: &Doc, share: f64) {
        let total: usize = self
            .carve
            .anim
            .queue
            .iter()
            .filter_map(|i| self.carve.anim.queued(doc, *i))
            .map(|t| toolpath::working_moves(t.moves()).len())
            .sum();
        let target = ((total as f64) * share.clamp(0.0, 1.0)).round() as usize;
        self.carve.anim.playing = true;
        if target > 0 {
            self.carve.advance_preview(doc, target);
        }
        self.carve.anim.playing = false;
        self.bump_surface();
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// Carries the preview on to this share (0 to 1) of its moves, from wherever it is, and stops
    /// there with the tool shown: for a series of pictures of the carving under way.
    pub(crate) fn carve_to(&mut self, doc: &Doc, share: f64) {
        let counts: Vec<usize> = self
            .carve
            .anim
            .queue
            .iter()
            .map(|i| self.carve.anim.queued(doc, *i).map_or(0, |t| toolpath::working_moves(t.moves()).len()))
            .collect();
        let total: usize = counts.iter().sum();
        let done: usize = counts.iter().take(self.carve.anim.at).sum::<usize>() + self.carve.anim.step;
        let target = ((total as f64) * share.clamp(0.0, 1.0)).round() as usize;
        if target > done {
            self.carve.anim.playing = true;
            self.carve.advance_preview(doc, target - done);
            self.carve.anim.playing = false;
            self.bump_surface();
        }
    }

    pub(crate) fn finish_preview(&mut self, doc: &Doc) {
        self.carve.anim.playing = true;
        while self.carve.advance_preview(doc, usize::MAX) {}
        self.bump_surface();
    }
}

impl CarveState {
    /// Takes away the material wherever the bottom side's carve reaches up to the top side's.
    fn join_sides(&mut self, job: &Job) {
        let (Some(sim), Some(under)) = (self.sim.as_mut(), self.floor.as_ref()) else { return };
        let (w, h, around_y) = (job.width(), job.height(), job.flip_around_y);
        let t = sim.thickness;
        let (nx, ny, cell) = (sim.grid.nx, sim.grid.ny, sim.grid.cell);
        for iy in 0..ny {
            for ix in 0..nx {
                let (x, y) = (ix as f64 * cell, iy as f64 * cell);
                // Where this spot is on the other side once the block is turned over (the same
                // either way: turning over twice puts everything back).
                let (bx, by) = if around_y { (w - x, y) } else { (x, h - y) };
                let floor = -t - under.grid.sample(bx, by);
                let i = iy * nx + ix;
                if under.grid.sample(bx, by) < -1e-4 && sim.grid.data[i] <= floor + 1e-4 {
                    sim.grid.data[i] = -t;
                    sim.walls[i] = relief::LEVEL;
                }
            }
        }
    }

    /// Cuts up to `budget` moves; returns true while more remain.
    pub(crate) fn advance_preview(&mut self, doc: &Doc, budget: usize) -> bool {
        if self.sim.is_none() {
            return false;
        }
        let more = self.advance_cuts(doc, budget);
        if !more && self.floor.is_some() {
            self.join_sides(&doc.job);
        }
        more
    }

    fn advance_cuts(&mut self, doc: &Doc, budget: usize) -> bool {
        let Some(sim) = self.sim.as_mut() else { return false };
        let mut left = budget;
        while left > 0 {
            let Some(&index) = self.anim.queue.get(self.anim.at) else {
                self.anim.playing = false;
                self.anim.tool_at = None;
                return false;
            };
            let origin = if self.anim.staged.is_empty() { index } else { self.anim.staged.get(index).map_or(index, |(o, _)| *o) };
            let Some(tp) = self.anim.queued(doc, index) else {
                self.anim.at += 1;
                continue;
            };
            let all_moves = tp.moves().clone();
            let moves = toolpath::working_moves(&all_moves);
            let tool = &tp.op.tool;
            let cutter = relief::Cutter::new(tool.kind, tool.dia, tool.angle, sim.grid.cell);
            let tag = origin.min(254) as u8;
            let end = self.anim.step.saturating_add(left).min(moves.len());
            let from = self.anim.step.max(1);
            for i in from..end {
                let (a, b) = (moves[i - 1], moves[i]);
                if !b.rapid && (a.p[2] < 0.0 || b.p[2] < 0.0) {
                    sim.cut_move(&cutter, &mut self.tag, a.p, b.p, tag);
                }
            }
            left -= (end - self.anim.step.min(end)).max(1).min(left);
            self.anim.step = end;
            if end >= moves.len() {
                self.anim.at += 1;
                self.anim.step = 0;
                self.anim.tool_at = None;
            } else {
                self.anim.tool_at = Some((moves[end.saturating_sub(1)].p, origin));
                return true;
            }
        }
        self.anim.at < self.anim.queue.len()
    }
}

impl Anim {
    /// The toolpath at this place of the queue.
    pub(in crate::ui) fn queued<'a>(&'a self, doc: &'a Doc, i: usize) -> Option<&'a Toolpath> {
        if self.staged.is_empty() {
            doc.toolpaths.get(i)
        } else {
            self.staged.get(i).map(|(_, t)| t)
        }
    }
}

impl App {
    pub(crate) fn preview(&mut self, queue: Vec<usize>) {
        if queue.is_empty() {
            self.work.notices.status = crate::i18n::tr("Create a toolpath first.").into();
            return;
        }
        // A toolpath made before the material got thinner would go through it now.
        opdialogs::warn_if_too_deep(&mut self.work, &queue);
        self.model3d.view.surface.preview_started = Some(crate::platform::Instant::now());
        self.model3d.view.surface.preview_seconds = None;
        self.model3d.view.carve.undo = self.model3d.view.carve.sim.clone();
        self.model3d.view.ensure_sim(&self.work.doc);
        // Optimised groups carve in the order the machine file cuts them.
        let chosen: Vec<&Toolpath> = queue.iter().filter_map(|i| self.work.doc.toolpaths.get(*i)).collect();
        let staged: Vec<(usize, Toolpath)> = self
            .machining
            .machine_files
            .optimized_with_origin(&self.work.doc, &chosen)
            .map(|list| list.into_iter().map(|(o, t)| (queue.get(o).copied().unwrap_or(o), t)).collect())
            .unwrap_or_default();
        let queue = if staged.is_empty() { queue } else { (0..staged.len()).collect() };
        self.model3d.view.carve.anim = Anim { queue, at: 0, step: 0, playing: true, tool_at: None, rush: false, staged };
        self.layout.view3d = true;
        if !self.model3d.view.carve.animate {
            self.model3d.view.rush_preview(&self.work.doc);
        }
    }

    /// Preview All Sides: every toolpath, shown or not, the active side's first and
    /// then the other side's, and the active side is the one looked at afterwards. Here the active
    /// side's toolpaths carve as usual and the other side's carve a block of their own, as seen from
    /// that side. Turned over the way the job flips, wherever the two meet the material is gone, so
    /// what shows is the active side with every hole that goes right through.
    pub(crate) fn preview_all_sides(&mut self) {
        let face = self.work.doc.active_face;
        let top: Vec<usize> = (0..self.work.doc.toolpaths.len()).filter(|&i| self.work.doc.toolpaths[i].face == face).collect();
        let bottom: Vec<usize> = (0..self.work.doc.toolpaths.len()).filter(|&i| self.work.doc.toolpaths[i].face != face).collect();
        if top.is_empty() && bottom.is_empty() {
            self.work.notices.status = crate::i18n::tr("Create a toolpath first.").into();
            return;
        }
        let points = self.model3d.view.sim_points(&self.work.doc);
        let j = self.work.doc.job.clone();
        let mut under = Sim::new(j.width(), j.height(), j.thickness(), points);
        for &i in &bottom {
            let tp = &self.work.doc.toolpaths[i];
            let moves = toolpath::working_moves(tp.moves());
            let tool = &tp.op.tool;
            let cutter = relief::Cutter::new(tool.kind, tool.dia, tool.angle, under.grid.cell);
            for w in moves.windows(2) {
                if !w[1].rapid && (w[0].p[2] < 0.0 || w[1].p[2] < 0.0) {
                    under.cut_move(&cutter, &mut [], w[0].p, w[1].p, 0);
                }
            }
        }
        self.model3d.view.carve.sim = None;
        self.model3d.view.carve.floor = Some(under);
        // The Multi-Sided View is turned on when this is done.
        self.model3d.view.carve.multi_sided = true;
        if top.is_empty() {
            self.model3d.view.ensure_sim(&self.work.doc);
            self.model3d.view.carve.join_sides(&self.work.doc.job);
            self.layout.view3d = true;
            self.model3d.view.bump_surface();
        } else {
            self.preview(top);
        }
    }
}
