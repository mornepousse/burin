//! The carve preview: stepping the simulated cut through the toolpaths, rewinding, finishing, and previewing both sides of a two-sided job.

use crate::cam::toolpath::{self};
use crate::model3d::relief::{self, Sim, ToolKind};
use crate::project::Toolpath;
use crate::ui::app::*;

impl App {
    // ----- Carve preview -----

    pub(crate) fn preview(&mut self, queue: Vec<usize>) {
        if queue.is_empty() {
            self.work.notices.status = crate::i18n::tr("Create a toolpath first.").into();
            return;
        }
        // A toolpath made before the material got thinner would go through it now.
        self.warn_if_too_deep(&queue);
        self.model3d.surface.preview_started = Some(crate::platform::Instant::now());
        self.model3d.surface.preview_seconds = None;
        self.model3d.carve.undo = self.model3d.carve.sim.clone();
        self.ensure_sim();
        // Optimised groups carve in the order the machine file cuts them.
        let chosen: Vec<&Toolpath> = queue.iter().filter_map(|i| self.work.doc.toolpaths.get(*i)).collect();
        let staged: Vec<(usize, Toolpath)> = self
            .optimized_with_origin(&chosen)
            .map(|list| list.into_iter().map(|(o, t)| (queue.get(o).copied().unwrap_or(o), t)).collect())
            .unwrap_or_default();
        let queue = if staged.is_empty() { queue } else { (0..staged.len()).collect() };
        self.model3d.carve.anim = Anim { queue, at: 0, step: 0, playing: true, tool_at: None, rush: false, staged };
        self.layout.view3d = true;
        if !self.model3d.carve.animate {
            self.rush_preview();
        }
    }

    /// How many points the carve preview uses: fine enough for the job's smallest tool to look like
    /// itself, however big the sheet, up to what a modest computer can hold.
    pub(crate) fn sim_points(&self) -> usize {
        let j = &self.work.doc.job;
        let finest = self
            .work
            .doc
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
        let wanted = if finest == f64::MAX { 0.0 } else { j.width * j.height / (finest * finest) };
        (wanted.ceil() as usize).clamp(1_000_000, self.model3d.surface.quality.most_points())
    }

    fn ensure_sim(&mut self) {
        if self.model3d.carve.sim.is_none() {
            let points = self.sim_points();
            let j = &self.work.doc.job;
            let sim = Sim::new(j.width, j.height, j.thickness, points);
            self.model3d.carve.tag = vec![255; sim.grid.data.len()];
            self.model3d.carve.sim = Some(sim);
        }
    }

    /// Chooses how much the 3D view may use, and remembers it for next time. A carve already made
    /// keeps its points until it's reset; only its picture changes.
    pub(crate) fn set_quality3d(&mut self, quality: Quality3d) {
        self.model3d.surface.quality = quality;
        crate::ui::settings::write("3d-quality.txt", quality.name());
    }

    pub(crate) fn reset_preview(&mut self) {
        self.model3d.carve.sim = None;
        self.model3d.carve.undo = None;
        self.model3d.carve.floor = None;
        self.model3d.carve.anim = Anim::default();
        self.bump_surface();
    }

    pub(crate) fn undo_preview(&mut self) {
        self.model3d.carve.sim = self.model3d.carve.undo.take();
        self.model3d.carve.anim = Anim::default();
        self.bump_surface();
    }

    pub(super) fn rewind_preview(&mut self) {
        let queue = std::mem::take(&mut self.model3d.carve.anim.queue);
        let staged = std::mem::take(&mut self.model3d.carve.anim.staged);
        self.model3d.carve.sim = self.model3d.carve.undo.clone();
        self.model3d.carve.tag.clear();
        if let Some(s) = &self.model3d.carve.sim {
            self.model3d.carve.tag = vec![255; s.grid.data.len()];
        }
        self.ensure_sim();
        self.model3d.carve.anim = Anim { queue, at: 0, step: 0, playing: false, tool_at: None, rush: false, staged };
        self.bump_surface();
    }

    /// Goes to the end of the carve: at once for the tests, otherwise a little at each frame.
    pub(crate) fn rush_preview(&mut self) {
        if self.model3d.surface.in_background {
            self.model3d.carve.anim.playing = true;
            self.model3d.carve.anim.rush = true;
        } else {
            self.finish_preview();
        }
    }

    /// Carves only this share (0 to 1) of the moves of the preview just started, and stops there
    /// with the tool where it got to: for pictures of the carving under way (the website's).
    pub(crate) fn carve_share(&mut self, share: f64) {
        let total: usize =
            self.model3d.carve.anim.queue.iter().filter_map(|i| self.queued(*i)).map(|t| toolpath::working_moves(&t.moves).len()).sum();
        let target = ((total as f64) * share.clamp(0.0, 1.0)).round() as usize;
        self.model3d.carve.anim.playing = true;
        if target > 0 {
            self.advance_preview(target);
        }
        self.model3d.carve.anim.playing = false;
        self.bump_surface();
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// Carries the preview on to this share (0 to 1) of its moves, from wherever it is, and stops
    /// there with the tool shown: for a series of pictures of the carving under way.
    pub(crate) fn carve_to(&mut self, share: f64) {
        let counts: Vec<usize> =
            self.model3d.carve.anim.queue.iter().map(|i| self.queued(*i).map_or(0, |t| toolpath::working_moves(&t.moves).len())).collect();
        let total: usize = counts.iter().sum();
        let done: usize = counts.iter().take(self.model3d.carve.anim.at).sum::<usize>() + self.model3d.carve.anim.step;
        let target = ((total as f64) * share.clamp(0.0, 1.0)).round() as usize;
        if target > done {
            self.model3d.carve.anim.playing = true;
            self.advance_preview(target - done);
            self.model3d.carve.anim.playing = false;
            self.bump_surface();
        }
    }

    pub(crate) fn finish_preview(&mut self) {
        self.model3d.carve.anim.playing = true;
        while self.advance_preview(usize::MAX) {}
        self.bump_surface();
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
        let points = self.sim_points();
        let j = self.work.doc.job.clone();
        let mut under = Sim::new(j.width, j.height, j.thickness, points);
        for &i in &bottom {
            let tp = &self.work.doc.toolpaths[i];
            let moves = toolpath::working_moves(&tp.moves);
            let tool = &tp.op.tool;
            let cutter = relief::Cutter::new(tool.kind, tool.dia, tool.angle, under.grid.cell);
            for w in moves.windows(2) {
                if !w[1].rapid && (w[0].p[2] < 0.0 || w[1].p[2] < 0.0) {
                    under.cut_move(&cutter, &mut [], w[0].p, w[1].p, 0);
                }
            }
        }
        self.model3d.carve.sim = None;
        self.model3d.carve.floor = Some(under);
        // The Multi-Sided View is turned on when this is done.
        self.model3d.carve.multi_sided = true;
        if top.is_empty() {
            self.ensure_sim();
            self.join_sides();
            self.layout.view3d = true;
            self.bump_surface();
        } else {
            self.preview(top);
        }
    }

    /// Takes away the material wherever the bottom side's carve reaches up to the top side's.
    fn join_sides(&mut self) {
        let (Some(sim), Some(under)) = (self.model3d.carve.sim.as_mut(), self.model3d.carve.floor.as_ref()) else { return };
        let (w, h, around_y) = (self.work.doc.job.width, self.work.doc.job.height, self.work.doc.job.flip_around_y);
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
    pub(crate) fn advance_preview(&mut self, budget: usize) -> bool {
        if self.model3d.carve.sim.is_none() {
            return false;
        }
        let more = self.advance_cuts(budget);
        if !more && self.model3d.carve.floor.is_some() {
            self.join_sides();
        }
        more
    }

    fn advance_cuts(&mut self, budget: usize) -> bool {
        let Some(sim) = self.model3d.carve.sim.as_mut() else { return false };
        let mut left = budget;
        while left > 0 {
            let Some(&index) = self.model3d.carve.anim.queue.get(self.model3d.carve.anim.at) else {
                self.model3d.carve.anim.playing = false;
                self.model3d.carve.anim.tool_at = None;
                return false;
            };
            let origin = if self.model3d.carve.anim.staged.is_empty() {
                index
            } else {
                self.model3d.carve.anim.staged.get(index).map_or(index, |(o, _)| *o)
            };
            let tp = if self.model3d.carve.anim.staged.is_empty() {
                self.work.doc.toolpaths.get(index)
            } else {
                self.model3d.carve.anim.staged.get(index).map(|(_, t)| t)
            };
            let Some(tp) = tp else {
                self.model3d.carve.anim.at += 1;
                continue;
            };
            let all_moves = tp.moves.clone();
            let moves = toolpath::working_moves(&all_moves);
            let tool = &tp.op.tool;
            let cutter = relief::Cutter::new(tool.kind, tool.dia, tool.angle, sim.grid.cell);
            let tag = origin.min(254) as u8;
            let end = self.model3d.carve.anim.step.saturating_add(left).min(moves.len());
            let from = self.model3d.carve.anim.step.max(1);
            for i in from..end {
                let (a, b) = (moves[i - 1], moves[i]);
                if !b.rapid && (a.p[2] < 0.0 || b.p[2] < 0.0) {
                    sim.cut_move(&cutter, &mut self.model3d.carve.tag, a.p, b.p, tag);
                }
            }
            left -= (end - self.model3d.carve.anim.step.min(end)).max(1).min(left);
            self.model3d.carve.anim.step = end;
            if end >= moves.len() {
                self.model3d.carve.anim.at += 1;
                self.model3d.carve.anim.step = 0;
                self.model3d.carve.anim.tool_at = None;
            } else {
                self.model3d.carve.anim.tool_at = Some((moves[end.saturating_sub(1)].p, origin));
                return true;
            }
        }
        self.model3d.carve.anim.at < self.model3d.carve.anim.queue.len()
    }
}
