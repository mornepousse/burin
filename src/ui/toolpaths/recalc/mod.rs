//! Working toolpaths out away from the window, with a progress bar and a way to stop.
//!
//! The window stays alive while this runs, however slow the computer. Nothing can be changed
//! meanwhile, since the bar covers the program, so results always fit the drawing they came from.

use crate::cam::toolpath::{self, JobSize, Move, Op};
use crate::platform::Instant;
use crate::ui::app::*;
use crate::ui::drawing::bitmap;
use crate::ui::faces;
use crate::ui::faces::FaceModels;
use crate::ui::theme::MUTED;
use egui::{vec2, Color32, Id, RichText};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

mod away;
mod finishing;
#[cfg(test)]
mod peck_tests;
mod running;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod timing;

#[cfg(target_arch = "wasm32")]
pub(crate) use away::run_numbered;
pub(crate) use running::Running;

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

/// What came of working toolpaths out, for the view to follow.
#[must_use]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum WorkedOut {
    /// A form's toolpath is in the list: the view goes where it is seen.
    NewToolpath,
    /// Nothing to go and see: still at it, gone wrong, or toolpaths that were in the list already.
    Nothing,
}

pub(crate) enum Message {
    Starting(String),
    Done(Box<Outcome>),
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
    /// Toolpaths whose tool's row in the tool list has changed, waiting to be worked out again.
    pub tools_behind: Vec<usize>,
}

/// What it takes to work a toolpath out and send it back to the window.
struct Bench {
    machine: toolpath::Machine,
    job: JobSize,
    model: FaceModels,
    send: Sender<Message>,
    /// Set when the person stops the work.
    stopped: Arc<AtomicBool>,
}

impl Machining {
    /// Starts the work, here and now or away from the window.
    pub(crate) fn run_tasks(
        &mut self,
        work: &mut Work,
        model3d: &mut Model3d,
        tasks: Vec<Task>,
        finish: Finish,
        background: bool,
    ) -> WorkedOut {
        let (machine, job) =
            (work.doc.machine_on_job(), JobSize::new(work.doc.job.width(), work.doc.job.height(), work.doc.job.thickness()));
        let needs_model = tasks.iter().any(|(_, op)| op.kind.uses_model() || op.project || op.photo.as_ref().is_some_and(|p| p.from_model));
        bitmap::hold_pictures(&work.doc);
        let mut model = faces::face_models(work, &tasks, &finish);
        if !background || tasks.is_empty() {
            let mut results = Vec::with_capacity(tasks.len());
            for (at, op) in tasks {
                let made = toolpath::generate(&op, machine, &job, model.of(at));
                results.push((at, op, made));
            }
            return self.finish_tasks(work, model3d, results, finish, false);
        }
        let (send, messages) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let total = tasks.len();
        if !needs_model {
            model = Default::default();
        }
        let stopped = stop.clone();
        let names = tasks.first().map_or(String::new(), |(_, op)| op.name.clone());
        let bench = Bench { machine, job, model, send, stopped };
        // In a browser one toolpath each frame; on a computer several at once.
        let step = if self.one_thread {
            Some(one_each_frame(tasks, bench))
        } else {
            side_by_side(tasks, bench, total);
            None
        };
        self.recalc = Some(Running {
            total,
            results: Vec::with_capacity(total),
            current: names,
            messages,
            stop,
            started: Instant::now(),
            finish: Some(finish),
            step,
            shown: 0,
        });
        WorkedOut::Nothing
    }

    /// Takes in what has been finished since the last frame.
    pub(crate) fn poll_recalc(&mut self, work: &mut Work, model3d: &mut Model3d) -> WorkedOut {
        let Some(running) = &mut self.recalc else { return WorkedOut::Nothing };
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
                Err(TryRecvError::Empty) => return WorkedOut::Nothing,
                Err(TryRecvError::Disconnected) => {
                    let results = std::mem::take(&mut running.results);
                    let finish = running.finish.take();
                    let cut_short = results.len() < running.total;
                    self.recalc = None;
                    let Some(finish) = finish else { return WorkedOut::Nothing };
                    return self.finish_tasks(work, model3d, results, finish, cut_short);
                }
            }
        }
    }

    fn stop_recalc(&mut self, work: &mut Work, model3d: &mut Model3d) -> WorkedOut {
        let Some(mut running) = self.recalc.take() else { return WorkedOut::Nothing };
        let results = std::mem::take(&mut running.results);
        let Some(finish) = running.finish.take() else { return WorkedOut::Nothing };
        self.finish_tasks(work, model3d, results, finish, true)
    }

    /// The bar, over a program that can't be touched until it is done or stopped.
    pub(crate) fn recalc_window(&mut self, work: &mut Work, model3d: &mut Model3d, ctx: &egui::Context) -> WorkedOut {
        let Some(running) = &mut self.recalc else { return WorkedOut::Nothing };
        ctx.request_repaint_after(Duration::from_millis(40));
        // Even before the bar shows, clicks must not reach what is being worked on. In a browser
        // it shows at once: the work waits for it.
        let waited = running.started.elapsed();
        if waited < SHOW_AFTER && !self.one_thread {
            egui::Modal::new(Id::NULL.with("recalc-wait")).backdrop_color(Color32::TRANSPARENT).frame(egui::Frame::NONE).show(ctx, |ui| {
                ui.allocate_space(vec2(1.0, 1.0));
            });
            return WorkedOut::Nothing;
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
                ui.label(RichText::new(format!("{} s", waited.as_secs())).size(11.5).color(MUTED()));
                ui.add_space((ui.available_width() - 66.0).max(0.0));
                stop = ui.button(crate::i18n::tr("Stop")).clicked();
            });
        });
        if stop {
            return self.stop_recalc(work, model3d);
        }
        WorkedOut::Nothing
    }
}

/// The work as a step to call once a frame: one toolpath each time, false when none is left.
fn one_each_frame(tasks: Vec<Task>, bench: Bench) -> Box<dyn FnMut() -> bool> {
    let Bench { machine, job, model, send, stopped } = bench;
    // One toolpath each frame, after the bar is up: the browser's page shows the bar and
    // its progress instead of freezing with nothing to see until all are done. Where the page has
    // a worker, the toolpath is worked out there and the page only waits for it, answering.
    let mut queue: std::collections::VecDeque<Task> = tasks.into();
    let mut away: Option<away::Sent> = None;
    Box::new(move || -> bool {
        if stopped.load(Ordering::Relaxed) {
            return false;
        }
        let ((at, op), made) = match away.as_mut() {
            Some(sent) => match sent.back() {
                None => return true,
                // An order the worker could not read is worked out here.
                Some(((at, op), back)) => {
                    away = None;
                    let made = toolpath::result_of_bytes(&back).unwrap_or_else(|| toolpath::generate(&op, machine, &job, model.of(at)));
                    ((at, op), made)
                }
            },
            None => {
                let Some((at, op)) = queue.pop_front() else { return false };
                // A photo's toolpath reads pictures held here, which the worker hasn't.
                let order = op.photo.is_none().then(|| toolpath::order_bytes(&op, machine, &job, model.of(at)));
                let task = match order {
                    Some(order) => match away::send(&order, (at, op)) {
                        Ok(sent) => {
                            away = Some(sent);
                            return true;
                        }
                        Err(task) => *task,
                    },
                    None => (at, op),
                };
                let made = toolpath::generate(&task.1, machine, &job, model.of(task.0));
                (task, made)
            }
        };
        if send.send(Message::Done(Box::new((at, op, made)))).is_err() {
            return false;
        }
        match queue.front() {
            Some((_, next)) => send.send(Message::Starting(next.name.clone())).is_ok(),
            None => false,
        }
    })
}

/// Starts the workers that take the toolpaths one after the other from the list.
fn side_by_side(tasks: Vec<Task>, bench: Bench, total: usize) {
    let Bench { machine, job, model, send, stopped } = bench;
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
}
