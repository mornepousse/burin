//! Several sheets side by side. Each sheet has its own material and origin, its own shapes and its
//! own toolpaths. The sheet being worked on is drawn as usual; the others lie beside it, in order
//! along their bottom edges, greyed with their shapes and toolpaths, and a click on one makes it the
//! sheet worked on.

use crate::app::*;
use crate::i18n::tr;
use egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke};

impl App {
    /// Where sheet `k` is drawn, on the screen.
    pub(crate) fn sheet_rect(&self, k: usize) -> Rect {
        let job = self.doc.sheet_job(k);
        let dx = self.doc.sheet_shift(k);
        Rect::from_two_pos(self.to_screen([dx, 0.0]), self.to_screen([dx + job.width, job.height]))
    }

    /// The greyed sheet under the pointer, if any.
    pub(crate) fn sheet_at(&self, p: Pos2) -> Option<usize> {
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
    pub(crate) fn paint_other_sheets(&self, painter: &egui::Painter, hovered: Option<usize>) {
        let count = self.doc.sheet_count();
        if count < 2 {
            return;
        }
        let view = painter.clip_rect();
        let active = self.doc.active_sheet as usize;
        let ground = crate::theme::SHEET;
        for k in (0..count).filter(|k| *k != active) {
            let r = self.sheet_rect(k);
            if !r.expand(30.0).intersects(view) {
                continue;
            }
            let lit = hovered == Some(k);
            let dx = self.doc.sheet_shift(k);
            let job = self.doc.sheet_job(k);
            // The sheet's colour, half faded into the bench's.
            let bench = crate::theme::WORKSPACE();
            let share = if lit { 0.62 } else { 0.5 };
            let mix = |a: u8, b: u8| (a as f32 * share + b as f32 * (1.0 - share)) as u8;
            painter.rect_filled(r, 0.0, Color32::from_rgb(mix(ground.r(), bench.r()), mix(ground.g(), bench.g()), mix(ground.b(), bench.b())));
            painter.rect_stroke(r, 0.0, Stroke::new(if lit { 1.6 } else { 1.0 }, if lit { crate::theme::ACCENT } else { Color32::from_gray(120) }), egui::StrokeKind::Middle);
            let at = |p: [f64; 2]| self.to_screen([p[0] + dx, p[1]]);
            // Its shapes, in grey.
            if self.show_vectors {
                let ink = Stroke::new(1.0, Color32::from_rgba_unmultiplied(40, 44, 52, if lit { 230 } else { 170 }));
                let shown = |v: &&Vector| v.sheet as usize == k && (!job.two_sided || v.face == 0) && self.doc.layers.get(v.layer).is_none_or(|l| l.visible);
                for v in self.doc.vectors.iter().filter(shown) {
                    for p in &v.paths {
                        let pts: Vec<Pos2> = p.pts.iter().map(|q| at(*q)).collect();
                        painter.add(if p.closed { Shape::closed_line(pts, ink) } else { Shape::line(pts, ink) });
                    }
                }
            }
            // Its toolpaths' cuts, faded in their colour.
            if self.show_toolpaths {
                for t in self.doc.toolpaths.iter().filter(|t| t.sheet as usize == k && t.visible && (!job.two_sided || t.face == 0)) {
                    let c = Color32::from_rgba_unmultiplied(t.color[0], t.color[1], t.color[2], if lit { 170 } else { 110 });
                    let mut run: Vec<Pos2> = Vec::new();
                    for m in crate::toolpath::working_moves(&t.moves) {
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
            // Its origin, faded.
            let o = at(job.origin());
            let mark = Stroke::new(1.4, Color32::from_rgba_unmultiplied(255, 138, 40, 130));
            painter.line_segment([o, o + vec2(12.0, 0.0)], mark);
            painter.line_segment([o, o - vec2(0.0, 12.0)], mark);
            painter.circle_stroke(o, 4.0, mark);
        }
        // Every sheet's name and size above it, the one worked on in the accent colour.
        for k in 0..count {
            let r = self.sheet_rect(k);
            if !r.expand(30.0).intersects(view) {
                continue;
            }
            let colour = if k == active { crate::theme::ACCENT } else { crate::theme::MUTED() };
            painter.text(pos2(r.left(), r.top() - 5.0), Align2::LEFT_BOTTOM, self.sheet_caption(k), FontId::proportional(12.0), colour);
        }
    }
}

impl App {
    /// Gives sheet `k` a name (an empty one goes back to "Sheet n").
    pub(crate) fn rename_sheet(&mut self, k: usize, name: &str) {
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
    pub(crate) fn duplicate_sheet(&mut self, k: usize) {
        if k >= self.doc.sheet_count() || self.doc.sheet_count() >= u8::MAX as usize {
            return;
        }
        self.checkpoint();
        self.doc.keep_active_job();
        let new = self.doc.sheet_count() as u8;
        let job = self.doc.sheet_job(k).clone();
        // New ids for the shapes (and what groups hold), and new pieces, so nothing is shared.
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
        let toolpaths: Vec<Toolpath> = self.doc.toolpaths.iter().filter(|t| t.sheet as usize == k).cloned().map(|mut t| {
            t.sheet = new;
            t.op.source = t.op.source.iter().map(|id| *ids.get(id).unwrap_or(id)).collect();
            t
        }).collect();
        self.doc.toolpaths.extend(toolpaths);
        self.doc.extra_sheets += 1;
        self.doc.sheet_jobs.push(job);
        let name = tf!("{} (copy)", self.doc.sheet_name(k));
        while self.doc.sheet_names.len() < new as usize {
            self.doc.sheet_names.push(String::new());
        }
        self.doc.sheet_names.push(name);
        self.show_sheet(new as usize);
        if self.auto_fit {
            self.last_rect = egui::Rect::NOTHING;
        }
        self.dirty = true;
    }

    /// The sheets' tabs along the bottom of the 2D view: a click shows one, a double click renames
    /// it, a right click opens its menu; + adds a sheet.
    pub(crate) fn sheet_tabs(&mut self, ui: &mut egui::Ui, view: Rect) {
        use crate::icons::Icon;
        let count = self.doc.sheet_count();
        let font = FontId::proportional(12.0);
        let mut x = view.left() + 6.0;
        let y = view.bottom() - 26.0;
        let active = self.doc.active_sheet as usize;
        let mut show = None;
        for k in 0..count {
            let name = self.doc.sheet_name(k);
            let renaming = self.sheet_rename.as_ref().is_some_and(|(r, _)| *r == k);
            let galley = ui.painter().layout_no_wrap(name.clone(), font.clone(), crate::theme::TEXT());
            let w = if renaming { 130.0 } else { galley.size().x + 18.0 };
            let r = Rect::from_min_size(pos2(x, y), vec2(w, 22.0));
            x += w + 3.0;
            let on = k == active;
            let fill = if on { crate::theme::ACCENT_SOFT() } else { crate::theme::CARD() };
            ui.painter().rect_filled(r, 5.0, fill);
            if on {
                ui.painter().rect_stroke(r, 5.0, Stroke::new(1.2, crate::theme::ACCENT), egui::StrokeKind::Inside);
            }
            if renaming {
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(2.0)));
                let mut text = self.sheet_rename.as_ref().map(|(_, t)| t.clone()).unwrap_or_default();
                let edit = child.add(egui::TextEdit::singleline(&mut text).desired_width(w - 8.0));
                edit.request_focus();
                if let Some((_, t)) = &mut self.sheet_rename {
                    *t = text.clone();
                }
                if edit.lost_focus() || child.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.sheet_rename = None;
                    self.rename_sheet(k, &text);
                }
                continue;
            }
            let resp = ui.interact(r, ui.scope_id().with(("sheet-tab", k)), Sense::click());
            let colour = if on { crate::theme::TEXT() } else { crate::theme::MUTED() };
            ui.painter().galley(pos2(r.left() + 9.0, r.center().y - galley.size().y / 2.0), galley, colour);
            crate::ui::label_widget(&resp, &name);
            if resp.double_clicked() {
                self.sheet_rename = Some((k, name.clone()));
            } else if resp.clicked() {
                show = Some(k);
            }
            resp.context_menu(|ui| {
                ui.set_min_width(220.0);
                if crate::ui::worded_button(ui, true, Icon::Edit, tr("Rename sheet")).clicked() {
                    self.sheet_rename = Some((k, name.clone()));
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
            });
        }
        let plus = Rect::from_min_size(pos2(x, y), vec2(24.0, 22.0));
        let resp = ui.interact(plus, ui.scope_id().with("sheet-add"), Sense::click()).on_hover_text(tr("Add a sheet of the job's size"));
        ui.painter().rect_filled(plus, 5.0, if resp.hovered() { crate::theme::BUTTON_HOVER() } else { crate::theme::CARD() });
        ui.painter().text(plus.center(), Align2::CENTER_CENTER, "+", FontId::proportional(15.0), crate::theme::TEXT());
        crate::ui::label_widget(&resp, tr("Add a sheet of the job's size"));
        if resp.clicked() {
            self.add_sheet();
        }
        if let Some(k) = show {
            self.show_sheet(k);
        }
    }
}
