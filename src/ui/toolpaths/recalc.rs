//! Working toolpaths out away from the window, with a progress bar and a way to stop.
//!
//! The window stays alive while this runs, however slow the computer. Nothing can be changed
//! meanwhile, since the bar covers the program, so results always fit the drawing they came from.

use crate::cam::toolpath::{self, JobSize, Move, Op};
use crate::platform::Instant;
use crate::ui::app::*;
use egui::{vec2, Color32, Id, RichText};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

/// The bar only appears for work long enough to need it, so short jobs don't flash.
const SHOW_AFTER: Duration = Duration::from_millis(250);

/// One toolpath to work out: its place in the list, and its settings.
pub(crate) type Task = (usize, Op);
type Outcome = (usize, Op, Result<Vec<Move>, String>);

/// What the results are for.
pub(crate) enum Finish {
    /// The Recalculate button, and how many toolpaths it left as they were. `queued` names the
    /// toolpaths being worked out, in order, for telling which were left when it's stopped.
    All { unchanged: usize, no_shapes: usize, warn: bool, queued: Vec<String> },
    /// The Calculate button of a toolpath form.
    Calculate { form: Box<Op>, editing: Option<usize>, tab: usize },
}

pub(crate) enum Message {
    Starting(String),
    Done(Box<Outcome>),
}

pub(crate) struct Running {
    pub total: usize,
    pub results: Vec<Outcome>,
    pub current: String,
    pub messages: Receiver<Message>,
    pub stop: Arc<AtomicBool>,
    pub started: Instant,
    pub finish: Option<Finish>,
    /// In a browser, where there is one thread: the work left, one toolpath a call, run only
    /// once the bar has been shown, so the page never just freezes. None on a computer.
    pub step: Option<Box<dyn FnMut() -> bool>>,
    /// How many frames the bar has been drawn: a window shows on its second.
    pub shown: u8,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The toolpaths whose shapes or material have changed since they were calculated.
#[derive(Default)]
pub struct StaleState {
    /// What the drawing looked like when the toolpaths last followed it.
    pub shapes_print: Option<u64>,
    /// The toolpaths whose shapes have changed since they were calculated.
    pub behind: Vec<usize>,
    /// The material has changed and the toolpaths exist: asking whether to work them out again.
    pub ask: bool,
    /// The answer was not yet, so all of them are out of date.
    pub all: bool,
    /// Why the toolpaths should be recalculated, when it isn't the material.
    pub note: Option<String>,
}

impl App {
    /// Starts the work, here and now or away from the window. Returns how many were finished now.
    pub(crate) fn run_tasks(&mut self, tasks: Vec<Task>, finish: Finish, background: bool) -> usize {
        let (machine, job) = (
            self.doc.machine_on_job(),
            JobSize { width: self.doc.job.width, height: self.doc.job.height, thickness: self.doc.job.thickness },
        );
        let needs_model = tasks.iter().any(|(_, op)| op.kind.uses_model() || op.project || op.photo.as_ref().is_some_and(|p| p.from_model));
        self.hold_pictures();
        let mut model = self.face_models(&tasks, &finish);
        if !background || tasks.is_empty() {
            let mut results = Vec::with_capacity(tasks.len());
            for (at, op) in tasks {
                let made = toolpath::generate(&op, machine, &job, model.of(at));
                results.push((at, op, made));
            }
            return self.finish_tasks(results, finish, false);
        }
        let (send, messages) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let total = tasks.len();
        if !needs_model {
            model = Default::default();
        }
        let stopped = stop.clone();
        let names = tasks.first().map_or(String::new(), |(_, op)| op.name.clone());
        if self.one_thread {
            // One toolpath each frame, after the bar is up: the browser's page shows the bar and
            // its progress instead of freezing with nothing to see until all are done.
            let mut queue: std::collections::VecDeque<Task> = tasks.into();
            let step = Box::new(move || -> bool {
                let Some((at, op)) = queue.pop_front() else { return false };
                if stopped.load(Ordering::Relaxed) {
                    return false;
                }
                let made = toolpath::generate(&op, machine, &job, model.of(at));
                if send.send(Message::Done(Box::new((at, op, made)))).is_err() {
                    return false;
                }
                match queue.front() {
                    Some((_, next)) => send.send(Message::Starting(next.name.clone())).is_ok(),
                    None => false,
                }
            });
            self.recalc = Some(Running {
                total,
                results: Vec::with_capacity(total),
                current: names,
                messages,
                stop,
                started: Instant::now(),
                finish: Some(finish),
                step: Some(step),
                shown: 0,
            });
            return 0;
        }
        // Toolpaths don't depend on one another: several are worked out at once, each by one
        // worker taking the next in the list, leaving a core for the window.
        let workers = crate::platform::threads(true).min(total);
        crate::platform::spawn(move || {
            let queue = std::sync::Mutex::new(std::collections::VecDeque::from(tasks));
            let next = || queue.lock().ok()?.pop_front();
            crate::platform::scope(|s| {
                for _ in 0..workers {
                    s.spawn(|| {
                        while let Some((at, op)) = next() {
                            if stopped.load(Ordering::Relaxed) || send.send(Message::Starting(op.name.clone())).is_err() {
                                return;
                            }
                            let made = toolpath::generate(&op, machine, &job, model.of(at));
                            if send.send(Message::Done(Box::new((at, op, made)))).is_err() {
                                return;
                            }
                        }
                    });
                }
            });
        });
        self.recalc = Some(Running {
            total,
            results: Vec::with_capacity(total),
            current: names,
            messages,
            stop,
            started: Instant::now(),
            finish: Some(finish),
            step: None,
            shown: 0,
        });
        0
    }

    /// Takes in what has been finished since the last frame.
    pub(crate) fn poll_recalc(&mut self) {
        let Some(running) = &mut self.recalc else { return };
        // In a browser: the next toolpath, once the bar is on the screen. With none left, the
        // work (and what it sends with) goes, and the results are taken in below.
        if running.shown >= 2 {
            if let Some(step) = running.step.as_mut() {
                if !step() {
                    running.step = None;
                }
            }
        }
        loop {
            match running.messages.try_recv() {
                Ok(Message::Starting(name)) => running.current = name,
                Ok(Message::Done(outcome)) => running.results.push(*outcome),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    let results = std::mem::take(&mut running.results);
                    let finish = running.finish.take();
                    let cut_short = results.len() < running.total;
                    self.recalc = None;
                    if let Some(finish) = finish {
                        self.finish_tasks(results, finish, cut_short);
                    }
                    return;
                }
            }
        }
    }

    fn stop_recalc(&mut self) {
        let Some(mut running) = self.recalc.take() else { return };
        let results = std::mem::take(&mut running.results);
        if let Some(finish) = running.finish.take() {
            self.finish_tasks(results, finish, true);
        }
    }

    fn finish_tasks(&mut self, results: Vec<Outcome>, finish: Finish, stopped: bool) -> usize {
        match finish {
            Finish::All { unchanged, no_shapes, warn, queued } => {
                // Worked out side by side, they come back in any order: back to the list's.
                let mut results = results;
                results.sort_by_key(|(at, _, _)| *at);
                let tried = results.len();
                let reached: Vec<String> = results.iter().map(|(_, op, _)| op.name.clone()).collect();
                let failed: Vec<String> = results.iter().filter(|(_, _, r)| r.is_err()).map(|(_, op, _)| op.name.clone()).collect();
                let done = self.keep_results(results);
                let mut told = tf!("Recalculated {done} toolpath(s).");
                if unchanged > 0 {
                    told += &tf!(" {unchanged} from the project file kept as saved: their shapes have not changed.");
                }
                if no_shapes > 0 {
                    told += &tf!(" {no_shapes} can't follow the drawing: a shape it was made from has gone, or it is a V-carve. Edit it to choose its shapes.");
                }
                if tried > done {
                    told += &tf!(" {} could not be recalculated.", tried - done);
                }
                if stopped {
                    told = tf!("Stopped after {done} toolpath(s). The others still have their old moves: Recalculate finishes them.");
                }
                self.status = told;
                // After Recalculate All: a box naming the toolpaths that failed, or, once
                // stopped, those that failed or weren't reached. Asked by the person only, not
                // on opening.
                if warn && (stopped || !failed.is_empty()) {
                    let mut names = failed;
                    if stopped {
                        // Not reached: those queued with no result, whatever order they finished in.
                        let mut left = queued;
                        for name in &reached {
                            if let Some(i) = left.iter().position(|n| n == name) {
                                left.remove(i);
                            }
                        }
                        names.extend(left);
                    }
                    let list = names.join("\n");
                    self.message = Some(if stopped {
                        tf!("Recalculation was cancelled.\n\nPlease check the data for the following toolpaths carefully:\n\n{list}")
                    } else {
                        tf!("One or more errors occurred while recalculating toolpaths.\n\nPlease check the data for the following toolpaths carefully:\n\n{list}")
                    });
                }
                if !self.doc.toolpaths.is_empty() {
                    self.reset_preview();
                }
                // Even those kept as saved: this is the moment the depths get looked at again.
                if warn {
                    let all: Vec<usize> = (0..self.doc.toolpaths.len()).collect();
                    self.warn_if_too_deep(&all);
                }
                done
            }
            Finish::Calculate { form, editing, tab } => {
                if stopped {
                    self.status = crate::i18n::tr("Stopped. The toolpath wasn't changed.").into();
                    return 0;
                }
                let mut made = Vec::with_capacity(results.len());
                for (_, op, result) in results {
                    match result {
                        Ok(moves) => made.push((op, Arc::new(moves))),
                        // A V-Carve's clearing pass that fits nowhere just has nothing to cut: the
                        // carving goes ahead, and the message below says why.
                        Err(_) if form.kind == toolpath::OpKind::VCarve && op.kind == toolpath::OpKind::Pocket && made.is_empty() => {
                            made.push((op, Arc::new(Vec::new())))
                        }
                        Err(error) => {
                            self.right = RightMode::Op { op: form, editing, tab, error: Some(error) };
                            return 0;
                        }
                    }
                }
                // A V-Carve's clearing toolpath that cuts nothing is dropped, and the message says
                // why: from the deepest point the carving
                // reached below its start depth, either no flat is wide enough for the clearing
                // tool, or the carving never gets down to the flat depth at all.
                if let Some(note) = self.empty_flat_clearing(&form, &mut made) {
                    self.message = Some(note);
                }
                // Asked before calculating when the settings gave the depth; else its moves tell only now.
                let asked = toolpath::deepest_cut_in(&form, self.doc.job.thickness) > self.doc.job.deepest_allowed() + crate::geom::SAME;
                let (first, count) = (editing.unwrap_or(self.doc.toolpaths.len()), made.len());
                self.keep_calculated(made, editing);
                if !asked {
                    self.warn_if_too_deep(&(first..first + count).collect::<Vec<_>>());
                }
                1
            }
        }
    }

    /// Puts new moves on the toolpaths, and the settings they were made with.
    fn keep_results(&mut self, results: Vec<Outcome>) -> usize {
        let mut done = 0;
        for (at, op, result) in results {
            match result {
                Ok(moves) => {
                    let Some(tp) = self.doc.toolpaths.get_mut(at) else { continue };
                    tp.op = op;
                    tp.moves = Arc::new(moves);
                    tp.kept_moves = None;
                    tp.kept_steps = None;
                    done += 1;
                }
                Err(_) => self.status = tf!("{} no longer fits its shapes. Check its tool.", op.name),
            }
        }
        // What was carved in the preview was carved with the old moves.
        if done > 0 {
            self.reset_preview();
        }
        done
    }

    /// The bar, over a program that can't be touched until it is done or stopped.
    pub(crate) fn recalc_window(&mut self, ctx: &egui::Context) {
        let Some(running) = &mut self.recalc else { return };
        ctx.request_repaint_after(Duration::from_millis(40));
        // Even before the bar shows, clicks must not reach what is being worked on. In a browser
        // it shows at once: the work waits for it.
        let waited = running.started.elapsed();
        if waited < SHOW_AFTER && !self.one_thread {
            egui::Modal::new(Id::NULL.with("recalc-wait")).backdrop_color(Color32::TRANSPARENT).frame(egui::Frame::NONE).show(ctx, |ui| {
                ui.allocate_space(vec2(1.0, 1.0));
            });
            return;
        }
        running.shown = running.shown.saturating_add(1);
        let (done, total, name) = (running.results.len(), running.total, running.current.clone());
        let mut stop = false;
        egui::Modal::new(Id::NULL.with("recalc")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.label(RichText::new(crate::i18n::tr("Calculating toolpaths")).strong());
            ui.add_space(6.0);
            let text = tf!("Toolpath {} of {total}: {name}", (done + 1).min(total));
            ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32).animate(true).desired_width(340.0));
            ui.add(egui::Label::new(text).truncate());
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} s", waited.as_secs())).size(11.5).color(crate::ui::theme::MUTED()));
                ui.add_space((ui.available_width() - 66.0).max(0.0));
                stop = ui.button(crate::i18n::tr("Stop")).clicked();
            });
        });
        if stop {
            self.stop_recalc();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cam::toolpath::OpKind;

    /// Invented shapes, each with its own toolpath: round profiles and rectangle pockets.
    fn many_toolpaths() -> App {
        let mut a = App::default();
        a.new_file();
        a.confirm_job();
        for k in 0..8 {
            let (x, y) = (1.5 + (k % 4) as f64 * 2.6, 2.0 + (k / 4) as f64 * 4.0);
            let prim = if k % 2 == 0 { Prim::Circle { c: [x, y], r: 1.0 } } else { Prim::Rect { c: [x, y], w: 2.0, h: 3.0, corner: 0.2 } };
            let id = a.doc.add_vector(prim.paths(), prim);
            a.selected = vec![id];
            a.start_op(if k % 2 == 0 { OpKind::Profile } else { OpKind::Pocket });
            a.calculate_op();
        }
        a
    }

    #[test]
    fn toolpaths_worked_out_side_by_side_are_the_same_as_one_after_another() {
        let mut a = many_toolpaths();
        assert_eq!(a.doc.toolpaths.len(), 8);
        let before: Vec<Vec<Move>> = a.doc.toolpaths.iter().map(|t| t.moves.to_vec()).collect();
        assert!(before.iter().all(|m| m.iter().any(|m| !m.rapid)));
        for tp in &mut a.doc.toolpaths {
            tp.moves = Arc::new(Vec::new());
        }
        a.background_recalc = true;
        a.recalculate_all();
        let started = Instant::now();
        while a.recalc.is_some() {
            assert!(started.elapsed() < Duration::from_secs(120), "never finished");
            a.poll_recalc();
            std::thread::sleep(Duration::from_millis(5));
        }
        let after: Vec<Vec<Move>> = a.doc.toolpaths.iter().map(|t| t.moves.to_vec()).collect();
        assert_eq!(before, after, "the same moves, on the same toolpaths");
        assert!(a.status.contains("Recalculated 8 toolpath"), "{}", a.status);
    }
}

#[cfg(test)]
mod timing {
    use super::*;

    /// How long Recalculate takes on the local job named by BURIN_TIME_JOB (never in the repository).
    #[test]
    #[ignore = "timing probe: set BURIN_TIME_JOB=<project file> and run with --ignored"]
    fn time_recalculate_all_on_a_local_job() {
        let Ok(job) = std::env::var("BURIN_TIME_JOB") else { return };
        let mut a = App::default();
        a.open_path(std::path::PathBuf::from(job)).unwrap();
        for tp in &mut a.doc.toolpaths {
            tp.kept_moves = None;
        }
        a.background_recalc = true;
        let started = Instant::now();
        a.recalculate_all();
        while a.recalc.is_some() {
            a.poll_recalc();
            std::thread::sleep(Duration::from_millis(2));
        }
        let total: usize = a.doc.toolpaths.iter().map(|t| t.moves.len()).sum();
        let print = format!("{:?}", a.doc.toolpaths.iter().map(|t| t.moves.clone()).collect::<Vec<_>>());
        let sum = print.bytes().fold(0u64, |h, b| h.wrapping_mul(1099511628211).wrapping_add(b as u64));
        eprintln!("TIMING {} toolpaths, {total} moves, {:.2} s, moves {sum:x}", a.doc.toolpaths.len(), started.elapsed().as_secs_f64());
    }
}

#[cfg(test)]
mod peck_tests {
    use super::*;
    use crate::cam::toolpath::OpKind;

    /// Step by step, the simulation shows a pecked hole as the tool goes down a little, comes up,
    /// and goes down further: each peck is a step of its own.
    #[test]
    fn the_simulation_steps_through_each_peck_of_a_drilled_hole() {
        let mut a = App::default();
        a.new_file();
        a.confirm_job();
        let hole = Prim::Circle { c: [3.0, 3.0], r: 0.125 };
        let id = a.doc.add_vector(hole.paths(), hole);
        a.selected = vec![id];
        a.start_op(OpKind::Drill);
        if let RightMode::Op { op, .. } = &mut a.right {
            op.peck = true;
            op.tool.pass_depth = op.cut_depth / 4.0;
        }
        a.calculate_op();
        assert_eq!(a.doc.toolpaths.len(), 1);
        a.preview(vec![0]);
        a.carve.anim.playing = false;
        let mut heights = Vec::new();
        while a.advance_preview(1) {
            if let Some((p, _)) = a.carve.anim.tool_at {
                heights.push(p[2]);
            }
        }
        // Down, up, further down, ...: the deepest so far grows four times, with lifts between.
        let mut deeper = 0;
        let mut deepest = 0.0f64;
        let mut lifts = 0;
        for w in heights.windows(2) {
            if w[1] < deepest - 1e-9 {
                deeper += 1;
                deepest = w[1];
            }
            if w[1] > w[0] + 1e-9 && w[0] < 0.0 {
                lifts += 1;
            }
        }
        assert!(deeper >= 4, "four pecks, each further down: {heights:?}");
        assert!(lifts >= 3, "out of the hole between them: {heights:?}");
    }
}
