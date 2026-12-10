//! The job setup form: size, units, faces, the stock picture, and confirming or cancelling it.

use crate::i18n::tr;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, ACCENT, INPUT, MUTED, PANEL, TEXT};
use crate::ui::*;
use egui::{pos2, vec2, Align2, Color32, FontId, Frame, Margin, Rect, RichText, Sense, Shape, Stroke, Ui};

/// How the board lies on the stock picture: its proportions, its scale and where it stands.
struct BoardPicture {
    /// The card the picture is drawn on.
    area: Rect,
    /// The board's width, depth and thickness, as shares of its longest side.
    a: f32,
    b: f32,
    t: f32,
    /// How far one unit of depth goes to the right and up the picture.
    dx: f32,
    dy: f32,
    /// Points on the screen for the longest side.
    s: f32,
    /// The foot of the board's front left edge.
    offset: egui::Pos2,
    /// Where the sizes written right of the board start.
    sizes_x: f32,
}

impl BoardPicture {
    /// Takes the picture's room in the form and works out how the board fits in it.
    fn lay_out(job: &Job, ui: &mut Ui) -> Self {
        let w = ui.available_width();
        // The board in proportion, a thin one drawn thin (but never thinner than the two height
        // spots need): its depth goes back at an angle, shortened, as on a drawing of a part.
        let big = job.width.max(job.height).max(crate::geom::SAME);
        let (a, b) = ((job.width / big) as f32, (job.height / big) as f32);
        let (dx, dy) = (0.7 * 40f32.to_radians().cos(), -0.7 * 40f32.to_radians().sin());
        let (left, right, top, bottom) = (30.0, 74.0, 16.0, 38.0);
        let s = (w - left - right) / (a + b * dx);
        // A picture too narrow for its margins would ask for more than 0.3: it gets 0.3.
        let t = ((job.thickness / big) as f32).clamp((12.0 / s.max(1e-3)).min(0.3), 0.3);
        let tall = (b * -dy + t) * s;
        let (area, _) = ui.allocate_exact_size(vec2(w, tall + top + bottom), Sense::hover());
        let offset = pos2(area.left() + left, area.top() + top + b * -dy * s + t * s);
        BoardPicture { area, a, b, t, dx, dy, s, offset, sizes_x: area.right() - right + 8.0 }
    }

    /// Where a point of the board is on the screen: across, back and up.
    fn at(&self, x: f32, y: f32, z: f32) -> egui::Pos2 {
        self.offset + vec2(x + y * self.dx, y * self.dy - z) * self.s
    }

    /// The front, the right side and the top of the board.
    fn paint_faces(&self, p: &egui::Painter) {
        let (a, b, t) = (self.a, self.b, self.t);
        let at = |x: f32, y: f32, z: f32| self.at(x, y, z);
        let edge = Stroke::new(1.0, Color32::from_rgb(90, 28, 0));
        let face = |pts: [egui::Pos2; 4], fill: Color32| {
            p.add(Shape::convex_polygon(pts.to_vec(), fill, edge));
        };
        face([at(0.0, 0.0, 0.0), at(a, 0.0, 0.0), at(a, 0.0, t), at(0.0, 0.0, t)], Color32::from_rgb(255, 122, 0));
        face([at(a, 0.0, 0.0), at(a, b, 0.0), at(a, b, t), at(a, 0.0, t)], Color32::from_rgb(224, 74, 0));
        face([at(0.0, 0.0, t), at(a, 0.0, t), at(a, b, t), at(0.0, b, t)], Color32::from_rgb(255, 180, 0));
    }

    /// Width under the front, depth beside the receding right side, thickness right of the
    /// front right edge.
    fn paint_sizes(&self, p: &egui::Painter, job: &Job) {
        let (a, b, t, dx, s) = (self.a, self.b, self.t, self.dx, self.s);
        let at = |x: f32, y: f32, z: f32| self.at(x, y, z);
        let unit = job.unit();
        let size = |v: f64| format!("{} {unit}", crate::cam::toolpath::trim(v));
        let caption = |pos: egui::Pos2, text: String, align: Align2| {
            p.text(pos, align, text, FontId::proportional(11.5), TEXT());
        };
        caption(at(a / 2.0, 0.0, 0.0) + vec2(0.0, 3.0), size(job.width), Align2::CENTER_TOP);
        let x_label = self.sizes_x;
        for (edge_mid, y, text) in [
            (at(a, b * 0.5, t), at(a, b * 0.75, t).y - 6.0, size(job.height)),
            (at(a + b * dx * 0.5, b * 0.5, t * 0.5) - vec2(b * dx * 0.5 * s, 0.0), at(a, b * 0.15, 0.0).y + 6.0, size(job.thickness)),
        ] {
            let label_at = pos2(x_label, y);
            p.line_segment([edge_mid, label_at - vec2(3.0, 0.0)], Stroke::new(1.0, MUTED()));
            caption(label_at, text, Align2::LEFT_CENTER);
        }
    }
}

impl App {
    pub(super) fn open_job_setup(&mut self) {
        // Already open: keep the state it started from, so Cancel still goes all the way back.
        if !matches!(self.left, LeftForm::Job { .. }) {
            self.left = LeftForm::Job { backup: Some(Box::new(self.doc.clone())), first: false };
            // The form changes the job as it is typed: a step undone before can't be redone over
            // it, or Redo would bring back the old job and lose what was typed.
            self.redo.clear();
        }
        self.left_open = true;
        self.view2d.auto_fit = true;
        self.view3d = false;
    }

    pub(super) fn job_setup(&mut self, ui: &mut Ui) {
        let before = serde_json::to_string(&self.doc.job).ok();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.job_setup_body(ui));
        // The form changes the job as it is typed: a step undone before can't be redone over it,
        // or Redo would bring back the old job and lose what was typed.
        if serde_json::to_string(&self.doc.job).ok() != before {
            self.redo.clear();
        }
    }

    fn job_setup_body(&mut self, ui: &mut Ui) {
        // Burin's own layout: the board drawn large, with its sizes along its edges and the zero
        // picked on it, then a few rows of pills and boxes, the rarer settings last.
        Frame::new().fill(PANEL()).corner_radius(6).inner_margin(Margin::same(6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            job_setup_head(ui);
            self.stock_picture(ui);
            // Size, in one row, with the units beside it.
            let mut size_changed = self.job_size_row(ui);
            size_changed |= self.sheet_sizes(ui);
            self.sacrificial_board_row(ui);
            size_changed |= self.job_units_row(ui);
            self.job_faces_rows(ui);
            self.job_more_settings(ui);
            ui.add_space(4.0);
            self.job_setup_buttons(ui);
            if size_changed {
                self.view2d.auto_fit = true;
                self.view2d.rect = Rect::NOTHING;
                self.carve.sim = None;
                self.model_dirty = true;
            }
        });
    }

    /// Width, depth and thickness side by side. True when a size was changed.
    fn job_size_row(&mut self, ui: &mut Ui) -> bool {
        let mut size_changed = false;
        icon_caps(ui, Icon::Measure, tr("Size"));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (k, caption) in [(0, tr("width")), (1, tr("depth")), (2, tr("thickness"))] {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let value = match k {
                        0 => &mut self.doc.job.width,
                        1 => &mut self.doc.job.height,
                        _ => &mut self.doc.job.thickness,
                    };
                    // A size of nothing or less isn't taken: the box keeps its last good value.
                    let before = *value;
                    if number(ui, value, 50.0) {
                        if *value > 0.0 && value.is_finite() {
                            size_changed = true;
                        } else {
                            *value = before;
                        }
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
    fn sacrificial_board_row(&mut self, ui: &mut Ui) {
        let unit = self.doc.job.unit();
        if labelled(ui, tr("Sacrificial board"), 0.0, &mut self.doc.job.spoil_board, 44.0, unit) {
            self.doc.job.spoil_board = self.doc.job.spoil_board.max(0.0);
        }
        ui.label(RichText::new(tr("Cutting into it brings no warning; going past it does.")).size(11.0).color(MUTED()));
    }

    /// Millimetres or inches. True when the units were changed.
    fn job_units_row(&mut self, ui: &mut Ui) -> bool {
        let mut size_changed = false;
        ui.horizontal(|ui| {
            icon_caps(ui, Icon::Grid, tr("Units"));
            ui.add_space(8.0);
            let inches = self.doc.job.units == Units::Inches;
            match pills(ui, &["mm", tr("inches")], if inches { 1 } else { 0 }) {
                Some(0) if inches => {
                    self.doc.set_units(Units::Mm);
                    size_changed = true;
                }
                Some(1) if !inches => {
                    self.doc.set_units(Units::Inches);
                    size_changed = true;
                }
                _ => {}
            }
        });
        size_changed
    }

    /// One face or two, and which way the board is turned between them.
    fn job_faces_rows(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            icon_caps(ui, Icon::SideTop, tr("Faces"));
            ui.add_space(8.0);
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::OneFace), tr("One face")), (Some(Pic::TwoFaces), tr("Two faces"))],
                usize::from(self.doc.job.two_sided),
            ) {
                self.doc.job.two_sided = k == 1;
            }
        });
        if self.doc.job.two_sided {
            ui.horizontal(|ui| {
                icon_caps(ui, if self.doc.job.flip_around_y { Icon::FlipAroundY } else { Icon::FlipAroundX }, tr("Turned"));
                ui.add_space(8.0);
                let around_y = self.doc.job.flip_around_y;
                if let Some(k) = pictured_pills(
                    ui,
                    &[(Some(Pic::FlipLeftRight), tr("left to right")), (Some(Pic::FlipTopBottom), tr("top to bottom"))],
                    if around_y { 0 } else { 1 },
                ) {
                    if (k == 0) != around_y {
                        self.change_flip_direction();
                    }
                }
            });
        }
    }

    /// The rarer settings, folded away at first.
    fn job_more_settings(&mut self, ui: &mut Ui) {
        egui::CollapsingHeader::new(RichText::new(tr("More settings")).size(12.0).color(MUTED()))
            .id_salt("stock-more")
            .default_open(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.checkbox(&mut self.doc.job.use_offset, tr("Move the origin by"));
                ui.add_enabled_ui(self.doc.job.use_offset, |ui| {
                    ui.horizontal(|ui| {
                        labelled(ui, "X", 14.0, &mut self.doc.job.offset[0], 46.0, "");
                        labelled(ui, "Y", 14.0, &mut self.doc.job.offset[1], 46.0, "");
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(tr("3D detail"));
                    let before = self.doc.job.resolution;
                    egui::ComboBox::from_id_salt("res").selected_text(tr(RESOLUTIONS[before.min(3)].0)).width(150.0).show_ui(ui, |ui| {
                        for (i, r) in RESOLUTIONS.iter().enumerate() {
                            ui.selectable_value(&mut self.doc.job.resolution, i, tr(r.0));
                        }
                    });
                    if self.doc.job.resolution != before {
                        self.model_dirty = true;
                    }
                });
                ui.label(RichText::new(tr(RESOLUTIONS[self.doc.job.resolution.min(3)].1)).size(11.0).color(MUTED()));
                ui.horizontal(|ui| {
                    ui.label(tr("Looks like"));
                    self.look_choice(ui, false);
                });
                self.look_width(ui, false);
            });
    }

    fn job_setup_buttons(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if wide(ui, tr("Cancel"), 74.0).clicked() {
                self.cancel_job();
            }
            ui.add_space((ui.available_width() - 76.0).max(0.0));
            if primary(ui, "OK", 74.0).clicked() {
                self.confirm_job();
            }
        });
    }

    /// The board drawn large in the logo's colours, its sizes written along its edges. The zero
    /// on the sheet is picked by clicking a corner or the middle of its top, and the height zero
    /// by clicking the top or the foot of its front edge.
    fn stock_picture(&mut self, ui: &mut Ui) {
        let board = BoardPicture::lay_out(&self.doc.job, ui);
        let p = ui.painter_at(board.area);
        p.rect_filled(board.area, 8.0, theme::CARD());
        board.paint_faces(&p);
        board.paint_sizes(&p, &self.doc.job);
        self.height_zero_spots(ui, &p, &board);
        self.sheet_zero_spots(ui, &p, &board);
        paint_origin_words(&p, board.area, &self.doc.job);
    }

    /// The height zero: level with the top or the foot of the front edge, just left of it.
    fn height_zero_spots(&mut self, ui: &mut Ui, p: &egui::Painter, board: &BoardPicture) {
        let (edge_top, edge_foot) = (board.at(0.0, 0.0, board.t), board.at(0.0, 0.0, 0.0));
        let z_on_bed = self.doc.job.z_on_bed;
        let rail = edge_top.x - 16.0;
        p.line_segment([pos2(rail, edge_top.y), pos2(rail, edge_foot.y)], Stroke::new(1.0, MUTED()));
        for (spot, on_bed, name) in [(edge_top, false, "Z zero on the material surface"), (edge_foot, true, "Z zero on the machine bed")] {
            let dot = pos2(rail, spot.y);
            p.line_segment([dot, spot], Stroke::new(1.0, MUTED()));
            let resp = ui.interact(Rect::from_center_size(dot, vec2(16.0, 16.0)), ui.scope_id().with(name), Sense::click());
            let chosen = z_on_bed == on_bed;
            p.circle(
                dot,
                if chosen { 5.0 } else { 4.0 },
                if chosen { ACCENT } else { INPUT() },
                Stroke::new(1.0, if resp.hovered() { TEXT() } else { MUTED() }),
            );
            label_widget(&resp, tr(name));
            if resp.on_hover_text(tr(name)).clicked() {
                self.doc.job.z_on_bed = on_bed;
            }
        }
    }

    /// The zero on the sheet: four corners and the middle of the top.
    fn sheet_zero_spots(&mut self, ui: &mut Ui, p: &egui::Painter, board: &BoardPicture) {
        let datum = self.doc.job.datum;
        for (u, v, d) in [
            (0.0, 0.0, Datum::BottomLeft),
            (1.0, 0.0, Datum::BottomRight),
            (0.0, 1.0, Datum::TopLeft),
            (1.0, 1.0, Datum::TopRight),
            (0.5, 0.5, Datum::Centre),
        ] {
            let spot = board.at(u * board.a, v * board.b, board.t);
            let resp = ui.interact(
                Rect::from_center_size(spot, vec2(18.0, 18.0)),
                ui.scope_id().with(("datum", format!("{d:?}"))),
                Sense::click(),
            );
            if datum == d {
                p.circle_filled(spot, 7.0, theme::ON_ACCENT);
                p.circle_stroke(spot, 7.0, Stroke::new(2.0, Color32::WHITE));
                p.circle_filled(spot, 3.0, Color32::WHITE);
            } else {
                p.circle(spot, 4.5, Color32::from_white_alpha(if resp.hovered() { 230 } else { 150 }), Stroke::new(1.0, theme::ON_ACCENT));
            }
            label_widget(&resp, &format!("Datum {d:?}"));
            if resp.on_hover_text(tr("Put the origin here")).clicked() {
                self.doc.job.datum = d;
            }
        }
    }

    pub(super) fn confirm_job(&mut self) {
        let j = &mut self.doc.job;
        j.width = j.width.max(0.01);
        j.height = j.height.max(0.01);
        j.thickness = j.thickness.max(0.001);
        // A new job's material is kept for the next new job (its 3D detail only below the
        // highest).
        if matches!(self.left, LeftForm::Job { first: true, .. }) {
            remember_new_job(&self.doc.job);
        }
        // Editing an existing job is one step of undo, and what it affects gets pointed out.
        if let LeftForm::Job { backup: Some(before), .. } = &self.left {
            let (old, new) = (&before.job, &self.doc.job);
            if serde_json::to_string(old).ok() != serde_json::to_string(new).ok() {
                let (w, h) = (new.width, new.height);
                let outside = crate::geom::bbox(self.doc.vectors.iter().flat_map(|v| v.paths.iter())).is_some_and(|(lo, hi)| {
                    lo[0] < -1e-6 || lo[1] < -1e-6 || hi[0] > w + crate::geom::NEAR || hi[1] > h + crate::geom::NEAR
                });

                self.status =
                    if outside { tr("Job changed: some shapes are now outside the job.").into() } else { tr("Job changed.").into() };
                // The form open was just found to be this one, with its backup.
                let LeftForm::Job { backup: Some(mut before), .. } = std::mem::replace(&mut self.left, LeftForm::None) else {
                    unreachable!()
                };
                self.material_accepted(&before);
                self.undo.keep(&mut before);
                self.redo.clear();
                self.dirty = true;
            }
        }
        self.left = LeftForm::None;
        self.view2d.auto_fit = true;
        self.view2d.rect = Rect::NOTHING;
        self.model_dirty = true;
        self.carve.sim = None;
        self.bump_surface();
    }

    fn cancel_job(&mut self) {
        match std::mem::replace(&mut self.left, LeftForm::None) {
            LeftForm::Job { backup: Some(doc), .. } => {
                self.doc = *doc;
                self.view2d.auto_fit = true;
                self.view2d.rect = Rect::NOTHING;
                self.model_dirty = true;
                self.carve.sim = None;
            }
            LeftForm::Job { first: true, .. } => self.screen = Screen::Start,
            other => self.left = other,
        }
    }
}

/// A small slab of wood, used as the picture in several panels.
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
fn job_setup_head(ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
        icons::paint(ui.painter(), r, Icon::JobSetup, true);
        bold_sized(ui, tr("Stock & origin"), 15.0, TEXT());
    });
}

/// Where the origin is, in words, at the foot of the stock picture.
fn paint_origin_words(p: &egui::Painter, area: Rect, job: &Job) {
    let where_ = match job.datum {
        Datum::BottomLeft => tr("front left"),
        Datum::BottomRight => tr("front right"),
        Datum::TopLeft => tr("back left"),
        Datum::TopRight => tr("back right"),
        Datum::Centre => tr("middle"),
        Datum::Left => tr("middle of the left side"),
        Datum::Right => tr("middle of the right side"),
        Datum::Top => tr("middle of the back"),
        Datum::Bottom => tr("middle of the front"),
    };
    let height = if job.z_on_bed { tr("on the bed") } else { tr("on top") };
    p.text(
        area.left_bottom() + vec2(8.0, -6.0),
        Align2::LEFT_BOTTOM,
        tr("Origin: {where}, Z {height}").replace("{where}", where_).replace("{height}", height),
        FontId::proportional(11.0),
        MUTED(),
    );
}
