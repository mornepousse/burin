//! Copying the visible toolpaths in a grid: the same cuts repeated in rows and columns, to make
//! several of a part from one set of toolpaths. The step between copies is either the distance from
//! one copy to the next, or the gap left between them. With fewer tool changes, each toolpath's
//! copies are cut one after the other (one new toolpath each); otherwise every copy is finished,
//! all its toolpaths, before the next one starts. The toolpaths copied are hidden afterwards, so
//! the first copy (where they were) isn't cut twice.

use crate::cam::toolpath::{self, Move, OrderChoices};
use crate::geom::P;
use crate::i18n::tr;
use crate::project::{Toolpath, Units};
use crate::ui::app::*;
use crate::ui::dialog;
use crate::ui::theme;
use egui::{Align2, Color32, RichText, Stroke};
use std::sync::Arc;

/// Rows and columns are each kept to this many, as a count: past it the moves would only be slow to show.
const MOST_ROWS_OR_COLUMNS: u32 = 100;

#[derive(Clone, Debug)]
pub(crate) struct ArrayForm {
    pub rows: u32,
    pub columns: u32,
    /// The step measured as the gap between copies, rather than from one copy to the next.
    pub gap: bool,
    pub x: f64,
    pub y: f64,
    pub fewer_tool_changes: bool,
    pub name: String,
    pub problem: Option<String>,
}

/// A new toolpath of copies before it is made: the toolpath it copies, its name, and the cuts of
/// each copy it holds.
type ArrayCuts = (usize, String, Vec<Vec<Move>>);

impl App {
    /// The toolpaths that would be copied: those showing, on the side being worked on.
    fn array_sources(&self) -> Vec<usize> {
        (0..self.doc.toolpaths.len())
            .filter(|i| self.doc.toolpaths[*i].visible && self.doc.toolpath_on_side(&self.doc.toolpaths[*i]))
            .collect()
    }

    /// The box round what the visible toolpaths cut, seen from above.
    fn array_box(&self) -> Option<(P, P)> {
        let mut lo = [f64::MAX; 2];
        let mut hi = [f64::MIN; 2];
        for i in self.array_sources() {
            for m in self.doc.toolpaths[i].moves.iter().filter(|m| !m.rapid) {
                lo = [lo[0].min(m.p[0]), lo[1].min(m.p[1])];
                hi = [hi[0].max(m.p[0]), hi[1].max(m.p[1])];
            }
        }
        (lo[0] <= hi[0]).then_some((lo, hi))
    }

    /// The first free name, stopping at 99.
    fn next_array_name(&self) -> String {
        let named = |n: u32| tf!("Toolpath Array {}", n);
        (1..100)
            .map(named)
            .find(|name| !self.doc.toolpaths.iter().any(|t| t.op.name.starts_with(name.as_str())))
            .unwrap_or_else(|| named(99))
    }

    pub(crate) fn open_array_form(&mut self) {
        // A gap of a tenth of the part (10 mm at least, or half an inch) between copies to begin with.
        let least = if self.doc.job.units == Units::Mm { 10.0 } else { 0.5 };
        let (x, y) = self.array_box().map_or((least * 10.0, least * 10.0), |(lo, hi)| {
            let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
            (w + (w / 10.0).max(least), h + (h / 10.0).max(least))
        });
        let round = |v: f64| (v * 10.0).round() / 10.0;
        self.tp_tools.array = Some(ArrayForm {
            rows: 2,
            columns: 2,
            gap: false,
            x: round(x),
            y: round(y),
            fewer_tool_changes: true,
            name: self.next_array_name(),
            problem: None,
        });
    }

    /// Where each copy goes, in the order they are cut: row by row from the bottom, along each row
    /// one way then back the other, so the tool doesn't run back across the sheet between rows.
    fn array_offsets(&self, form: &ArrayForm) -> Vec<P> {
        let (w, h) = self.array_box().map_or((0.0, 0.0), |(lo, hi)| (hi[0] - lo[0], hi[1] - lo[1]));
        let (dx, dy) = if form.gap { (w + form.x, h + form.y) } else { (form.x, form.y) };
        let mut out = Vec::new();
        for r in 0..form.rows.clamp(1, MOST_ROWS_OR_COLUMNS) {
            let cols: Vec<u32> = if r % 2 == 0 {
                (0..form.columns.clamp(1, MOST_ROWS_OR_COLUMNS)).collect()
            } else {
                (0..form.columns.clamp(1, MOST_ROWS_OR_COLUMNS)).rev().collect()
            };
            for c in cols {
                out.push([c as f64 * dx, r as f64 * dy]);
            }
        }
        out
    }

    /// Makes the copies, or says why it can't.
    fn make_toolpath_array(&mut self, form: &ArrayForm) -> Result<(), String> {
        let sources = self.array_sources();
        if sources.is_empty() {
            return Err(tr("No visible toolpaths!").into());
        }
        if let Some(fault) = self.doc.machine.height_faults().first() {
            return Err(fault.text().into());
        }
        let empty: Vec<&str> = sources
            .iter()
            .map(|i| &self.doc.toolpaths[*i])
            .filter(|t| toolpath::cuts_of(&t.moves, 0).is_empty())
            .map(|t| t.op.name.as_str())
            .collect();
        if !empty.is_empty() {
            return Err(tf!(
                "These toolpaths have nothing to cut, so they can't be copied:\n\n{}\n\nRecalculate them and try again.",
                empty.join("\n")
            ));
        }
        let offsets = self.array_offsets(form);
        if offsets.len() < 2 {
            return Err(tr("One row and one column make no copies: ask for more.").into());
        }
        let (dx, dy) = (form.x, form.y);
        let (w, h) = self.array_box().map_or((0.0, 0.0), |(lo, hi)| (hi[0] - lo[0], hi[1] - lo[1]));
        let overlap = if form.gap { dx < 0.0 || dy < 0.0 } else { (form.columns > 1 && dx.abs() < w) || (form.rows > 1 && dy.abs() < h) };
        let name = if form.name.trim().is_empty() { self.next_array_name() } else { form.name.trim().to_string() };
        let machine = self.doc.machine_on_job();
        let made = self.array_cuts(form, &sources, &offsets, &name);
        self.checkpoint();
        let first_new = self.doc.toolpaths.len();
        for (from, title, lists) in made {
            self.add_array_toolpath(from, title, &lists, machine);
        }
        for i in &sources {
            self.doc.toolpaths[*i].visible = false;
        }
        let made = self.doc.toolpaths.len() - first_new;
        self.selected_tp = Some(first_new);
        self.reset_preview();
        let toolpaths = tn!(made, "{made} new toolpath", "{made} new toolpaths");
        let mut status = tn!(offsets.len(), "{} copy made in {}.", "{} copies made in {}.", offsets.len(), toolpaths);
        status += " ";
        status += tr("The toolpaths copied are now hidden, so the file won't cut them twice.");
        if overlap {
            status = tf!("{} Careful: the copies overlap.", status);
        }
        self.status = status;
        Ok(())
    }

    /// Each new toolpath: a source's settings, and the cuts of the copies it holds in turn.
    fn array_cuts(&self, form: &ArrayForm, sources: &[usize], offsets: &[P], name: &str) -> Vec<ArrayCuts> {
        let moved = |moves: &[Move], at: P| -> Vec<Move> {
            moves.iter().map(|m| Move { p: [m.p[0] + at[0], m.p[1] + at[1], m.p[2]], rapid: m.rapid, join: m.join }).collect()
        };
        // Each new toolpath: a source's settings, and the cuts of the copies it holds in turn.
        let mut made: Vec<ArrayCuts> = Vec::new();
        let label = |src: &str| if sources.len() == 1 { name.to_string() } else { format!("{name} - {src}") };
        if form.fewer_tool_changes || sources.len() == 1 {
            for &i in sources {
                let t = &self.doc.toolpaths[i];
                made.push((i, label(&t.op.name), offsets.iter().map(|at| moved(&t.moves, *at)).collect()));
            }
        } else {
            // A copy at a time; toolpaths next to each other with the same tool stay one toolpath.
            for (k, at) in offsets.iter().enumerate() {
                let mut group: Vec<usize> = Vec::new();
                let flush = |group: &mut Vec<usize>, made: &mut Vec<ArrayCuts>| {
                    if let Some(&first) = group.first() {
                        let lists = group.iter().map(|i| moved(&self.doc.toolpaths[*i].moves, *at)).collect();
                        made.push((first, format!("{} {}", label(&self.doc.toolpaths[first].op.name), k + 1), lists));
                    }
                    group.clear();
                };
                for &i in sources {
                    let same = group.last().is_some_and(|g| self.doc.toolpaths[*g].op.tool.same_cutter(&self.doc.toolpaths[i].op.tool));
                    if !same {
                        flush(&mut group, &mut made);
                    }
                    group.push(i);
                }
                flush(&mut group, &mut made);
            }
        }
        made
    }

    /// One new toolpath of copies: its cuts joined in the order given.
    fn add_array_toolpath(&mut self, from: usize, title: String, lists: &[Vec<Move>], machine: toolpath::Machine) {
        let src = self.doc.toolpaths[from].clone();
        let slices: Vec<&[Move]> = lists.iter().map(|l| l.as_slice()).collect();
        // In the order given, each copy's cuts kept together.
        let moves = Arc::new(toolpath::merged_moves(
            &slices,
            OrderChoices { selection: false, left_to_right: false, bottom_to_top: false, grid: false, shortest: false },
            true,
            machine,
            src.op.tool.metric,
        ));
        let mut op = src.op.clone();
        op.name = title;
        op.merged = true;
        op.selector = None;
        let color = TOOLPATH_COLOURS[self.doc.toolpaths.len() % TOOLPATH_COLOURS.len()];
        self.doc.toolpaths.push(Toolpath {
            group: src.group.clone(),
            op,
            visible: true,
            color,
            kept_moves: Some(moves.clone()),
            kept_steps: None,
            moves,
            face: src.face,
            sheet: src.sheet,
        });
    }

    /// The copies' places on the sheet while the window is open: a box round each.
    pub(crate) fn paint_array_preview(&self, painter: &egui::Painter) {
        let Some(form) = &self.tp_tools.array else { return };
        let Some((lo, hi)) = self.array_box() else { return };
        let accent = theme::ACCENT;
        for (k, at) in self.array_offsets(form).iter().enumerate() {
            let a = self.to_screen([lo[0] + at[0], lo[1] + at[1]]);
            let b = self.to_screen([hi[0] + at[0], hi[1] + at[1]]);
            let r = egui::Rect::from_two_pos(a, b);
            let colour = if k == 0 { accent } else { Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 160) };
            painter.add(egui::Shape::dashed_line(
                &[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()],
                Stroke::new(1.2, colour),
                6.0,
                4.0,
            ));
            painter.text(
                r.left_top() + egui::vec2(4.0, 3.0),
                Align2::LEFT_TOP,
                format!("{}", k + 1),
                egui::FontId::proportional(11.0),
                colour,
            );
        }
    }

    pub(crate) fn array_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.tp_tools.array.take() else { return };
        let mut open = true;
        let mut make = false;
        let mut close = false;
        let unit = self.doc.job.unit();
        let sources = self.array_sources();
        dialog::tool_window_at(tr("Copy Toolpaths in a Grid"), "toolpath-array", &mut open, Align2::RIGHT_TOP, self.beside_card(ctx))
            .default_width(340.0)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 5.0;
                crate::ui::icon_caps(ui, crate::ui::icons::Icon::TpProfile, tr("Toolpaths copied (those showing)"));
                if sources.is_empty() {
                    ui.label(RichText::new(tr("No visible toolpaths!")).color(theme::WARNING));
                } else {
                    for i in &sources {
                        let t = &self.doc.toolpaths[*i];
                        ui.label(format!("• {}  ({})", t.op.name, t.op.tool.name));
                    }
                }
                ui.separator();
                array_fields(ui, &mut form, unit, sources.len());
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.add_enabled(!sources.is_empty(), egui::Button::new(tr("Calculate"))).clicked() {
                        make = true;
                    }
                    ui.add_space((ui.available_width() - 80.0).max(0.0));
                    if crate::ui::wide(ui, tr("Close"), 74.0).clicked() {
                        close = true;
                    }
                });
            });
        if make {
            match self.make_toolpath_array(&form) {
                Ok(()) => return,
                Err(why) => form.problem = Some(why),
            }
        }
        if open && !close {
            self.tp_tools.array = Some(form);
        }
    }
}

/// The fields of the grid: rows and columns, the step between copies, the order and the name.
fn array_fields(ui: &mut egui::Ui, form: &mut ArrayForm, unit: &str, sources: usize) {
    crate::ui::icon_caps(ui, crate::ui::icons::Icon::BlockCopy, tr("Copies"));
    let whole = |ui: &mut egui::Ui, label: &str, v: &mut u32| {
        ui.horizontal(|ui| {
            ui.add_sized([110.0, 18.0], egui::Label::new(label));
            ui.add(egui::DragValue::new(v).range(1..=MOST_ROWS_OR_COLUMNS).speed(0.1));
        });
    };
    whole(ui, tr("Rows (Y)"), &mut form.rows);
    whole(ui, tr("Columns (X)"), &mut form.columns);
    ui.add_space(2.0);
    if let Some(k) = crate::ui::pictured_pills(ui, &[(None, tr("From copy to copy")), (None, tr("Gap between"))], form.gap as usize) {
        form.gap = k == 1;
    }
    crate::ui::labelled(ui, "X", 30.0, &mut form.x, 70.0, unit);
    crate::ui::labelled(ui, "Y", 30.0, &mut form.y, 70.0, unit);
    ui.separator();
    ui.add_enabled_ui(sources > 1, |ui| {
        ui.checkbox(&mut form.fewer_tool_changes, tr("Fewer tool changes"));
    });
    let says = if sources < 2 {
        tr("One toolpath: its copies are cut one after the other.")
    } else if form.fewer_tool_changes {
        tr("Each toolpath's copies are cut one after the other, in a new toolpath each.")
    } else {
        tr("Each copy is finished before the next starts: a new toolpath for each copy and tool.")
    };
    ui.label(RichText::new(says).size(12.0).color(theme::MUTED()));
    ui.horizontal(|ui| {
        ui.label(tr("Name"));
        ui.add(egui::TextEdit::singleline(&mut form.name).desired_width(240.0));
    });
    if let Some(problem) = &form.problem {
        ui.label(RichText::new(problem).color(theme::ERROR));
    }
}
