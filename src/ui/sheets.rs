//! Several sheets side by side. Each sheet has its own material and origin, its own shapes and its
//! own toolpaths. The sheet being worked on is drawn as usual; the others lie beside it, in order
//! along their bottom edges, greyed with their shapes and toolpaths, and a click on one makes it the
//! sheet worked on.

use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke};

impl App {
    /// Where sheet `k` is drawn, on the screen.
    pub(super) fn sheet_rect(&self, k: usize) -> Rect {
        let job = self.doc.sheet_job(k);
        let dx = self.doc.sheet_shift(k);
        Rect::from_two_pos(self.to_screen([dx, 0.0]), self.to_screen([dx + job.width, job.height]))
    }

    /// The greyed sheet under the pointer, if any.
    pub(super) fn sheet_at(&self, p: Pos2) -> Option<usize> {
        if self.doc.sheet_count() < 2 || self.view3d {
            return None;
        }
        (0..self.doc.sheet_count()).filter(|k| *k != self.doc.active_sheet as usize).find(|k| self.sheet_rect(*k).contains(p))
    }

    /// A sheet's name and size, as written above it.
    fn sheet_caption(&self, k: usize) -> String {
        let job = self.doc.sheet_job(k);
        let unit = job.unit();
        let n = |v: f64| {
            let s = format!("{v:.2}");
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        };
        format!("{}   {} × {} × {} {}", self.doc.sheet_name(k), n(job.width), n(job.height), n(job.thickness), unit)
    }

    /// The other sheets, greyed, with their shapes and toolpaths; and every sheet's name above it.
    pub(super) fn paint_other_sheets(&self, painter: &egui::Painter, hovered: Option<usize>) {
        let count = self.doc.sheet_count();
        if count < 2 {
            return;
        }
        let view = painter.clip_rect();
        let active = self.doc.active_sheet as usize;
        for k in (0..count).filter(|k| *k != active) {
            let r = self.sheet_rect(k);
            if !r.expand(30.0).intersects(view) {
                continue;
            }
            let lit = hovered == Some(k);
            paint_greyed_sheet(painter, r, lit);
            if self.shown.vectors {
                self.paint_sheet_shapes(painter, k, lit);
            }
            if self.shown.toolpaths {
                self.paint_sheet_cuts(painter, k, lit);
            }
            self.paint_sheet_origin(painter, k);
        }
        // Every sheet's name and size above it, the one worked on in the accent colour.
        for k in 0..count {
            let r = self.sheet_rect(k);
            if !r.expand(30.0).intersects(view) {
                continue;
            }
            let colour = if k == active { crate::ui::theme::ACCENT } else { crate::ui::theme::MUTED() };
            painter.text(pos2(r.left(), r.top() - 5.0), Align2::LEFT_BOTTOM, self.sheet_caption(k), FontId::proportional(12.0), colour);
        }
    }

    /// A greyed sheet's shapes, in grey.
    fn paint_sheet_shapes(&self, painter: &egui::Painter, k: usize, lit: bool) {
        let job = self.doc.sheet_job(k);
        let dx = self.doc.sheet_shift(k);
        let at = |p: [f64; 2]| self.to_screen([p[0] + dx, p[1]]);
        let ink = Stroke::new(1.0, Color32::from_rgba_unmultiplied(40, 44, 52, if lit { 230 } else { 170 }));
        let shown = |v: &&Vector| {
            v.sheet as usize == k && (!job.two_sided || v.face == 0) && self.doc.layers.get(v.layer).is_none_or(|l| l.visible)
        };
        for v in self.doc.vectors.iter().filter(shown) {
            for p in &v.paths {
                let pts: Vec<Pos2> = p.pts.iter().map(|q| at(*q)).collect();
                painter.add(if p.closed { Shape::closed_line(pts, ink) } else { Shape::line(pts, ink) });
            }
        }
    }

    /// A greyed sheet's toolpaths' cuts, faded in their colour.
    fn paint_sheet_cuts(&self, painter: &egui::Painter, k: usize, lit: bool) {
        let job = self.doc.sheet_job(k);
        let dx = self.doc.sheet_shift(k);
        let at = |p: [f64; 2]| self.to_screen([p[0] + dx, p[1]]);
        for t in self.doc.toolpaths.iter().filter(|t| t.sheet as usize == k && t.visible && (!job.two_sided || t.face == 0)) {
            let c = Color32::from_rgba_unmultiplied(t.color[0], t.color[1], t.color[2], if lit { 170 } else { 110 });
            let mut run: Vec<Pos2> = Vec::new();
            for m in crate::cam::toolpath::working_moves(&t.moves) {
                if m.rapid {
                    if run.len() >= 2 {
                        painter.add(Shape::line(std::mem::take(&mut run), Stroke::new(1.0, c)));
                    }
                    run.clear();
                    continue;
                }
                let q = at([m.p[0], m.p[1]]);
                if run.last().is_none_or(|l: &Pos2| (*l - q).length() >= 1.0) {
                    run.push(q);
                }
            }
            if run.len() >= 2 {
                painter.add(Shape::line(run, Stroke::new(1.0, c)));
            }
        }
    }

    /// A greyed sheet's origin, faded.
    fn paint_sheet_origin(&self, painter: &egui::Painter, k: usize) {
        let dx = self.doc.sheet_shift(k);
        let at = |p: [f64; 2]| self.to_screen([p[0] + dx, p[1]]);
        let o = at(self.doc.sheet_job(k).origin());
        let mark = Stroke::new(1.4, Color32::from_rgba_unmultiplied(255, 138, 40, 130));
        painter.line_segment([o, o + vec2(12.0, 0.0)], mark);
        painter.line_segment([o, o - vec2(0.0, 12.0)], mark);
        painter.circle_stroke(o, 4.0, mark);
    }
}

impl App {
    /// Gives sheet `k` a name (an empty one goes back to "Sheet n").
    pub(super) fn rename_sheet(&mut self, k: usize, name: &str) {
        if k >= self.doc.sheet_count() || self.doc.sheet_name(k) == name.trim() {
            return;
        }
        self.checkpoint();
        while self.doc.sheet_names.len() <= k {
            self.doc.sheet_names.push(String::new());
        }
        self.doc.sheet_names[k] = name.trim().to_string();
        self.dirty = true;
    }

    /// A copy of sheet `k` after the last one: its material and origin, its shapes and its
    /// toolpaths (which work on the copied shapes). The copy is shown.
    pub(super) fn duplicate_sheet(&mut self, k: usize) {
        if k >= self.doc.sheet_count() || self.doc.sheet_count() >= u8::MAX as usize {
            return;
        }
        self.checkpoint();
        self.doc.keep_active_job();
        let new = self.doc.sheet_count() as u8;
        let job = self.doc.sheet_job(k).clone();
        let ids = self.copy_sheet_shapes(k, new);
        self.copy_sheet_toolpaths(k, new, &ids);
        self.doc.extra_sheets += 1;
        self.doc.sheet_jobs.push(job);
        let name = tf!("{} (copy)", self.doc.sheet_name(k));
        while self.doc.sheet_names.len() < new as usize {
            self.doc.sheet_names.push(String::new());
        }
        self.doc.sheet_names.push(name);
        self.show_sheet(new as usize);
        if self.view2d.auto_fit {
            self.view2d.rect = egui::Rect::NOTHING;
        }
        self.dirty = true;
    }

    /// Copies the shapes of sheet `k` onto sheet `new`, with new ids for the shapes (and what
    /// groups hold), and new pieces, so nothing is shared. Returns each shape's new id by its old one.
    fn copy_sheet_shapes(&mut self, k: usize, new: u8) -> std::collections::HashMap<u64, u64> {
        let mut ids: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
        let mut pieces: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
        let mut copies: Vec<Vector> = Vec::new();
        for v in self.doc.vectors.clone().into_iter().filter(|v| v.sheet as usize == k) {
            let mut c = v;
            c.each_mut(&mut |m: &mut Vector| {
                let id = self.doc.next_id;
                self.doc.next_id += 1;
                ids.insert(m.id, id);
                m.id = id;
                m.sheet = new;
                if let Some(p) = m.piece {
                    let fresh = *pieces.entry(p).or_insert_with(|| {
                        let id = self.doc.next_id;
                        self.doc.next_id += 1;
                        id
                    });
                    m.piece = Some(fresh);
                }
            });
            copies.push(c);
        }
        for (old, fresh) in &pieces {
            if let Some(name) = self.doc.piece_names.get(old).cloned() {
                self.doc.piece_names.insert(*fresh, name);
            }
        }
        self.doc.vectors.extend(copies);
        ids
    }

    /// Copies the toolpaths of sheet `k` onto sheet `new`, working on the copied shapes.
    fn copy_sheet_toolpaths(&mut self, k: usize, new: u8, ids: &std::collections::HashMap<u64, u64>) {
        let toolpaths: Vec<Toolpath> = self
            .doc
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
        self.doc.toolpaths.extend(toolpaths);
    }

    /// The sheets' tabs along the bottom of the 2D view: a click shows one, a double click renames
    /// it, a right click opens its menu; + adds a sheet.
    pub(super) fn sheet_tabs(&mut self, ui: &mut egui::Ui, view: Rect) {
        let count = self.doc.sheet_count();
        let mut x = view.left() + 6.0;
        let y = view.bottom() - 26.0;
        let active = self.doc.active_sheet as usize;
        let mut show = None;
        for k in 0..count {
            let (w, clicked) = self.sheet_tab(ui, k, pos2(x, y), k == active, count);
            x += w + 3.0;
            if clicked {
                show = Some(k);
            }
        }
        let plus = Rect::from_min_size(pos2(x, y), vec2(24.0, 22.0));
        let resp = ui.interact(plus, ui.scope_id().with("sheet-add"), Sense::click()).on_hover_text(tr("Add a sheet of the job's size"));
        ui.painter().rect_filled(plus, 5.0, if resp.hovered() { crate::ui::theme::BUTTON_HOVER() } else { crate::ui::theme::CARD() });
        ui.painter().text(plus.center(), Align2::CENTER_CENTER, "+", FontId::proportional(15.0), crate::ui::theme::TEXT());
        crate::ui::label_widget(&resp, tr("Add a sheet of the job's size"));
        if resp.clicked() {
            self.add_sheet();
        }
        if let Some(k) = show {
            self.show_sheet(k);
        }
    }

    /// The tab of sheet `k`, its top left corner at `at`, lit when `on`. Returns its width, and
    /// whether a click on it asks for the sheet to be shown.
    fn sheet_tab(&mut self, ui: &mut egui::Ui, k: usize, at: Pos2, on: bool, count: usize) -> (f32, bool) {
        let name = self.doc.sheet_name(k);
        let renaming = self.tp_list.sheet_rename.as_ref().is_some_and(|(r, _)| *r == k);
        let galley = ui.painter().layout_no_wrap(name.clone(), FontId::proportional(12.0), crate::ui::theme::TEXT());
        let w = if renaming { 130.0 } else { galley.size().x + 18.0 };
        let r = Rect::from_min_size(at, vec2(w, 22.0));
        let fill = if on { crate::ui::theme::ACCENT_SOFT() } else { crate::ui::theme::CARD() };
        ui.painter().rect_filled(r, 5.0, fill);
        if on {
            ui.painter().rect_stroke(r, 5.0, Stroke::new(1.2, crate::ui::theme::ACCENT), egui::StrokeKind::Inside);
        }
        if renaming {
            self.sheet_name_box(ui, k, r, w);
            return (w, false);
        }
        let resp = ui.interact(r, ui.scope_id().with(("sheet-tab", k)), Sense::click());
        let colour = if on { crate::ui::theme::TEXT() } else { crate::ui::theme::MUTED() };
        ui.painter().galley(pos2(r.left() + 9.0, r.center().y - galley.size().y / 2.0), galley, colour);
        crate::ui::label_widget(&resp, &name);
        let mut show = false;
        if resp.double_clicked() {
            self.tp_list.sheet_rename = Some((k, name.clone()));
        } else if resp.clicked() {
            show = true;
        }
        resp.context_menu(|ui| self.sheet_tab_menu(ui, k, &name, count));
        (w, show)
    }

    /// The box a sheet's new name is typed in, in place of its tab: Enter or a click elsewhere takes it.
    fn sheet_name_box(&mut self, ui: &mut egui::Ui, k: usize, r: Rect, w: f32) {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(2.0)));
        let mut text = self.tp_list.sheet_rename.as_ref().map(|(_, t)| t.clone()).unwrap_or_default();
        let edit = child.add(egui::TextEdit::singleline(&mut text).desired_width(w - 8.0));
        edit.request_focus();
        if let Some((_, t)) = &mut self.tp_list.sheet_rename {
            *t = text.clone();
        }
        if edit.lost_focus() || child.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.tp_list.sheet_rename = None;
            self.rename_sheet(k, &text);
        }
    }

    /// What a right click on the tab of sheet `k` offers.
    fn sheet_tab_menu(&mut self, ui: &mut egui::Ui, k: usize, name: &str, count: usize) {
        ui.set_min_width(220.0);
        if crate::ui::worded_button(ui, true, Icon::Edit, tr("Rename sheet")).clicked() {
            self.tp_list.sheet_rename = Some((k, name.to_string()));
            ui.close();
        }
        if crate::ui::worded_button(ui, true, Icon::JobSetup, tr("Material and origin...")).clicked() {
            self.show_sheet(k);
            self.open_job_setup();
            ui.close();
        }
        if crate::ui::worded_button(ui, true, Icon::Duplicate, tr("Duplicate sheet")).clicked() {
            self.duplicate_sheet(k);
            ui.close();
        }
        if crate::ui::worded_button(ui, count > 1, Icon::Trash, tr("Delete this sheet with its shapes and toolpaths")).clicked() {
            self.show_sheet(k);
            self.delete_sheet();
            ui.close();
        }
    }
}

impl App {
    /// Makes sheet `k` the active one without touching the view or what is chosen: for working
    /// something out on each sheet in turn.
    fn swap_to_sheet(&mut self, k: usize) {
        if k >= self.doc.sheet_count() || k == self.doc.active_sheet as usize {
            return;
        }
        self.doc.keep_active_job();
        self.doc.active_sheet = k as u8;
        self.doc.job = self.doc.sheet_jobs[k].clone();
    }

    /// Each sheet's machine file, from its visible toolpaths with its own material and origin:
    /// (the sheet's name, the file's text), sheets with nothing to cut left out. `problems` gets
    /// what stops a sheet's file, by sheet.
    pub(super) fn sheet_files(&mut self, stem: &str, problems: &mut Vec<String>) -> Vec<(String, String)> {
        let back = self.doc.active_sheet as usize;
        let mut out = Vec::new();
        for k in 0..self.doc.sheet_count() {
            self.swap_to_sheet(k);
            let name = self.doc.sheet_name(k);
            if !self.doc.toolpaths.iter().any(|t| t.visible && self.doc.toolpath_on_side(t)) {
                continue;
            }
            if let Some(problem) = self.output_problem(None) {
                problems.push(format!("{name}: {problem}"));
                continue;
            }
            if let Some(fault) = self.doc.machine.height_faults().first() {
                problems.push(format!("{name}: {}", fault.text()));
                continue;
            }
            if let Some(text) = self.gcode_text_named(None, &format!("{stem} - {name}")) {
                out.push((name, text));
            }
        }
        self.swap_to_sheet(back);
        out
    }

    /// Saves every sheet's machine file at once, beside each other: the name chosen, then the
    /// sheet's name.
    pub(super) fn save_all_sheets_dialog(&mut self) {
        if self.format_missing() {
            return;
        }
        crate::ui::pieces::save_one_file(self.output.one_file);
        self.output_choices().save();
        let ext = self.post_extension(self.posts.index);
        let Some(path) = crate::platform::FileDialog::new()
            .add_filter(tr("Machine file"), &[ext.as_str()])
            .set_file_name(format!("toolpaths.{ext}"))
            .save_file()
        else {
            return;
        };
        let path = crate::ui::pieces::with_extension(path, &ext);
        let stem = path.file_stem().map_or_else(|| "toolpaths".to_string(), |s| s.to_string_lossy().to_string());
        let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let mut problems = Vec::new();
        let files = self.sheet_files(&stem, &mut problems);
        let mut written = 0;
        for (name, text) in files {
            // A sheet's name may hold characters a file name can't.
            let safe: String = name.chars().map(|c| if c.is_alphanumeric() || " -_().".contains(c) { c } else { '_' }).collect();
            let file = dir.join(format!("{stem} - {safe}.{ext}"));
            let bytes = if self.is_planetcnc() { crate::cam::planetcnc::file_bytes(&text) } else { text.into_bytes() };
            if crate::platform::write(&file, bytes).is_ok() {
                written += 1;
            } else {
                problems.push(tf!("{} couldn't be written.", file.display()));
            }
        }
        self.status = tn!(written, "{} machine file saved, one for each sheet.", "{} machine files saved, one for each sheet.", written);
        if !problems.is_empty() {
            self.message = Some(tf!("Some sheets weren't saved:\n\n{}", problems.join("\n")));
        } else if written == 0 {
            self.message = Some(tr("Tick at least one toolpath in the list to save it.").into());
        }
    }

    /// What the sheet chip says: the sheet's name and its number among them, or only the number.
    pub(super) fn sheet_chip_label(&self, compact: bool) -> String {
        let (k, count) = (self.doc.active_sheet as usize + 1, self.doc.sheet_count());
        match (compact, count > 1) {
            (true, _) => format!("{k}/{count}"),
            (false, true) => format!("{}  ({k}/{count})", self.doc.sheet_name(k - 1)),
            (false, false) => self.doc.sheet_name(0),
        }
    }

    /// The sheet chip beside the material's size at the top right: the active sheet's name; a click
    /// lists the sheets to show one, and what can be done with them.
    pub(super) fn sheet_chip(&mut self, ui: &mut egui::Ui, compact: bool) {
        let count = self.doc.sheet_count();
        let text = self.sheet_chip_label(compact);
        let galley = ui.painter().layout_no_wrap(text, FontId::proportional(12.5), crate::ui::theme::TEXT());
        let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 46.0, 24.0), Sense::click());
        paint_sheet_chip(ui.painter(), rect, resp.hovered(), galley);
        crate::ui::label_widget(&resp, tr("Sheets"));
        let resp = resp.on_hover_text(tr("The sheets: each has its own material, origin, shapes and toolpaths."));
        egui::Popup::menu(&resp).width(260.0).show(|ui| self.sheet_chip_menu(ui, count));
    }

    /// What a click on the sheet chip lists: the sheets, to show one, then what can be done with them.
    fn sheet_chip_menu(&mut self, ui: &mut egui::Ui, count: usize) {
        for k in 0..count {
            let job = self.doc.sheet_job(k);
            let n = |v: f64| crate::cam::toolpath::trim(v);
            let line = format!("{}   {} × {} × {} {}", self.doc.sheet_name(k), n(job.width), n(job.height), n(job.thickness), job.unit());
            if ui.selectable_label(k == self.doc.active_sheet as usize, line).clicked() {
                self.show_sheet(k);
                ui.close();
            }
        }
        ui.separator();
        let active = self.doc.active_sheet as usize;
        if crate::ui::worded_button(ui, true, Icon::New, tr("Add a sheet of the job's size")).clicked() {
            self.add_sheet();
            ui.close();
        }
        if crate::ui::worded_button(ui, true, Icon::Duplicate, tr("Duplicate sheet")).clicked() {
            self.duplicate_sheet(active);
            ui.close();
        }
        if crate::ui::worded_button(ui, true, Icon::Edit, tr("Rename sheet")).clicked() {
            self.tp_list.sheet_rename = Some((active, self.doc.sheet_name(active)));
            ui.close();
        }
        if crate::ui::worded_button(ui, true, Icon::JobSetup, tr("Material and origin...")).clicked() {
            self.open_job_setup();
            ui.close();
        }
        if crate::ui::worded_button(ui, count > 1, Icon::Trash, tr("Delete this sheet with its shapes and toolpaths")).clicked() {
            self.delete_sheet();
            ui.close();
        }
    }
}

/// The ground of a sheet that isn't worked on: the sheet's colour, half faded into the bench's,
/// a little less under the pointer.
fn paint_greyed_sheet(painter: &egui::Painter, r: Rect, lit: bool) {
    let ground = crate::ui::theme::SHEET;
    let bench = crate::ui::theme::WORKSPACE();
    let share = if lit { 0.62 } else { 0.5 };
    let mix = |a: u8, b: u8| (a as f32 * share + b as f32 * (1.0 - share)) as u8;
    painter.rect_filled(r, 0.0, Color32::from_rgb(mix(ground.r(), bench.r()), mix(ground.g(), bench.g()), mix(ground.b(), bench.b())));
    painter.rect_stroke(
        r,
        0.0,
        Stroke::new(if lit { 1.6 } else { 1.0 }, if lit { crate::ui::theme::ACCENT } else { Color32::from_gray(120) }),
        egui::StrokeKind::Middle,
    );
}

/// The sheet chip: its rounded ground, two sheets one over the other, the name, and the arrow
/// that says it opens a list.
fn paint_sheet_chip(painter: &egui::Painter, rect: Rect, lit: bool, galley: std::sync::Arc<egui::Galley>) {
    painter.rect(
        rect,
        12.0,
        if lit { crate::ui::theme::BUTTON_HOVER() } else { crate::ui::theme::CARD() },
        Stroke::NONE,
        egui::StrokeKind::Inside,
    );
    // Two sheets, one over the other.
    let at = rect.left_center() + vec2(14.0, 0.0);
    for (d, alpha) in [(vec2(2.5, -2.5), 150u8), (vec2(-1.5, 1.5), 255)] {
        let r = Rect::from_center_size(at + d, vec2(11.0, 8.0));
        let c = crate::ui::theme::ACCENT;
        painter.rect_filled(r, 1.0, crate::ui::theme::CARD());
        painter.rect_stroke(
            r,
            1.0,
            Stroke::new(1.3, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)),
            egui::StrokeKind::Middle,
        );
    }
    painter.galley(pos2(rect.left() + 27.0, rect.center().y - galley.size().y / 2.0), galley, crate::ui::theme::TEXT());
    let c = pos2(rect.right() - 11.0, rect.center().y);
    painter.add(Shape::convex_polygon(
        vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)],
        crate::ui::theme::MUTED(),
        Stroke::NONE,
    ));
}
