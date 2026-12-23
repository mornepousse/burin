//! The job setup form: size, units, faces, the stock picture, and confirming or cancelling it.

use crate::i18n::tr;
use crate::project::{Doc, Units, RESOLUTIONS};
use crate::ui::faces;
use crate::ui::icons::{self, Icon};
use crate::ui::model::boardpicture;
use crate::ui::theme::{MUTED, PANEL, TEXT};
use crate::ui::*;
use egui::{vec2, Color32, Frame, Margin, Rect, RichText, Sense, Shape, Stroke, Ui};

mod stock_picture;

impl App {
    pub(super) fn open_job_setup(&mut self) {
        // Already open: keep the state it started from, so Cancel still goes all the way back.
        if !matches!(self.drawing.in_hand.form, LeftForm::Job { .. }) {
            self.drawing.in_hand.form = LeftForm::Job { backup: Some(Box::new(self.work.doc.clone())), first: false };
            // The form changes the job as it is typed: a step undone before can't be redone over
            // it, or Redo would bring back the old job and lose what was typed.
            self.work.redo.clear();
        }
        self.layout.left_open = true;
        self.drawing.view2d.camera.auto_fit = true;
        self.layout.view3d = false;
    }

    pub(super) fn job_setup(&mut self, ui: &mut Ui) {
        let before = serde_json::to_string(&self.work.doc.job).ok();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.job_setup_body(ui));
        // The form changes the job as it is typed: a step undone before can't be redone over it,
        // or Redo would bring back the old job and lose what was typed.
        if serde_json::to_string(&self.work.doc.job).ok() != before {
            self.work.redo.clear();
        }
    }

    fn job_setup_body(&mut self, ui: &mut Ui) {
        // Burin's own layout: the board drawn large, with its sizes along its edges and the zero
        // picked on it, then a few rows of pills and boxes, the rarer settings last.
        Frame::new().fill(PANEL()).corner_radius(6).inner_margin(Margin::same(6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            let closing = job_setup_head(ui);
            stock_picture::stock_picture(&mut self.work.doc, ui);
            // Size, in one row, with the units beside it.
            let mut size_changed = job_size_row(&mut self.work.doc, ui);
            size_changed |= self.files.project_templates.sheet_sizes(&mut self.work.doc, ui);
            sacrificial_board_row(&mut self.work.doc, ui);
            size_changed |= job_units_row(&mut self.work.doc, ui);
            job_faces_rows(&mut self.work, ui);
            job_more_settings(&mut self.work, ui);
            ui.add_space(4.0);
            self.job_setup_buttons(ui, closing);
            if size_changed {
                self.drawing.view2d.camera.auto_fit = true;
                self.drawing.view2d.camera.rect = Rect::NOTHING;
                self.model3d.view.carve.sim = None;
                self.work.model_dirty = true;
            }
        });
    }

    /// OK and Cancel. `closing`: the cross at the form's top was clicked, which cancels as Cancel does.
    fn job_setup_buttons(&mut self, ui: &mut Ui, closing: bool) {
        ui.horizontal(|ui| {
            // As in every form: the main button on the left, the one that leaves on the right.
            if primary(ui, "OK", 74.0).clicked() {
                self.confirm_job();
            }
            ui.add_space((ui.available_width() - 76.0).max(0.0));
            if wide(ui, tr("Cancel"), 74.0).clicked() || closing {
                self.cancel_job();
            }
        });
    }

    pub(super) fn confirm_job(&mut self) {
        let j = &mut self.work.doc.job;
        j.set_width(j.width().max(0.01));
        j.set_height(j.height().max(0.01));
        j.set_thickness(j.thickness().max(0.001));
        // A new job's material is kept for the next new job (its 3D detail only below the
        // highest).
        if matches!(self.drawing.in_hand.form, LeftForm::Job { first: true, .. }) {
            remember_new_job(&self.work.doc.job);
        }
        // Editing an existing job is one step of undo, and what it affects gets pointed out.
        if let LeftForm::Job { backup: Some(before), .. } = &self.drawing.in_hand.form {
            let (old, new) = (&before.job, &self.work.doc.job);
            if serde_json::to_string(old).ok() != serde_json::to_string(new).ok() {
                let (w, h) = (new.width(), new.height());
                let outside = crate::geom::bbox(self.work.doc.vectors.iter().flat_map(|v| v.paths.iter())).is_some_and(|(lo, hi)| {
                    lo[0] < -1e-6 || lo[1] < -1e-6 || hi[0] > w + crate::geom::NEAR || hi[1] > h + crate::geom::NEAR
                });

                self.work.notices.status =
                    if outside { tr("Job changed: some shapes are now outside the job.").into() } else { tr("Job changed.").into() };
                // The form open was just found to be this one, with its backup.
                if let LeftForm::Job { backup: Some(mut before), .. } = std::mem::replace(&mut self.drawing.in_hand.form, LeftForm::None) {
                    self.machining.stale.material_accepted(&mut self.work, &before);
                    self.work.undo.keep(&mut before);
                    self.work.redo.clear();
                    self.work.dirty = true;
                }
            }
        }
        self.drawing.in_hand.form = LeftForm::None;
        self.drawing.view2d.camera.auto_fit = true;
        self.drawing.view2d.camera.rect = Rect::NOTHING;
        self.work.model_dirty = true;
        self.model3d.view.carve.sim = None;
        self.model3d.view.bump_surface();
    }

    fn cancel_job(&mut self) {
        match std::mem::replace(&mut self.drawing.in_hand.form, LeftForm::None) {
            LeftForm::Job { backup: Some(doc), .. } => {
                self.work.doc = *doc;
                self.drawing.view2d.camera.auto_fit = true;
                self.drawing.view2d.camera.rect = Rect::NOTHING;
                self.work.model_dirty = true;
                self.model3d.view.carve.sim = None;
            }
            // A new project given up: the one it was opened beside comes back, if any.
            LeftForm::Job { first: true, .. } => {
                if self.files.drop_tab_here(&mut self.work) {
                    self.after_tab_change();
                } else {
                    self.layout.screen = Screen::Start;
                }
            }
            other => self.drawing.in_hand.form = other,
        }
    }
}

/// A point on the top of the wood block: 0,0 is the job's bottom left corner, 1,1 its top right.
pub(super) fn wood_top_point(r: Rect, u: f32, v: f32) -> egui::Pos2 {
    let c = r.center();
    let (w, h) = (r.width() * 0.46, r.height() * 0.36);
    let (bottom_left, bottom_right) = (c + vec2(-w, h * 0.1), c + vec2(w * 0.55, h * 0.1));
    let (top_left, top_right) = (c + vec2(-w * 0.55, -h), c + vec2(w, -h));
    let low = bottom_left.lerp(bottom_right, u);
    let high = top_left.lerp(top_right, u);
    low.lerp(high, v)
}

/// The material as a slab, coloured like the logo's block: a gold top face on orange sides, with a
/// dark brown outline. Burin's own picture of the job, wherever the material is shown small.
pub(super) fn wood_block(p: &egui::Painter, r: Rect) {
    let c = r.center();
    let (w, h) = (r.width() * 0.46, r.height() * 0.36);
    let top = vec![c + vec2(-w * 0.55, -h), c + vec2(w, -h), c + vec2(w * 0.55, h * 0.1), c + vec2(-w, h * 0.1)];
    let side = vec![c + vec2(-w, h * 0.1), c + vec2(w * 0.55, h * 0.1), c + vec2(w * 0.55, h), c + vec2(-w, h)];
    let end = vec![c + vec2(w * 0.55, h * 0.1), c + vec2(w, -h), c + vec2(w, h * 0.1), c + vec2(w * 0.55, h)];
    let edge = Stroke::new(1.0, Color32::from_rgb(90, 28, 0));
    p.add(Shape::convex_polygon(side, Color32::from_rgb(255, 122, 0), edge));
    p.add(Shape::convex_polygon(end, Color32::from_rgb(224, 74, 0), edge));
    p.add(Shape::convex_polygon(top, Color32::from_rgb(255, 180, 0), edge));
}

/// Where the machine's zero is, on the slab: a white crosshair in a ring.
pub(super) fn zero_marker(p: &egui::Painter, at: egui::Pos2) {
    let white = Stroke::new(1.4, Color32::WHITE);
    p.circle_stroke(at, 4.0, white);
    p.line_segment([at - vec2(7.0, 0.0), at + vec2(7.0, 0.0)], white);
    p.line_segment([at - vec2(0.0, 7.0), at + vec2(0.0, 7.0)], white);
}

/// The title of the stock and origin form.
/// The form's title, with the cross that cancels it: whether that was clicked.
fn job_setup_head(ui: &mut Ui) -> bool {
    head_with_close(ui, |ui| {
        let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
        icons::paint(ui.painter(), r, Icon::JobSetup, true);
        bold_sized(ui, tr("Stock & origin"), 15.0, TEXT());
    })
}

/// Width, depth and thickness side by side. True when a size was changed.
fn job_size_row(doc: &mut Doc, ui: &mut Ui) -> bool {
    let mut size_changed = false;
    icon_caps(ui, Icon::Measure, tr("Size"));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (k, caption) in [(0, tr("width")), (1, tr("depth")), (2, tr("thickness"))] {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let mut value = match k {
                    0 => doc.job.width(),
                    1 => doc.job.height(),
                    _ => doc.job.thickness(),
                };
                // A size of nothing or less isn't taken: the box keeps its last good value.
                if number(ui, &mut value, 50.0) && value > 0.0 && value.is_finite() {
                    match k {
                        0 => doc.job.set_width(value),
                        1 => doc.job.set_height(value),
                        _ => doc.job.set_thickness(value),
                    }
                    size_changed = true;
                }
                ui.label(RichText::new(caption).size(10.5).color(MUTED()));
            });
            if k < 2 {
                ui.label(RichText::new("×").color(MUTED()));
            }
        }
    });
    size_changed
}

/// What the board lies on stays in sight: it decides when a cut too deep is warned about.
fn sacrificial_board_row(doc: &mut Doc, ui: &mut Ui) {
    let unit = doc.job.unit();
    let mut spoil_board = doc.job.spoil_board();
    if labelled(ui, tr("Sacrificial board"), 0.0, &mut spoil_board, 44.0, unit) {
        doc.job.set_spoil_board(spoil_board);
    }
    ui.label(RichText::new(tr("Cutting into it brings no warning; going past it does.")).size(11.0).color(MUTED()));
}

/// Millimetres or inches. True when the units were changed.
fn job_units_row(doc: &mut Doc, ui: &mut Ui) -> bool {
    let mut size_changed = false;
    ui.horizontal(|ui| {
        icon_caps(ui, Icon::Grid, tr("Units"));
        ui.add_space(8.0);
        let inches = doc.job.units == Units::Inches;
        match pills(ui, &["mm", tr("inches")], if inches { 1 } else { 0 }) {
            Some(0) if inches => {
                doc.set_units(Units::Mm);
                size_changed = true;
            }
            Some(1) if !inches => {
                doc.set_units(Units::Inches);
                size_changed = true;
            }
            _ => {}
        }
    });
    size_changed
}

/// One face or two, and which way the board is turned between them.
fn job_faces_rows(work: &mut Work, ui: &mut Ui) {
    ui.horizontal(|ui| {
        icon_caps(ui, Icon::SideTop, tr("Faces"));
        ui.add_space(8.0);
        if let Some(k) = pictured_pills(
            ui,
            &[(Some(Pic::OneFace), tr("One face")), (Some(Pic::TwoFaces), tr("Two faces"))],
            usize::from(work.doc.job.two_sided),
        ) {
            work.doc.job.two_sided = k == 1;
        }
    });
    if work.doc.job.two_sided {
        ui.horizontal(|ui| {
            icon_caps(ui, if work.doc.job.flip_around_y { Icon::FlipAroundY } else { Icon::FlipAroundX }, tr("Turned"));
            ui.add_space(8.0);
            let around_y = work.doc.job.flip_around_y;
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::FlipLeftRight), tr("left to right")), (Some(Pic::FlipTopBottom), tr("top to bottom"))],
                if around_y { 0 } else { 1 },
            ) {
                if (k == 0) != around_y {
                    faces::change_flip_direction(work);
                }
            }
        });
    }
}

/// The rarer settings, folded away at first.
fn job_more_settings(work: &mut Work, ui: &mut Ui) {
    egui::CollapsingHeader::new(RichText::new(tr("More settings")).size(12.0).color(MUTED()))
        .id_salt("stock-more")
        .default_open(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let (mut use_offset, mut offset) = (work.doc.job.use_offset(), work.doc.job.offset());
            if ui.checkbox(&mut use_offset, tr("Move the origin by")).changed() {
                work.doc.job.set_use_offset(use_offset);
            }
            ui.add_enabled_ui(use_offset, |ui| {
                ui.horizontal(|ui| {
                    let x = labelled(ui, "X", 14.0, &mut offset[0], 46.0, "");
                    if labelled(ui, "Y", 14.0, &mut offset[1], 46.0, "") || x {
                        work.doc.job.set_offset(offset);
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label(tr("3D detail"));
                let before = work.doc.job.resolution;
                egui::ComboBox::from_id_salt("res").selected_text(tr(RESOLUTIONS[before.min(3)].0)).width(150.0).show_ui(ui, |ui| {
                    for (i, r) in RESOLUTIONS.iter().enumerate() {
                        ui.selectable_value(&mut work.doc.job.resolution, i, tr(r.0));
                    }
                });
                if work.doc.job.resolution != before {
                    work.model_dirty = true;
                }
            });
            ui.label(RichText::new(tr(RESOLUTIONS[work.doc.job.resolution.min(3)].1)).size(11.0).color(MUTED()));
            ui.horizontal(|ui| {
                ui.label(tr("Looks like"));
                boardpicture::look_choice(work, ui, false);
            });
            boardpicture::look_width(work, ui, false);
        });
}
