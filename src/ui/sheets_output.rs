//! Sheets (show, add, delete, move shapes and toolpaths between them), machining time estimates, and writing the machine file text for the toolpaths.

use crate::cam::toolpath::{self, Move};
use crate::geom::P;
use crate::ui::app::*;

type MovesWithArcs = (Vec<Move>, Option<Vec<crate::arcs::Step>>, Option<toolpath::SlowMoves>);
/// A toolpath's moves as they go in a machine file, and its exact arcs when it keeps them.
type MovesAndArcs = (Vec<Move>, Option<Vec<crate::arcs::Step>>);

impl App {
    /// Shows another sheet; what was chosen on the one before is let go.
    pub(super) fn show_sheet(&mut self, sheet: usize) {
        let sheet = sheet.min(self.doc.sheet_count() - 1) as u8;
        if sheet != self.doc.active_sheet {
            // The view stays put: the sheet shown is where it was drawn greyed.
            let shift = self.doc.sheet_shift(sheet as usize);
            self.view2d.origin.x += shift as f32 * self.view2d.scale;
            self.doc.keep_active_job();
            self.doc.active_sheet = sheet;
            self.doc.job = self.doc.sheet_jobs[sheet as usize].clone();
            self.selected.clear();
            self.selected_comp = None;
            self.selected_tp = self.doc.toolpaths.iter().position(|t| self.doc.toolpath_on_side(t));
            self.reset_preview();
            // The 3D view shows this sheet's board and cuts.
            self.model_dirty = true;
            self.carve.sim = None;
            self.bump_surface();
        }
    }

    /// Adds a sheet of the job's size after the others and shows it, naming it
    /// "Sheet %d".
    pub(super) fn add_sheet(&mut self) {
        if self.doc.sheet_count() >= u8::MAX as usize {
            return;
        }
        self.checkpoint();
        // The new sheet starts with the material and origin of the one showing.
        self.doc.keep_active_job();
        self.doc.extra_sheets += 1;
        self.doc.sheet_jobs.push(self.doc.job.clone());
        self.show_sheet(self.doc.sheet_count() - 1);
        // A view that follows the sheets takes in the new one too.
        if self.view2d.auto_fit {
            self.view2d.rect = egui::Rect::NOTHING;
        }
        self.dirty = true;
    }

    /// Removes the sheet showing, with its shapes and toolpaths; the sheets after it move up one.
    pub(super) fn delete_sheet(&mut self) {
        if self.doc.sheet_count() < 2 {
            return;
        }
        self.checkpoint();
        let gone = self.doc.active_sheet;
        self.doc.keep_active_job();
        self.doc.sheet_jobs.remove(gone as usize);
        if (gone as usize) < self.doc.sheet_names.len() {
            self.doc.sheet_names.remove(gone as usize);
        }
        self.doc.vectors.retain(|v| v.sheet != gone);
        self.doc.toolpaths.retain(|t| t.sheet != gone);
        for v in &mut self.doc.vectors {
            if v.sheet > gone {
                v.sheet -= 1;
            }
        }
        for t in &mut self.doc.toolpaths {
            if t.sheet > gone {
                t.sheet -= 1;
            }
        }
        self.doc.extra_sheets -= 1;
        self.doc.active_sheet = gone.min(self.doc.extra_sheets);
        self.doc.job = self.doc.sheet_jobs[self.doc.active_sheet as usize].clone();
        self.selected.clear();
        self.reset_preview();
        if self.view2d.auto_fit {
            self.view2d.rect = egui::Rect::NOTHING;
        }
        self.dirty = true;
    }

    /// Moves the chosen shapes to another sheet, keeping where they are on it.
    pub(super) fn move_selected_to_sheet(&mut self, sheet: usize) {
        if self.selected.is_empty() || sheet >= self.doc.sheet_count() || sheet == self.doc.active_sheet as usize {
            return;
        }
        self.checkpoint();
        let chosen = self.selected.clone();
        for v in self.doc.vectors.iter_mut().filter(|v| chosen.contains(&v.id)) {
            v.sheet = sheet as u8;
        }
        self.selected.clear();
        self.dirty = true;
    }

    /// Moves toolpath `i` to another sheet, out of its group (a group stays on its sheet). On a
    /// sheet whose material differs its moves are behind: Recalculate works them out there.
    pub(super) fn move_toolpath_to_sheet(&mut self, i: usize, sheet: usize) {
        if i >= self.doc.toolpaths.len() || sheet >= self.doc.sheet_count() || self.doc.toolpaths[i].sheet as usize == sheet {
            return;
        }
        self.checkpoint();
        let from = self.doc.toolpaths[i].sheet as usize;
        let t = &mut self.doc.toolpaths[i];
        t.sheet = sheet as u8;
        t.group = None;
        let name = t.op.name.clone();
        let same = serde_json::to_string(self.doc.sheet_job(from)).ok() == serde_json::to_string(self.doc.sheet_job(sheet)).ok();
        self.selected_tp = None;
        self.status = if same {
            tf!("{} moved to {}.", name, self.doc.sheet_name(sheet))
        } else {
            tf!("{} moved to {}, whose material differs: recalculate it there before saving.", name, self.doc.sheet_name(sheet))
        };
        self.dirty = true;
    }

    /// Moves toolpath `i` to the other face of a two-sided job, out of its group. Each face is
    /// drawn as seen from its own side, so the moves stay where they are on the screen.
    pub(super) fn move_toolpath_to_other_face(&mut self, i: usize) {
        if i >= self.doc.toolpaths.len() || !self.doc.job.two_sided {
            return;
        }
        self.checkpoint();
        let t = &mut self.doc.toolpaths[i];
        t.face = 1 - t.face.min(1);
        t.group = None;
        let (name, face) = (t.op.name.clone(), t.face);
        self.selected_tp = None;
        self.status = if face == 0 { tf!("{} moved to the top face.", name) } else { tf!("{} moved to the bottom face.", name) };
        self.dirty = true;
    }

    /// A toolpath's machining time, counting the slower corners when they're asked for.
    pub(super) fn toolpath_seconds(&self, t: &Toolpath, rapid: f64) -> f64 {
        // Fast moves go round the no-go zones, as the machine does.
        let round = self.moves_round_zones(&t.moves, t.op.tool.dia);
        let moves = toolpath::working_moves(&round);
        // The moves are in the job's units: the tool's rates too.
        let tool = &t.op.tool.in_units(self.doc.job.units == Units::Mm);
        // The machine in use: its own fast moves, fastest cut and acceleration, in the job's units.
        if let Some((rapid, max_feed, accel)) = self.machine_rates() {
            let seconds = if self.output.corner_slow && t.kept_steps.is_none() {
                let (split, slow) = toolpath::slow_corners(moves, tool.dia, self.output.corner_share, toolpath::CORNER_REACH);
                toolpath::estimate_moving(&split, tool, rapid, max_feed, accel, t.op.dwell, Some(&slow))
            } else {
                toolpath::estimate_moving(moves, tool, rapid, max_feed, accel, t.op.dwell, None)
            };
            return seconds;
        }
        if self.output.corner_slow && t.kept_steps.is_none() {
            let (split, slow) = toolpath::slow_corners(moves, tool.dia, self.output.corner_share, toolpath::CORNER_REACH);
            return toolpath::estimate_with(&split, tool, rapid, t.op.dwell, Some(&slow));
        }
        toolpath::estimate_seconds(moves, tool, rapid, t.op.dwell)
    }

    /// The fast moves' rate for the usual estimate, in the job's units a minute.
    pub(super) fn usual_rapid(&self) -> f64 {
        if self.doc.job.units == Units::Inches {
            toolpath::RAPID_RATE_MM / 25.4
        } else {
            toolpath::RAPID_RATE_MM
        }
    }

    /// The machine in use's fast moves and fastest cut (a minute) and its acceleration (a second
    /// squared), in the job's units; None without a machine, or one whose fast moves aren't given.
    pub(super) fn machine_rates(&self) -> Option<(f64, f64, f64)> {
        let m = self.machine_in_use().filter(|m| m.rapid > 0.0)?;
        let k = if self.doc.job.units == Units::Inches { 1.0 / 25.4 } else { 1.0 };
        Some((m.rapid * k, m.max_feed * k, m.accel * k))
    }

    /// How the machine file places a point of the job: less the origin, raised by `z_shift`, times
    /// the scale, as every writer does.
    pub(super) fn output_space(&self) -> (P, f64, f64) {
        let j = &self.doc.job;
        let job_metric = j.units == Units::Mm;
        let scale = if let Some(def) = self.post_def(self.posts.index) {
            match (job_metric, def.metric.unwrap_or(job_metric)) {
                (true, false) => 1.0 / 25.4,
                (false, true) => 25.4,
                _ => 1.0,
            }
        } else if self.is_planetcnc() {
            if job_metric {
                1.0
            } else {
                25.4
            }
        } else {
            let (_, _, metric) = toolpath::POSTS[self.posts.index.min(toolpath::POSTS.len() - 1)];
            match (job_metric, metric) {
                (true, false) => 1.0 / 25.4,
                (false, true) => 25.4,
                _ => 1.0,
            }
        };
        (j.origin(), if j.z_on_bed { j.thickness } else { 0.0 }, scale)
    }

    /// The machine file's text for these toolpaths.
    pub(super) fn gcode_from(&self, chosen: &[&Toolpath], file_name: &str) -> Option<String> {
        if chosen.is_empty() {
            return None;
        }
        // Groups to optimise go in the file in their shortest order (not when starting again
        // from a cut, which follows the toolpaths as they are).
        let optimised = if self.resume.from.is_none() { self.optimized_for_output(chosen) } else { None };
        let refs: Vec<&Toolpath> = match &optimised {
            Some(list) => list.iter().collect(),
            None => chosen.to_vec(),
        };
        let chosen = refs.as_slice();
        let machine = self.doc.machine_on_job();
        let routes = self.routes_in_file(chosen, machine);
        let routes = self.routes_round_no_go(chosen, routes);
        let routes = self.routes_slowed_at_corners(chosen, routes);
        let items = post_paths(chosen, &routes);
        if let Some(def) = self.post_def(self.posts.index) {
            return Some(self.post_processor_text(def, &items, machine, file_name));
        }
        if self.is_planetcnc() {
            return Some(self.planetcnc_text(chosen, file_name));
        }
        Some(self.own_gcode_text(&items, machine))
    }

    /// Each toolpath's moves as they go in the file, with the trips to and from the home position.
    fn routes_in_file(&self, chosen: &[&Toolpath], machine: toolpath::Machine) -> Vec<MovesAndArcs> {
        // A post processor file sends the machine home itself, in its header and footer if it wants to.
        let own_format = self.posts.index < toolpath::POSTS.len();
        // Burin's own G-code changes tools at the home position: the trip there is part of the
        // route, so that it goes round the no-go zones like every other fast move.
        let tool_changes_after = |k: usize| chosen.get(k + 1).is_some_and(|next| next.op.tool != chosen[k].op.tool);
        chosen
            .iter()
            .enumerate()
            .map(|(k, t)| {
                toolpath::route_in_file(
                    &t.moves,
                    t.kept_steps.as_ref().map(|s| s.as_slice()),
                    machine.home(),
                    own_format && k == 0,
                    own_format && (k + 1 == chosen.len() || tool_changes_after(k)),
                )
            })
            .collect()
    }

    /// Fast moves go round the no-go zones: within each toolpath, and from one toolpath to the
    /// next, clear of the larger of the two tools. Paths kept as exact arcs stay as they are.
    fn routes_round_no_go(&self, chosen: &[&Toolpath], routes: Vec<MovesAndArcs>) -> Vec<MovesAndArcs> {
        let mut routes = routes;
        if !self.doc.no_go.is_empty() {
            for k in 0..routes.len() {
                if routes[k].1.is_some() {
                    continue;
                }
                let dia = chosen[k].op.tool.dia.max(if k > 0 { chosen[k - 1].op.tool.dia } else { 0.0 });
                let loops = self.zone_loops(dia);
                let mut moves = crate::ui::toolpaths::nogo::detour(&routes[k].0, &loops);
                if let (Some(prev), Some(first)) = (k.checked_sub(1).and_then(|j| routes[j].0.last().copied()), moves.first().copied()) {
                    if first.rapid {
                        let z = prev.p[2].max(first.p[2]);
                        let link: Vec<Move> =
                            crate::ui::toolpaths::nogo::way_round([prev.p[0], prev.p[1]], [first.p[0], first.p[1]], &loops)
                                .into_iter()
                                .map(|q| Move { p: [q[0], q[1], z], rapid: true, join: false })
                                .collect();
                        moves.splice(0..0, link);
                    }
                }
                routes[k].0 = moves;
            }
        }
        routes
    }

    /// Slower near tight corners, when asked: the moves there are split off first. Paths that
    /// keep exact arcs from another program's file stay as they are.
    fn routes_slowed_at_corners(&self, chosen: &[&Toolpath], routes: Vec<MovesAndArcs>) -> Vec<MovesWithArcs> {
        chosen
            .iter()
            .zip(routes)
            .map(|(t, (moves, steps))| match (self.output.corner_slow, &steps) {
                (true, None) => {
                    let (moves, slow) = toolpath::slow_corners(&moves, t.op.tool.dia, self.output.corner_share, toolpath::CORNER_REACH);
                    (moves, None, Some(slow))
                }
                _ => (moves, steps, None),
            })
            .collect()
    }

    /// The file as a post processor's own file writes it.
    fn post_processor_text(
        &self,
        def: &crate::cam::postp::PostDef,
        items: &[toolpath::PostPath],
        machine: toolpath::Machine,
        file_name: &str,
    ) -> String {
        let j = &self.doc.job;
        let job_metric = j.units == Units::Mm;
        let scale = match (job_metric, def.metric.unwrap_or(job_metric)) {
            (true, false) => 1.0 / 25.4,
            (false, true) => 25.4,
            _ => 1.0,
        };
        let (date, time) = crate::cam::postp::now_strings();
        let info = crate::cam::postp::PostJob {
            origin: j.origin(),
            z_shift: if j.z_on_bed { j.thickness } else { 0.0 },
            scale,
            metric: def.metric.unwrap_or(job_metric),
            job_metric,
            blend: (self.output.blend && self.post_takes_blend()).then_some(if def.metric.unwrap_or(job_metric) {
                self.output.blend_mm
            } else {
                self.output.blend_mm / 25.4
            }),
            size: [j.width, j.height, j.thickness],
            home: machine.home(),
            safe_z: machine.safe_z(),
            file_name,
            notes: &self.doc.notes,
            date,
            time,
        };
        let tol = if job_metric { 0.012 } else { 0.0005 };
        crate::cam::postp::render(def, items, &info, self.output.arcs.then_some(tol))
    }

    /// The file as PlanetCNC reads it.
    fn planetcnc_text(&self, chosen: &[&Toolpath], file_name: &str) -> String {
        let j = &self.doc.job;
        let scale = if j.units == Units::Mm { 1.0 } else { 25.4 };
        let (date, time) = crate::cam::postp::now_strings();
        // This file never visits the home position, not even at its start and end.
        let planet: Vec<(Vec<Move>, Option<toolpath::SlowMoves>)> = chosen
            .iter()
            .map(|t| match (self.output.corner_slow, &t.kept_steps) {
                (true, None) => {
                    let (moves, slow) = toolpath::slow_corners(&t.moves, t.op.tool.dia, self.output.corner_share, toolpath::CORNER_REACH);
                    (moves, Some(slow))
                }
                _ => (t.moves.to_vec(), None),
            })
            .collect();
        let items: Vec<toolpath::PostPath> = chosen
            .iter()
            .zip(&planet)
            .map(|(t, (moves, slow))| toolpath::PostPath {
                name: t.op.name.as_str(),
                tool: &t.op.tool,
                moves: moves.as_slice(),
                dwell: t.op.dwell,
                steps: t.kept_steps.as_ref().map(|s| s.as_slice()),
                notes: t.op.notes.as_str(),
                slow: slow.as_ref(),
            })
            .collect();
        let info = crate::cam::planetcnc::PlanetJob {
            name: file_name,
            created: format!("{date} {time}"),
            material: [j.width * scale, j.height * scale, j.thickness * scale],
            origin: j.origin(),
            z_shift: if j.z_on_bed { j.thickness } else { 0.0 },
            scale,
            job_metric: j.units == Units::Mm,
            arcs: self.output.arcs.then_some(if j.units == Units::Mm { 0.012 } else { 0.0005 }),
        };
        crate::cam::planetcnc::gcode(&items, &info)
    }

    /// The file in one of Burin's own G-code formats.
    fn own_gcode_text(&self, items: &[toolpath::PostPath], machine: toolpath::Machine) -> String {
        let j = &self.doc.job;
        let (_, _, metric) = toolpath::POSTS[self.posts.index.min(toolpath::POSTS.len() - 1)];
        let scale = match (j.units == Units::Mm, metric) {
            (true, false) => 1.0 / 25.4,
            (false, true) => 25.4,
            _ => 1.0,
        };
        toolpath::gcode(
            items,
            &toolpath::PostSettings {
                inches: !metric,
                job_metric: j.units == Units::Mm,
                origin: j.origin(),
                z_shift: if j.z_on_bed { j.thickness } else { 0.0 },
                scale,
                arcs: self.output.arcs.then_some(if j.units == Units::Mm { 0.012 } else { 0.0005 }),
                blend: (self.output.blend && self.post_takes_blend()).then_some(if metric {
                    self.output.blend_mm
                } else {
                    self.output.blend_mm / 25.4
                }),
                home: machine.home(),
                spin_up: toolpath::SPIN_UP_SECONDS,
            },
        )
    }
}

/// The toolpaths with their routes, as the writers of machine files take them.
fn post_paths<'a>(chosen: &'a [&'a Toolpath], routes: &'a [MovesWithArcs]) -> Vec<toolpath::PostPath<'a>> {
    chosen
        .iter()
        .zip(routes)
        .map(|(t, (moves, steps, slow))| toolpath::PostPath {
            name: t.op.name.as_str(),
            tool: &t.op.tool,
            moves: moves.as_slice(),
            dwell: t.op.dwell,
            steps: steps.as_deref(),
            notes: t.op.notes.as_str(),
            slow: slow.as_ref(),
        })
        .collect()
}
