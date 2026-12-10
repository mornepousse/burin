//! The window: menus, side panels, forms and the status bar.

use crate::app::*;
use crate::geom;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::toolpath::{self, Order, Side};
use egui::{pos2, vec2, Align2, Color32, FontId, Frame, Margin, Rect, RichText, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui};

pub(crate) use crate::allowance::*;
pub(crate) use crate::illustrations::*;
pub(crate) use crate::picture_widgets::*;
pub(crate) use crate::rails::*;
pub use crate::theme::setup_style;
use crate::theme::{self, ACCENT, CHROME, INPUT, LINE, MUTED, PANEL, TEXT, WORKSPACE};
pub use crate::widgets::*;
pub const SIDE_W: f32 = 272.0;
/// The strip of section icons along the left edge.
pub const RAIL_W: f32 = 44.0;
pub const RIGHT_W: f32 = 306.0;

impl App {
    // ----- The whole window -----

    pub fn frame(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.frame_setup(ui, &ctx);
        self.follow_folders();
        self.dialog_windows(&ctx);
        self.frame_bookkeeping(&ctx);
        self.keep_wave_preview();
        self.busy_apply_step(&ctx);
        if let Some(text) = self.clipboard_out.take() {
            ctx.copy_text(text);
        }
        self.poll_solidcraft();
        if self.solidcraft_job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        self.keyboard(ui);
        self.maintain_constraints();
        self.play_preview(ui);
        self.layout_panels(ui, &ctx);
        self.windows(ui);
        // Last, so that a shape let go this frame counts at once, whatever is on the screen.
        self.note_changed_shapes();
        // Started just now, by the shape let go or a button above.
        if self.recalc.is_some() {
            ui.ctx().request_repaint();
        }
    }

    /// What each frame starts with: the list height, the job's limits, a trouble found in the
    /// settings, the font list, and a close asked for while work is unsaved.
    fn frame_setup(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        // Drop-down lists go as far down as the window lets them.
        let tall = list_height(ui.max_rect().height());
        ui.spacing_mut().combo_height = tall;
        if ctx.global_style().spacing.combo_height != tall {
            ctx.all_styles_mut(|s| s.spacing.combo_height = tall);
        }
        if self.doc.job.keep_sizes_sane() {
            self.status = tf!(
                "The job's sizes are kept between 1 mm and {} m across, and up to {} m thick.",
                crate::app::Job::WIDEST_MM / 1000.0,
                crate::app::Job::THICKEST_MM / 1000.0
            );
        }
        if self.message.is_none() {
            self.message = crate::settings::trouble();
        }
        crate::icons::set_tint(None);
        crate::formula::set_context(self.formula_context());
        if let Some(filter) = self.open_font_list.take() {
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique(crate::fontpick::OPEN_FONT_LIST), filter));
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.has_unsaved_work() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.leave = Some(Leave::Close);
        }
    }

    /// The windows that open over the work, each when it has been asked for.
    fn dialog_windows(&mut self, ctx: &egui::Context) {
        self.leave_window(ctx);
        self.preferences_window(ctx);
        self.merge_window(ctx);
        self.array_window(ctx);
        self.guide_window(ctx);
        self.var_copy_window(ctx);
        self.rules_window(ctx);
        self.template_window(ctx);
        self.support_window(ctx);
        self.help_window(ctx);
        self.scale_z_window(ctx);
        self.smooth_window(ctx);
        self.offset_model_window(ctx);
        self.texture_area_window(ctx);
        self.sculpt_window(ctx);
        self.replace_below_window(ctx);
        self.emboss_window(ctx);
        self.sweep_window(ctx);
        self.extrude_window(ctx);
        self.slice_model_window(ctx);
        self.draft_model_window(ctx);
        self.turn_spin_window(ctx);
        self.variables_window(ctx);
        self.print_setup_window(ctx);
        self.notes_window(ctx);
        self.backups_window(ctx);
        self.checks_window(ctx);
        self.resume_window(ctx);
        self.curve_fit_window(ctx);
        self.plates_window(ctx);
        self.machine_setup_window(ctx);
        self.feedback_window(ctx);
        self.crash_window(ctx);
        self.after_crash_window(ctx);
        self.palette_window(ctx);
    }

    /// The checks and background work that go with every frame.
    fn frame_bookkeeping(&mut self, ctx: &egui::Context) {
        self.follow_curves();
        self.keep_recovery();
        self.files_dropped(ctx);
        self.opening_window(ctx);
        crate::crash::set_job(
            self.doc.vectors.len(),
            self.doc.toolpaths.len(),
            self.doc.toolpaths.iter().map(|t| t.moves.len() as u64).sum(),
        );
        self.recalc_question(ctx);
        self.poll_recalc();
    }

    fn keep_wave_preview(&mut self) {
        // The texture form shows its lines on the sheet as its settings change.
        if matches!(&self.left, LeftForm::Xform(f) if f.kind == Xform::WaveTexture) {
            let _ = self.wave_preview_lines();
        } else {
            self.wave_preview = None;
        }
    }

    /// A form applied a frame late, so that "Working it out..." shows first.
    fn busy_apply_step(&mut self, ctx: &egui::Context) {
        match self.busy_apply {
            Some(0) => {
                self.busy_apply = None;
                self.apply_xform();
            }
            Some(n) => {
                self.busy_apply = Some(n - 1);
                // Over the drawing too, where the eye is.
                egui::Area::new(egui::Id::unique("busy-apply"))
                    .order(egui::Order::Foreground)
                    .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                    .interactable(false)
                    .show(ctx, |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(crate::i18n::tr("Working it out..."));
                            });
                        });
                    });
                ctx.request_repaint();
            }
            None => {}
        }
    }

    /// Plays the carving a little at a time.
    fn play_preview(&mut self, ui: &mut Ui) {
        if self.carve.anim.playing {
            let total: usize = self.carve.anim.queue.iter().filter_map(|i| self.queued(*i)).map(|t| t.moves.len()).sum();
            let mut left = if self.carve.anim.rush { usize::MAX } else { 1 + (self.carve.speed.powi(4) * total as f32 / 45.0) as usize };
            // A little at a time, and never for long: the window must go on answering.
            let started = crate::platform::Instant::now();
            let budget = if self.surface.in_background { std::time::Duration::from_millis(14) } else { std::time::Duration::MAX };
            while left > 0 {
                let some = left.min(500);
                let more = self.advance_preview(some);
                left -= some;
                if !more || started.elapsed() >= budget {
                    break;
                }
            }
            if !self.carve.anim.playing {
                self.carve.anim.rush = false;
            }
            self.bump_surface();
            ui.ctx().request_repaint();
        }
    }

    /// The menu bar, the status bar, the side panels and the drawing.
    fn layout_panels(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        egui::Panel::top("menu")
            .exact_size(34.0)
            .frame(Frame::new().fill(CHROME()).inner_margin(Margin::symmetric(8, 3)))
            .show(ui, |ui| self.menu_bar(ui));
        if self.screen == Screen::Start {
            self.start_screen(ui);
        } else {
            egui::Panel::bottom("status")
                .exact_size(22.0)
                .frame(Frame::new().fill(CHROME()).inner_margin(Margin::symmetric(4, 2)))
                .show(ui, |ui| self.status_bar(ui));
            self.follow_persona();
            self.left_panel(ui);
            self.right_panel(ui);
            egui::CentralPanel::default().frame(Frame::new().fill(WORKSPACE())).show(ui, |ui| self.centre(ui));
            self.inspector(ctx);
        }
    }

    pub(crate) fn zoom_to_job(&mut self) {
        if self.view3d {
            self.cam.zoom = 1.0;
            self.cam.pan = egui::Vec2::ZERO;
        } else {
            self.view2d.auto_fit = true;
            self.view2d.rect = Rect::NOTHING;
        }
    }

    pub fn select_all(&mut self) {
        self.selected = self.doc.vectors.iter().filter(|v| self.doc.can_pick(v)).map(|v| v.id).collect();
    }

    pub fn close_left_form(&mut self) {
        if !matches!(self.left, LeftForm::Job { .. }) {
            self.left = LeftForm::None;
        }
    }

    // ----- Left panel -----

    pub fn open_job_setup(&mut self) {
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

    pub(crate) fn job_setup(&mut self, ui: &mut Ui) {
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
        icon_caps(ui, Icon::Measure, crate::i18n::tr("Size"));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (k, caption) in [(0, crate::i18n::tr("width")), (1, crate::i18n::tr("depth")), (2, crate::i18n::tr("thickness"))] {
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
        if labelled(ui, crate::i18n::tr("Sacrificial board"), 0.0, &mut self.doc.job.spoil_board, 44.0, unit) {
            self.doc.job.spoil_board = self.doc.job.spoil_board.max(0.0);
        }
        ui.label(RichText::new(crate::i18n::tr("Cutting into it brings no warning; going past it does.")).size(11.0).color(MUTED()));
    }

    /// Millimetres or inches. True when the units were changed.
    fn job_units_row(&mut self, ui: &mut Ui) -> bool {
        let mut size_changed = false;
        ui.horizontal(|ui| {
            icon_caps(ui, Icon::Grid, crate::i18n::tr("Units"));
            ui.add_space(8.0);
            let inches = self.doc.job.units == Units::Inches;
            match pills(ui, &["mm", crate::i18n::tr("inches")], if inches { 1 } else { 0 }) {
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
            icon_caps(ui, Icon::SideTop, crate::i18n::tr("Faces"));
            ui.add_space(8.0);
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::OneFace), crate::i18n::tr("One face")), (Some(Pic::TwoFaces), crate::i18n::tr("Two faces"))],
                usize::from(self.doc.job.two_sided),
            ) {
                self.doc.job.two_sided = k == 1;
            }
        });
        if self.doc.job.two_sided {
            ui.horizontal(|ui| {
                icon_caps(ui, if self.doc.job.flip_around_y { Icon::FlipAroundY } else { Icon::FlipAroundX }, crate::i18n::tr("Turned"));
                ui.add_space(8.0);
                let around_y = self.doc.job.flip_around_y;
                if let Some(k) = pictured_pills(
                    ui,
                    &[
                        (Some(Pic::FlipLeftRight), crate::i18n::tr("left to right")),
                        (Some(Pic::FlipTopBottom), crate::i18n::tr("top to bottom")),
                    ],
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
        egui::CollapsingHeader::new(RichText::new(crate::i18n::tr("More settings")).size(12.0).color(MUTED()))
            .id_salt("stock-more")
            .default_open(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.checkbox(&mut self.doc.job.use_offset, crate::i18n::tr("Move the origin by"));
                ui.add_enabled_ui(self.doc.job.use_offset, |ui| {
                    ui.horizontal(|ui| {
                        labelled(ui, "X", 14.0, &mut self.doc.job.offset[0], 46.0, "");
                        labelled(ui, "Y", 14.0, &mut self.doc.job.offset[1], 46.0, "");
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("3D detail"));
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
                    ui.label(crate::i18n::tr("Looks like"));
                    self.look_choice(ui, false);
                });
                self.look_width(ui, false);
            });
    }

    fn job_setup_buttons(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if wide(ui, crate::i18n::tr("Cancel"), 74.0).clicked() {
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
        let w = ui.available_width();
        let job = &self.doc.job;
        // The board in proportion, a thin one drawn thin (but never thinner than the two height
        // spots need): its depth goes back at an angle, shortened, as on a drawing of a part.
        let big = job.width.max(job.height).max(crate::geom::SAME);
        let (a, b) = ((job.width / big) as f32, (job.height / big) as f32);
        let (dx, dy) = (0.7 * 40f32.to_radians().cos(), -0.7 * 40f32.to_radians().sin());
        let (left, right, top, bottom) = (30.0, 74.0, 16.0, 38.0);
        let s = (w - left - right) / (a + b * dx);
        // A picture too narrow for its margins would ask for more than 0.3: it gets 0.3.
        let t = ((job.thickness / big) as f32).clamp((12.0 / s.max(1e-3)).min(0.3), 0.3);
        let raw = |x: f32, y: f32, z: f32| vec2(x + y * dx, y * dy - z);
        let tall = (b * -dy + t) * s;
        let (area, _) = ui.allocate_exact_size(vec2(w, tall + top + bottom), Sense::hover());
        let p = ui.painter_at(area);
        p.rect_filled(area, 8.0, theme::CARD());
        let offset = pos2(area.left() + left, area.top() + top + b * -dy * s + t * s);
        let at = |x: f32, y: f32, z: f32| offset + raw(x, y, z) * s;
        let edge = Stroke::new(1.0, Color32::from_rgb(90, 28, 0));
        let face = |pts: [egui::Pos2; 4], fill: Color32| {
            p.add(Shape::convex_polygon(pts.to_vec(), fill, edge));
        };
        face([at(0.0, 0.0, 0.0), at(a, 0.0, 0.0), at(a, 0.0, t), at(0.0, 0.0, t)], Color32::from_rgb(255, 122, 0));
        face([at(a, 0.0, 0.0), at(a, b, 0.0), at(a, b, t), at(a, 0.0, t)], Color32::from_rgb(224, 74, 0));
        face([at(0.0, 0.0, t), at(a, 0.0, t), at(a, b, t), at(0.0, b, t)], Color32::from_rgb(255, 180, 0));
        let unit = job.unit();
        let size = |v: f64| format!("{} {unit}", crate::toolpath::trim(v));
        let caption = |pos: egui::Pos2, text: String, align: Align2| {
            p.text(pos, align, text, FontId::proportional(11.5), TEXT());
        };
        // Width under the front, depth beside the receding right side, thickness right of the
        // front right edge.
        caption(at(a / 2.0, 0.0, 0.0) + vec2(0.0, 3.0), size(job.width), Align2::CENTER_TOP);
        let x_label = area.right() - right + 8.0;
        for (edge_mid, y, text) in [
            (at(a, b * 0.5, t), at(a, b * 0.75, t).y - 6.0, size(job.height)),
            (at(a + b * dx * 0.5, b * 0.5, t * 0.5) - vec2(b * dx * 0.5 * s, 0.0), at(a, b * 0.15, 0.0).y + 6.0, size(job.thickness)),
        ] {
            let label_at = pos2(x_label, y);
            p.line_segment([edge_mid, label_at - vec2(3.0, 0.0)], Stroke::new(1.0, MUTED()));
            caption(label_at, text, Align2::LEFT_CENTER);
        }
        let (edge_top, edge_foot) = (at(0.0, 0.0, t), at(0.0, 0.0, 0.0));
        // The height zero: level with the top or the foot of the front edge, just left of it.
        let z_on_bed = job.z_on_bed;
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
            label_widget(&resp, crate::i18n::tr(name));
            if resp.on_hover_text(crate::i18n::tr(name)).clicked() {
                self.doc.job.z_on_bed = on_bed;
            }
        }
        // The zero on the sheet: four corners and the middle of the top.
        let datum = self.doc.job.datum;
        for (u, v, d) in [
            (0.0, 0.0, Datum::BottomLeft),
            (1.0, 0.0, Datum::BottomRight),
            (0.0, 1.0, Datum::TopLeft),
            (1.0, 1.0, Datum::TopRight),
            (0.5, 0.5, Datum::Centre),
        ] {
            let spot = at(u * a, v * b, t);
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
            if resp.on_hover_text(crate::i18n::tr("Put the origin here")).clicked() {
                self.doc.job.datum = d;
            }
        }
        let where_ = match self.doc.job.datum {
            Datum::BottomLeft => crate::i18n::tr("front left"),
            Datum::BottomRight => crate::i18n::tr("front right"),
            Datum::TopLeft => crate::i18n::tr("back left"),
            Datum::TopRight => crate::i18n::tr("back right"),
            Datum::Centre => crate::i18n::tr("middle"),
            Datum::Left => crate::i18n::tr("middle of the left side"),
            Datum::Right => crate::i18n::tr("middle of the right side"),
            Datum::Top => crate::i18n::tr("middle of the back"),
            Datum::Bottom => crate::i18n::tr("middle of the front"),
        };
        let height = if self.doc.job.z_on_bed { crate::i18n::tr("on the bed") } else { crate::i18n::tr("on top") };
        p.text(
            area.left_bottom() + vec2(8.0, -6.0),
            Align2::LEFT_BOTTOM,
            crate::i18n::tr("Origin: {where}, Z {height}").replace("{where}", where_).replace("{height}", height),
            FontId::proportional(11.0),
            MUTED(),
        );
    }

    pub fn confirm_job(&mut self) {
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

                self.status = if outside {
                    crate::i18n::tr("Job changed: some shapes are now outside the job.").into()
                } else {
                    crate::i18n::tr("Job changed.").into()
                };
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

    pub fn cancel_job(&mut self) {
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

    /// Opens the tool the one selected shape was drawn with (or looks drawn with), to change it.
    /// False when it is not a shape a tool can change.
    pub(crate) fn edit_selected_shape(&mut self) -> bool {
        if let Some(id) = self.chosen_curve_text() {
            self.open_curve_text(id);
            return true;
        }
        let Some(kind) = self.selected_shape_tool() else { return false };
        self.start_draw(kind);
        true
    }

    /// The tool that can change the one selected shape, if there is one.
    pub(crate) fn selected_shape_tool(&self) -> Option<DrawKind> {
        let [only] = self.selected.as_slice() else { return None };
        let v = self.doc.vectors.iter().find(|v| v.id == *only)?;
        let mut kinds = DrawForm::kind_of(&v.prim).into_iter().chain([DrawKind::Circle, DrawKind::Ellipse, DrawKind::Rect]);
        kinds.find(|k| DrawForm::new(*k, &self.doc.job).load_shape(v))
    }

    pub(crate) fn start_draw(&mut self, kind: DrawKind) {
        self.tool = Tool2::Select;
        let mut form = DrawForm::new(kind, &self.doc.job);
        form.use_dia = self.circle_use_dia;
        if let Some(last) = self.draw_memory.iter().find(|m| m.kind == kind) {
            form.take_settings(&last.clone());
        }
        // With one shape of this kind selected, the tool edits it rather than making another.
        let chosen = match self.selected.as_slice() {
            [only] => self.doc.vectors.iter().find(|v| v.id == *only),
            _ => None,
        };
        // A text keeps the shapes chosen before it: it can be fitted into them. A new shape
        // keeps their box, to be placed from it.
        let editing = chosen.is_some_and(|v| form.load_shape(v));
        if editing {
            self.doc.formulas_into_form(&mut form);
        }
        if !editing {
            form.reference = geom::bbox(self.chosen_vectors().flat_map(|v| v.paths.iter()));
            if kind != DrawKind::Text {
                self.selected.clear();
            }
        }
        self.left = LeftForm::Draw(form);
        self.show_drawing();
        self.last_draw = Some(kind);
    }

    pub(crate) fn left_form(&mut self, ui: &mut Ui) {
        match self.left.clone() {
            LeftForm::Draw(f) => self.draw_form(ui, f),
            LeftForm::Xform(f) => self.xform_form(ui, f),
            LeftForm::Shape(f) => self.shape_form(ui, f),
            LeftForm::Trace(f) => self.trace_form(ui, *f),
            LeftForm::Relief(f) => self.relief_form_ui(ui, *f),
            _ => {}
        }
    }

    /// Whether Enter applies the open form this frame. Not while a
    /// value typed during a drag is being finished with Enter; in a text of several lines Enter
    /// starts a new line, so there Ctrl+Enter applies.
    pub(crate) fn enter_applies(&self, ui: &Ui) -> bool {
        if matches!(
            self.view2d.drag,
            crate::canvas::Drag::Move { .. }
                | crate::canvas::Drag::Rotate { .. }
                | crate::canvas::Drag::Scale { .. }
                | crate::canvas::Drag::Node { .. }
        ) {
            return false;
        }
        let multiline = matches!(&self.left, LeftForm::Draw(f) if f.kind == DrawKind::Text) && ui.ctx().text_edit_focused();
        ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift && !i.modifiers.alt && (i.modifiers.command || !multiline))
    }

    pub(crate) fn form_buttons(&mut self, ui: &mut Ui, apply: &str) -> bool {
        let mut pressed = self.enter_applies(ui);
        ui.horizontal(|ui| {
            pressed |= primary(ui, apply, 74.0).clicked();
            ui.add_space((ui.available_width() - 80.0).max(0.0));
            if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() {
                self.left = LeftForm::None;
            }
        });
        pressed
    }

    fn draw_form(&mut self, ui: &mut Ui, mut f: DrawForm) {
        if matches!(f.kind, DrawKind::Polyline | DrawKind::Curve) {
            self.line_form(ui, f);
            return;
        }
        let editing = f.editing.is_some_and(|id| self.doc.vectors.iter().any(|v| v.id == id));
        draw_form_head(ui, f.kind, editing);
        let unit = self.doc.job.unit();
        shape_preview(ui, &f);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            self.draw_form_place(ui, &mut f);
            ui.add_space(4.0);
            if f.kind == DrawKind::Text {
                icon_caps(ui, Icon::Text, crate::i18n::tr("Text"));
            } else {
                icon_caps(ui, Icon::Measure, crate::i18n::tr("Size"));
            }
            self.draw_form_size(ui, &mut f, unit);
        });
        let mut to_points = false;
        if editing && f.kind != DrawKind::Text {
            to_points = worded_button(ui, true, Icon::Nodes, crate::i18n::tr("Edit its points"))
                .on_hover_text(crate::i18n::tr("Closes this form and shows the shape's points, to move, add or take away (N)."))
                .clicked();
        }
        draw_form_hint(ui, editing);
        if to_points {
            self.form_to_nodes();
            return;
        }
        self.draw_form_keep(ui, f);
    }

    /// Where the shape goes: the starting point of a text, or X and Y of the chosen point of the
    /// shape's box.
    fn draw_form_place(&mut self, ui: &mut Ui, f: &mut DrawForm) {
        let zero = self.doc.job.origin();
        if f.kind == DrawKind::Text {
            icon_caps(ui, Icon::Move, crate::i18n::tr("Starts at"));
            ui.horizontal(|ui| {
                ui.label("X");
                number_from(ui, &mut f.c[0], zero[0], 54.0);
                ui.add_space(4.0);
                ui.label("Y");
                number_from(ui, &mut f.c[1], zero[1], 54.0);
            });
            return;
        }
        // X and Y place the chosen point of the shape's box (a corner, the middle of a
        // side, or the middle), counted from the job's zero or from the same point of
        // the other selected shapes. The shape is still kept by its middle.
        let reach = f.prim().and_then(|p| geom::bbox(&p.paths()));
        let others = geom::bbox(self.chosen_vectors().filter(|v| Some(v.id) != f.editing).flat_map(|v| v.paths.iter()));
        let base = others.or(f.reference).map(|(lo, hi)| crate::edit::anchor_point(lo, hi, f.anchor));
        if base.is_none() {
            f.relative = false;
        }
        ui.horizontal(|ui| {
            icon_caps(ui, Icon::Move, crate::i18n::tr("Placed by"));
            ui.add_space(12.0);
            crate::panels::anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Placed by"));
        });
        let choices =
            [(Some(Pic::MoveTo), crate::i18n::tr("From the job's zero")), (Some(Pic::MoveBy), crate::i18n::tr("From the selection"))];
        if let Some(k) = pictured_pills(ui, &choices, usize::from(f.relative)) {
            f.relative = k == 1 && base.is_some();
            if k == 1 && base.is_none() {
                self.status = crate::i18n::tr("Select the shape to measure from first, then draw.").into();
            }
        }
        let off = reach.map_or([0.0, 0.0], |(lo, hi)| {
            let a = crate::edit::anchor_point(lo, hi, f.anchor);
            [a[0] - f.c[0], a[1] - f.c[1]]
        });
        let from = if f.relative { base.unwrap_or([0.0, 0.0]) } else { zero };
        let mut at = [f.c[0] + off[0] - from[0], f.c[1] + off[1] - from[1]];
        let mut typed = false;
        ui.horizontal(|ui| {
            // From the job's zero a place can be a sum, kept with the shape; from the
            // selection it is a plain number.
            if f.relative {
                f.formulas.remove("x");
                f.formulas.remove("y");
                ui.label("X");
                typed |= number(ui, &mut at[0], 54.0);
                ui.add_space(4.0);
                ui.label("Y");
                typed |= number(ui, &mut at[1], 54.0);
            } else {
                ui.label("X");
                typed |= crate::ui::number_formula(ui, &mut at[0], slot(&mut f.formulas, "x"), 54.0);
                ui.add_space(4.0);
                ui.label("Y");
                typed |= crate::ui::number_formula(ui, &mut at[1], slot(&mut f.formulas, "y"), 54.0);
            }
        });
        if typed {
            f.c = [at[0] + from[0] - off[0], at[1] + from[1] - off[1]];
        }
    }

    fn draw_form_size(&mut self, ui: &mut Ui, f: &mut DrawForm, unit: &str) {
        match f.kind {
            DrawKind::Circle => self.circle_size_fields(ui, f, unit),
            DrawKind::Ellipse => ellipse_size_fields(ui, f, unit),
            DrawKind::Rect => rect_size_fields(ui, f, unit),
            DrawKind::Polygon => polygon_size_fields(ui, f, unit),
            DrawKind::Star => star_size_fields(ui, f, unit),
            DrawKind::Spiral => spiral_size_fields(ui, f, unit),
            DrawKind::Arc => arc_size_fields(ui, f, unit),
            DrawKind::Text => self.text_fields(ui, f, unit),
            _ => {}
        }
    }

    fn circle_size_fields(&mut self, ui: &mut Ui, f: &mut DrawForm, unit: &str) {
        if let Some(k) = pictured_pills(
            ui,
            &[(Some(Pic::Radius), crate::i18n::tr("Radius")), (Some(Pic::Diameter), crate::i18n::tr("Diameter"))],
            usize::from(f.use_dia),
        ) {
            f.use_dia = k == 1;
            self.circle_use_dia = f.use_dia;
            // A sum typed for the one is no longer what the box shows.
            f.formulas.remove("r");
            f.formulas.remove("d");
        }
        ui.horizontal(|ui| {
            let mut shown = if f.use_dia { f.r * 2.0 } else { f.r };
            let key = if f.use_dia { "d" } else { "r" };
            if crate::ui::number_formula(ui, &mut shown, slot(&mut f.formulas, key), 54.0) {
                f.r = if f.use_dia { shown / 2.0 } else { shown };
            }
            ui.label(unit);
        });
    }

    /// The text's box, its style and height, filling a chosen shape, and its margin.
    fn text_fields(&mut self, ui: &mut Ui, f: &mut DrawForm, unit: &str) {
        ui.add(TextEdit::multiline(&mut f.text).desired_rows(2).desired_width(f32::INFINITY));
        self.check_spelling(ui, &mut f.text);
        crate::fontpick::style_picker(ui, &mut f.text_style);
        labelled_formula(ui, crate::i18n::tr("Height"), 54.0, &mut f.text_height, slot(&mut f.formulas, "text_height"), 54.0, unit);
        // Filling a shape: the selected shapes that aren't this text.
        let target = geom::bbox(
            self.doc
                .vectors
                .iter()
                .filter(|v| self.selected.contains(&v.id) && Some(v.id) != f.editing && !matches!(v.prim, Prim::Text { .. }))
                .flat_map(|v| v.paths.iter()),
        );
        fit_text_row(ui, f, target);
        ui.label(crate::i18n::tr("Margin Size"));
        text_margin_pills(ui, f);
        ui.checkbox(&mut f.spread_letters, crate::i18n::tr("Spread the letters to the width"));
    }

    /// Keeps the typed values for the next time this kind of shape is drawn, then applies them.
    fn draw_form_keep(&mut self, ui: &mut Ui, mut f: DrawForm) {
        let same_kind = matches!(&self.left, LeftForm::Draw(now) if now.kind == f.kind);
        if same_kind {
            if let LeftForm::Draw(now) = &self.left {
                f.points = now.points.clone();
            }
            // Kept for the next time this kind of shape is drawn.
            self.draw_memory.retain(|m| m.kind != f.kind);
            self.draw_memory.push(f.clone());
            self.left = LeftForm::Draw(f);
        }
        if self.form_buttons(ui, crate::i18n::tr("Apply")) {
            self.apply_draw();
        }
    }

    // ----- Right panel -----

    fn right_panel(&mut self, ui: &mut Ui) {
        if self.persona == Persona::Design {
            return;
        }
        // In Machining the toolpath panel sits on the left, by the strip that opens it again.
        let on_left = self.persona == Persona::Machining;
        if !self.right_open {
            if !on_left {
                self.collapsed_strip(ui, false);
            }
            return;
        }
        let panel = if on_left { egui::Panel::left("toolpaths-left") } else { egui::Panel::right("right") };
        panel.exact_size(RIGHT_W).resizable(false).frame(Frame::new().fill(PANEL())).show(ui, |ui| {
            let whole = ui.max_rect();
            let header = Rect::from_min_size(whole.min, vec2(whole.width(), 22.0));
            self.panel_header(ui, header, crate::i18n::tr("Toolpaths"), false);
            let body = Rect::from_min_max(pos2(whole.left(), header.bottom()), whole.max);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
            match self.right.clone() {
                RightMode::List => {
                    self.toolpath_ops(&mut child);
                    self.toolpath_list(&mut child);
                }
                RightMode::Op { op, editing, tab, error } => self.op_form(&mut child, *op, editing, tab, error),
                RightMode::Save => {
                    self.save_form(&mut child);
                    self.toolpath_list(&mut child);
                }
                RightMode::Preview => {
                    self.preview_panel(&mut child);
                    self.toolpath_list(&mut child);
                }
                RightMode::Material(backup) => self.material_form(&mut child, backup),
                RightMode::Machines => self.machines_panel(&mut child),
            }
            crate::icons::set_tint(None);
        });
    }

    fn toolpath_list(&mut self, ui: &mut Ui) {
        let rect = ui.available_rect_before_wrap();
        ui.painter().line_segment([rect.left_top(), rect.right_top()], Stroke::new(3.0, LINE()));
        let width = rect.width();
        ui.add_space(6.0);
        Frame::new().inner_margin(Margin { left: 12, right: 2, top: 2, bottom: 2 }).show(ui, |ui| {
            ui.set_width(width - 14.0);
            ui.horizontal(|ui| {
                let side = |d: &Doc, t: &Toolpath| d.toolpath_on_side(t);
                let all = self.doc.toolpaths.iter().any(|t| side(&self.doc, t))
                    && self.doc.toolpaths.iter().filter(|t| side(&self.doc, t)).all(|t| t.visible);
                let mut toggle = all;
                if ui.checkbox(&mut toggle, "").on_hover_text(crate::i18n::tr("Show or hide all toolpaths")).changed() {
                    let doc = &mut self.doc;
                    let (two, face) = (doc.job.two_sided, doc.active_face);
                    for t in doc.toolpaths.iter_mut().filter(|t| !two || t.face == face) {
                        t.visible = toggle;
                    }
                }
                // A two-sided job lists one side's toolpaths, and says which.
                let title = match (self.doc.job.two_sided, self.doc.active_face) {
                    (false, _) => crate::i18n::tr("Toolpaths").to_string(),
                    (true, 0) => crate::i18n::tr("Toolpaths (Top)").to_string(),
                    (true, _) => crate::i18n::tr("Toolpaths (Bottom)").to_string(),
                };
                let r = bold_sized(ui, &title, 13.5, TEXT());
                label_widget(&r, &title);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let some = self.selected_tp.is_some_and(|i| i > 0);
                    if icon_button(ui, Icon::Up, crate::i18n::tr("Move toolpath up"), some, false).clicked() {
                        if let Some(i) = self.selected_tp {
                            self.checkpoint();
                            self.doc.toolpaths.swap(i, i - 1);
                            self.selected_tp = Some(i - 1);
                            self.tidy_toolpath_groups();
                        }
                    }
                    // Only toolpaths with the same tool make a group.
                    let any = self.doc.toolpaths.iter().any(|t| t.visible && self.doc.toolpath_on_side(t)) && self.visible_share_a_tool();
                    let resp = icon_button(ui, Icon::TpGroup, crate::i18n::tr("Group the visible toolpaths"), any, false);
                    if !any {
                        resp.on_disabled_hover_text(crate::i18n::tr("The visible toolpaths must all use the same tool to make a group."));
                    } else if resp.clicked() {
                        self.group_visible_toolpaths();
                    }
                });
            });
            let r = ui.available_rect_before_wrap();
            ui.painter().line_segment([r.left_top(), r.right_top() - vec2(0.0, 0.0)], Stroke::new(1.0, LINE()));
            ui.add_space(4.0);
            if self.doc.sheet_count() < 2 && !self.doc.toolpaths.iter().any(|t| self.doc.toolpath_on_side(t)) {
                let rest = ui.available_rect_before_wrap();
                ui.painter().text(
                    rest.center(),
                    Align2::CENTER_CENTER,
                    crate::i18n::tr("No Toolpaths Created Yet"),
                    FontId::proportional(13.5),
                    MUTED(),
                );
                return;
            }
            let mut clicked_edit = None;
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                // Several sheets: a line for each, named after it, the one shown open with its toolpaths.
                let sheets = self.doc.sheet_count();
                for k in 0..sheets {
                    if sheets > 1 && !self.sheet_header(ui, k) {
                        continue;
                    }
                    if sheets > 1 && k != self.doc.active_sheet as usize {
                        continue;
                    }
                    if sheets > 1 && !self.doc.toolpaths.iter().any(|t| self.doc.toolpath_on_side(t)) {
                        ui.label(RichText::new(crate::i18n::tr("No Toolpaths Created Yet")).size(12.0).color(MUTED()));
                    }
                    self.toolpath_rows(ui, &mut clicked_edit);
                }
                // Dropped under the list: last, in no group.
                let rest = ui.allocate_response(vec2(ui.available_width(), ui.available_height().max(30.0)), Sense::hover());
                if rest.dnd_hover_payload::<usize>().is_some() {
                    let y = rest.rect.top() + 1.0;
                    ui.painter()
                        .line_segment([egui::pos2(rest.rect.left() + 4.0, y), egui::pos2(rest.rect.right(), y)], Stroke::new(2.0, ACCENT));
                }
                if let Some(src) = rest.dnd_release_payload::<usize>() {
                    self.tp_list.drop = Some((*src, crate::tpgroups::TpDrop::End));
                }
            });
            if let Some((src, drop)) = self.tp_list.drop.take() {
                self.drop_toolpath(src, drop);
            }
            if let Some(i) = clicked_edit {
                self.selected_tp = Some(i);
                self.edit_toolpath();
            }
        });
    }

    /// The toolpaths of the side being worked on, each group under its own line.
    fn toolpath_rows(&mut self, ui: &mut Ui, clicked_edit: &mut Option<usize>) {
        let mut shown_groups: Vec<String> = Vec::new();
        for i in 0..self.doc.toolpaths.len() {
            if !self.doc.toolpath_on_side(&self.doc.toolpaths[i]) {
                continue;
            }
            if let Some(g) = self.doc.toolpaths[i].group.clone() {
                if shown_groups.contains(&g) {
                    continue;
                }
                shown_groups.push(g.clone());
                if self.group_header(ui, &g) {
                    let members: Vec<usize> = (i..self.doc.toolpaths.len())
                        .filter(|k| self.doc.toolpaths[*k].group.as_ref() == Some(&g) && self.doc.toolpath_on_side(&self.doc.toolpaths[*k]))
                        .collect();
                    for k in members {
                        self.toolpath_row(ui, k, 22.0, clicked_edit);
                    }
                }
                continue;
            }
            self.toolpath_row(ui, i, 4.0, clicked_edit);
        }
    }

    /// A sheet's line in the toolpath list: its name and how many toolpaths it has, open when it's
    /// the sheet shown; a click shows it. True when it's the one shown.
    fn sheet_header(&mut self, ui: &mut Ui, k: usize) -> bool {
        let active = k == self.doc.active_sheet as usize;
        let count = self.doc.toolpaths.iter().filter(|t| t.sheet as usize == k).count();
        let name = self.doc.sheet_name(k);
        let resp = ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(14.0, 20.0), Sense::hover());
            let c = r.center();
            let pts = if active {
                vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)]
            } else {
                vec![c + vec2(-2.0, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.0, 4.0)]
            };
            ui.painter().add(egui::Shape::convex_polygon(pts, if active { ACCENT } else { MUTED() }, Stroke::NONE));
            let label =
                ui.add(egui::Label::new(RichText::new(&name).strong().color(if active { ACCENT } else { TEXT() })).sense(Sense::click()));
            ui.label(RichText::new(format!("({count})")).size(12.0).color(MUTED()));
            label
        });
        let clicked = resp.inner.on_hover_text(crate::i18n::tr("Show this sheet and its toolpaths")).clicked();
        if clicked && !active {
            self.show_sheet(k);
        }
        active
    }

    /// One toolpath's line in the list, set in by `indent`.
    fn toolpath_row(&mut self, ui: &mut Ui, i: usize, indent: f32, clicked_edit: &mut Option<usize>) {
        if i >= self.doc.toolpaths.len() {
            return;
        }
        let row = ui
            .horizontal(|ui| {
                ui.add_space(indent);
                ui.checkbox(&mut self.doc.toolpaths[i].visible, "");
                let kind = self.doc.toolpaths[i].op.kind;
                let (r, kind_resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                icons::paint(ui.painter(), r, crate::panels::op_icon(kind), true);
                label_widget(&kind_resp, kind.title());
                kind_resp.on_hover_text(kind.title());
                let name = self.doc.toolpaths[i].op.name.clone();
                let selected = self.selected_tp == Some(i);
                let behind = self.stale.behind.contains(&i);
                let colour = if behind {
                    theme::ERROR
                } else if selected {
                    ACCENT
                } else {
                    TEXT()
                };
                let galley = ui.painter().layout_no_wrap(name.clone(), FontId::proportional(13.5), colour);
                // Dragged by its name, it moves in the list (and into or out of a group).
                let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(6.0, 2.0), Sense::click_and_drag());
                if resp.drag_started() {
                    egui::DragAndDrop::set_payload(ui.ctx(), i);
                }
                if resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                if selected {
                    ui.painter().rect_filled(rect, 3.0, theme::ACCENT_SOFT());
                }
                ui.painter().galley(rect.min + vec2(3.0, 1.0), galley, TEXT());
                label_widget(&resp, &name);
                let resp = if behind {
                    resp.on_hover_text(crate::i18n::tr(
                        "Its shapes have changed since it was calculated. Use Recalculate when you're ready.",
                    ))
                } else {
                    resp
                };
                if resp.clicked() {
                    self.selected_tp = Some(i);
                }
                if resp.double_clicked() {
                    *clicked_edit = Some(i);
                }
                resp.context_menu(|ui| self.toolpath_group_menu(ui, i));
                // Its allowance, when it leaves some (or cuts past the line), in plain sight.
                let op = &self.doc.toolpaths[i].op;
                if let Some(on) = allowance_on(op).filter(|_| op.allowance.abs() > crate::geom::NIL) {
                    let unit = self.doc.job.unit();
                    let badge = ui.label(RichText::new(allowance_short(op.allowance, unit)).size(11.5).color(ACCENT));
                    badge.on_hover_text(tf!("Allowance: {}", allowance_says(op.allowance, on, unit)));
                }
            })
            .response;
        // Another toolpath dragged over it: a line where it would go, above or below.
        if let Some(src) = row.dnd_hover_payload::<usize>() {
            if *src != i {
                let below = ui.input(|inp| inp.pointer.hover_pos()).is_some_and(|p| p.y > row.rect.center().y);
                let y = if below { row.rect.bottom() } else { row.rect.top() };
                ui.painter()
                    .line_segment([egui::pos2(row.rect.left() + indent, y), egui::pos2(row.rect.right(), y)], Stroke::new(2.0, ACCENT));
            }
        }
        if let Some(src) = row.dnd_release_payload::<usize>() {
            let below = ui.input(|inp| inp.pointer.interact_pos()).is_some_and(|p| p.y > row.rect.center().y);
            self.tp_list.drop = Some((*src, crate::tpgroups::TpDrop::Row { target: i, after: below }));
        }
    }

    /// The board as layers in the carve preview: plain, a painted top, or plies, each layer's
    /// thickness and colour. Burin's own extra.
    fn board_layers_card(&mut self, ui: &mut Ui) {
        use crate::layers::{BoardLayers, Coat, LayerKind};
        let unit = self.doc.job.unit();
        let thickness = self.doc.job.thickness;
        let layers = &mut self.doc.job.layers;
        let chosen = match layers.kind {
            LayerKind::Plain => 0,
            LayerKind::Painted => 1,
            LayerKind::Laminated => 2,
            LayerKind::Backlit => 3,
        };
        ui.label(RichText::new(crate::i18n::tr("The board")).size(12.0).color(MUTED()));
        if let Some(k) = pictured_pills(
            ui,
            &[
                (Some(Pic::BoardPlain), crate::i18n::tr("one material")),
                (Some(Pic::BoardPainted), crate::i18n::tr("painted")),
                (Some(Pic::BoardLaminated), crate::i18n::tr("plies")),
                (Some(Pic::BoardBacklit), crate::i18n::tr("lit from behind")),
            ],
            chosen,
        ) {
            *layers = match k {
                1 if layers.kind != LayerKind::Painted => BoardLayers::painted(thickness),
                2 if layers.kind != LayerKind::Laminated => BoardLayers::laminated(thickness),
                3 if layers.kind != LayerKind::Backlit => BoardLayers::backlit(thickness),
                0 => BoardLayers::default(),
                _ => layers.clone(),
            };
        }
        if layers.kind == LayerKind::Plain {
            return;
        }
        if layers.kind == LayerKind::Backlit {
            explain(
                ui,
                Pic::BoardBacklit,
                crate::i18n::tr(
                    "A lamp behind the board, as a lithophane is seen: thin spots glow, thick ones stay dark. Burin's own extra.",
                ),
            );
            if let Some(lamp) = layers.coats.first_mut() {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Lamp"));
                    ui.color_edit_button_srgb(&mut lamp.colour);
                });
                ui.label(crate::i18n::tr("Half the light gets through"));
                ui.horizontal(|ui| {
                    crate::ui::number(ui, &mut lamp.thickness, 54.0);
                    lamp.thickness = lamp.thickness.max(0.0);
                    ui.label(unit);
                });
            }
            return;
        }
        explain(
            ui,
            if layers.kind == LayerKind::Painted { Pic::BoardPainted } else { Pic::BoardLaminated },
            if layers.kind == LayerKind::Painted {
                crate::i18n::tr("Coats on top of the board, from the top down: the carving shows the wood wherever it cuts through them. Burin's own extra.")
            } else {
                crate::i18n::tr(
                    "Layers that repeat all the way down, from the top: each cut shows the layer it reaches. Burin's own extra.",
                )
            },
        );
        let mut gone = None;
        for (i, coat) in layers.coats.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.color_edit_button_srgb(&mut coat.colour);
                crate::ui::number(ui, &mut coat.thickness, 54.0);
                coat.thickness = coat.thickness.max(0.0);
                ui.label(unit);
                if ui.small_button("×").on_hover_text(crate::i18n::tr("Remove this layer")).clicked() {
                    gone = Some(i);
                }
            });
        }
        if let Some(i) = gone.filter(|_| layers.coats.len() > 1) {
            layers.coats.remove(i);
        }
        if worded_button(ui, true, Icon::Layer, crate::i18n::tr("Add a layer")).clicked() {
            let last = layers.coats.last().copied().unwrap_or(Coat { thickness: thickness / 20.0, colour: [200, 200, 200] });
            layers.coats.push(Coat { colour: last.colour.map(|v| 255 - v), ..last });
        }
    }

    pub(crate) fn profile_cards(&mut self, ui: &mut Ui, op: &mut crate::toolpath::Op, unit: &str, tab: &mut usize) {
        // Burin's own layout: pills for the side and the direction, then what to leave on the wall.
        profile_side_card(ui, op, unit);
        if !self.show_advanced {
            return;
        }
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            finishing_pass_fields(ui, op, unit);
            self.tab_fields(ui, op, unit);
        });
        // Open lines: how a line that doesn't close is gone over.
        let has_open = op.paths.iter().any(|p| !p.closed)
            || self.selected.iter().any(|id| self.doc.vectors.iter().any(|v| v.id == *id && v.paths.iter().any(|p| !p.closed)));
        if has_open {
            open_lines_card(ui, op);
        }
        // The rarer choices, one section open at a time.
        for (i, name) in [
            crate::i18n::tr("Ramps"),
            crate::i18n::tr("Leads"),
            crate::i18n::tr("Order"),
            crate::i18n::tr("Start point"),
            crate::i18n::tr("Corners"),
        ]
        .into_iter()
        .enumerate()
        {
            let shown = egui::CollapsingHeader::new(RichText::new(name).strong())
                .id_salt(("op-section", i))
                .open(Some(*tab == i))
                .show(ui, |ui| profile_section(ui, op, unit, i));
            if shown.header_response.clicked() {
                *tab = if *tab == i { 99 } else { i };
            }
        }
    }

    /// The tabs that hold the part: whether to leave them, how many and how big.
    fn tab_fields(&mut self, ui: &mut Ui, op: &mut crate::toolpath::Op, unit: &str) {
        ui.checkbox(&mut op.tabs, crate::i18n::tr("Tabs to hold the part"));
        if op.tabs {
            ui.horizontal_wrapped(|ui| {
                labelled(ui, crate::i18n::tr("Length"), 0.0, &mut op.tab_length, 44.0, unit);
                labelled(ui, crate::i18n::tr("Thickness"), 0.0, &mut op.tab_thickness, 44.0, unit);
            });
            if op.tab_spots.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Tabs per shape"));
                    count_box(ui, &mut op.tab_count, 44.0);
                });
                ui.checkbox(&mut op.tabs_off_corners, crate::i18n::tr("Keep them off corners and curves")).on_hover_text(crate::i18n::tr(
                    "Each tab moves to the nearest straight side, clear of its corners: it holds better and cleans off more easily.",
                ));
            } else {
                ui.label(RichText::new(tf!("{} tabs put on the shapes", op.tab_spots.len())).size(11.5).color(MUTED()));
            }
            self.place_tabs_row(ui, op);
        }
    }

    /// Placing tabs by hand: on the drawing, a click on a shape puts a tab there, a click on a tab
    /// takes it off, and a tab dragged slides along its shape.
    fn place_tabs_row(&mut self, ui: &mut Ui, op: &mut crate::toolpath::Op) {
        ui.horizontal_wrapped(|ui| {
            let label = if self.tp_list.placing_tabs { crate::i18n::tr("Done placing") } else { crate::i18n::tr("Place by hand") };
            if ui
                .button(label)
                .on_hover_text(crate::i18n::tr(
                    "Click a shape to put a tab there, click a tab to take it off, drag a tab to slide it along",
                ))
                .clicked()
            {
                self.tp_list.placing_tabs = !self.tp_list.placing_tabs;
                if self.tp_list.placing_tabs && op.tab_spots.is_empty() {
                    op.tab_spots = crate::toolpath::spread_tabs(&op.paths, op.tab_count);
                }
            }
            if !op.tab_spots.is_empty()
                && ui
                    .button(crate::i18n::tr("Spread evenly"))
                    .on_hover_text(crate::i18n::tr("Back to the number of tabs per shape, spread evenly"))
                    .clicked()
            {
                op.tab_spots.clear();
                self.tp_list.placing_tabs = false;
            }
        });
        if self.tp_list.placing_tabs {
            ui.label(
                RichText::new(crate::i18n::tr(
                    "Click a shape to put a tab there, click a tab to take it off, drag a tab to slide it along",
                ))
                .size(11.5)
                .color(MUTED()),
            );
        }
    }

    pub(crate) fn quality_list(&mut self, ui: &mut Ui) {
        for q in Quality3d::ALL {
            if ui.selectable_label(self.surface.quality == q, tr(q.name())).on_hover_text(q.hint()).clicked() {
                self.set_quality3d(q);
                ui.close();
            }
        }
    }

    fn preview_panel(&mut self, ui: &mut Ui) {
        // Burin's own layout: say what to carve, carve it, then a player bar; the looks of the
        // carving come last.
        let width = ui.available_width();
        Frame::new().inner_margin(Margin { left: 12, right: 12, top: 8, bottom: 6 }).show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            preview_head(ui);
            self.carve_controls(ui);
            self.player_bar(ui);
            self.preview_buttons(ui);
            preview_notes(ui, &self.surface);
            // How the carving looks.
            ui.add_space(4.0);
            icon_caps(ui, Icon::Eye, crate::i18n::tr("Look"));
            ui.horizontal(|ui| {
                self.look_choice(ui, true);
            });
            self.look_width(ui, true);
            self.board_layers_card(ui);
            self.cut_areas(ui);
            self.carve_options(ui);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 80.0).max(0.0));
                if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() {
                    self.right = RightMode::List;
                }
            });
        });
    }

    /// What to carve (the selected toolpath, the visible ones, all, or both faces) and the button that carves it.
    fn carve_controls(&mut self, ui: &mut Ui) {
        // In a two-sided job these are the active side's toolpaths, as the list shows.
        let all: Vec<usize> = (0..self.doc.toolpaths.len()).filter(|i| self.doc.toolpath_on_side(&self.doc.toolpaths[*i])).collect();
        let visible: Vec<usize> = all.iter().copied().filter(|i| self.doc.toolpaths[*i].visible).collect();
        let two = self.doc.job.two_sided && !self.doc.toolpaths.is_empty();
        let scope = self.carve_scope(ui, two);
        let can = match scope {
            0 => self.selected_tp.is_some(),
            1 => !visible.is_empty(),
            2 => !all.is_empty(),
            _ => two,
        };
        if carve_button(ui, can).clicked() {
            if scope < 3 {
                // One side at a time again: a carve that joined both is started afresh.
                if scope > 0 && self.carve.floor.take().is_some() {
                    self.carve.sim = None;
                }
            }
            match scope {
                0 => {
                    if let Some(i) = self.selected_tp {
                        self.preview(vec![i]);
                    }
                }
                1 => self.preview(visible.clone()),
                2 => self.preview(all.clone()),
                _ => self.preview_all_sides(),
            }
        }
    }

    /// The pills that choose what to carve: 0 the selected toolpath, 1 the visible ones, 2 all, 3 both faces.
    fn carve_scope(&self, ui: &mut Ui, two: bool) -> usize {
        let scope_id = ui.make_persistent_id("carve-scope");
        let default_scope = if self.selected_tp.is_some() { 0 } else { 1 };
        let mut scope: usize = ui.data(|d| d.get_temp(scope_id)).unwrap_or(default_scope);
        if scope == 3 && !two {
            scope = 2;
        }
        icon_caps(ui, Icon::TpPocket, crate::i18n::tr("Carve"));
        let mut options = vec![
            (Some(Pic::Icon(Icon::TpProfile)), crate::i18n::tr("Selected")),
            (Some(Pic::Icon(Icon::Eye)), crate::i18n::tr("Visible")),
            (Some(Pic::Icon(Icon::SelectAll)), crate::i18n::tr("All")),
        ];
        if two {
            options.push((Some(Pic::TwoFaces), crate::i18n::tr("Both faces")));
        }
        if let Some(k) = pictured_pills(ui, &options, scope) {
            scope = k;
        }
        ui.data_mut(|d| d.insert_temp(scope_id, scope));
        scope
    }

    /// The player: one rounded bar, its speed beside it.
    fn player_bar(&mut self, ui: &mut Ui) {
        let running = !self.carve.anim.queue.is_empty();
        Frame::new().fill(theme::INPUT()).corner_radius(14).inner_margin(Margin::symmetric(6, 3)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (icon, tip) in [
                    (Icon::Rewind, crate::i18n::tr("Back to start")),
                    (Icon::Play, crate::i18n::tr("Play")),
                    (Icon::Pause, crate::i18n::tr("Pause")),
                    (Icon::Step, crate::i18n::tr("Step")),
                    (Icon::End, crate::i18n::tr("Go to end")),
                ] {
                    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 22.0), if running { Sense::click() } else { Sense::hover() });
                    if resp.hovered() && running {
                        ui.painter().circle_filled(rect.center(), 11.0, theme::BUTTON());
                    }
                    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(15.0, 15.0)), icon, running);
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, running, tip));
                    if resp.on_hover_text(tip).clicked() {
                        self.player_action(icon);
                    }
                }
                ui.add_space(6.0);
                ui.spacing_mut().slider_width = (ui.available_width() - 8.0).max(30.0);
                ui.spacing_mut().slider_rail_height = 3.0;
                let w = &mut ui.visuals_mut().widgets;
                w.inactive.bg_fill = LINE();
                w.hovered.bg_fill = LINE();
                w.active.bg_fill = LINE();
                ui.add(egui::Slider::new(&mut self.carve.speed, 0.0..=1.0).show_value(false)).on_hover_text(crate::i18n::tr("Speed"));
            });
        });
    }

    /// What a button of the player does.
    fn player_action(&mut self, icon: Icon) {
        match icon {
            Icon::Play => {
                if self.carve.anim.at >= self.carve.anim.queue.len() {
                    self.rewind_preview();
                }
                self.carve.anim.playing = true;
            }
            Icon::Pause => self.carve.anim.playing = false,
            Icon::Step => {
                self.carve.anim.playing = false;
                self.advance_preview(1);
                self.bump_surface();
            }
            Icon::End => self.rush_preview(),
            _ => self.rewind_preview(),
        }
    }

    /// Start over, undo, save a picture, and the exports.
    fn preview_buttons(&mut self, ui: &mut Ui) {
        let has_sim = self.carve.sim.is_some();
        ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if worded_button(ui, has_sim, Icon::JobSetup, crate::i18n::tr("Start over")).on_hover_text(crate::i18n::tr("Back to the uncut board")).clicked() {
                    self.reset_preview();
                }
                if worded_button(ui, has_sim, Icon::Undo, crate::i18n::tr("Undo last")).clicked() {
                    self.undo_preview();
                }
                if worded_button(ui, true, Icon::Save, crate::i18n::tr("Save picture...")).clicked() {
                    self.save_preview = crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Picture"), &["png"]).set_file_name("preview.png").save_file();
                }
                if worded_button(ui, !self.doc.toolpaths.is_empty(), Icon::Export, crate::i18n::tr("Export pieces (STEP, STL)..."))
                    .on_hover_text(crate::i18n::tr("Each part the toolpaths cut out, as a solid in millimetres, in a new folder of the name you give (STEP and STL), named after its piece in the drawing: its outline from the drawing, less its holes, pockets, drillings and grooves cut flat to their depth, as a CAD program models it. A name already taken gets a number, nothing is written over. V-carves and 3D are left out. Burin's own extra."))
                    .clicked()
                {
                    self.export_carved_pieces();
                }
                // A web page can't start a program.
                if !crate::platform::WEB && worded_button(ui, !self.doc.toolpaths.is_empty() && self.solidcraft_job.is_none(), Icon::Export, crate::i18n::tr("Open in SolidCraft..."))
                    .on_hover_text(crate::i18n::tr("The same parts as a SolidCraft design you can change: a thickness parameter and one per depth, each part a component with its outline sketched in lines, arcs and circles and extruded, its pockets, drillings and grooves sketched and cut down from the top. Change a parameter in SolidCraft and the parts follow. Opens in SolidCraft when it is on this computer. Burin's own extra."))
                    .clicked()
                {
                    self.open_in_solidcraft();
                }
            });
    }

    /// What the cut areas are coloured with: the board, one colour, or the toolpath's own.
    fn cut_areas(&mut self, ui: &mut Ui) {
        ui.label(RichText::new(crate::i18n::tr("Cut areas")).size(12.0).color(MUTED()));
        let chosen = match self.carve.machined {
            Machined::Material => 0,
            Machined::Global => 1,
            Machined::Toolpath => 2,
        };
        if let Some(k) = pictured_pills(
            ui,
            &[
                (Some(Pic::CutBoard), crate::i18n::tr("as the board")),
                (Some(Pic::CutOneColour), crate::i18n::tr("one colour")),
                (Some(Pic::CutByToolpath), crate::i18n::tr("by toolpath")),
            ],
            chosen,
        ) {
            self.carve.machined = [Machined::Material, Machined::Global, Machined::Toolpath][k];
        }
        match self.carve.machined {
            Machined::Global => {
                ui.horizontal(|ui| {
                    ui.color_edit_button_srgb(&mut self.carve.fill);
                    if ui.small_button(crate::i18n::tr("Give it to every toolpath")).clicked() {
                        for t in &mut self.doc.toolpaths {
                            t.color = self.carve.fill;
                        }
                    }
                });
            }
            Machined::Toolpath => {
                ui.horizontal(|ui| {
                    let mut chosen = self.selected_tp.and_then(|i| self.doc.toolpaths.get(i)).map(|t| t.color).unwrap_or(self.carve.fill);
                    if ui.color_edit_button_srgb(&mut chosen).changed() {
                        if let Some(tp) = self.selected_tp.and_then(|i| self.doc.toolpaths.get_mut(i)) {
                            tp.color = chosen;
                        }
                    }
                    ui.label(RichText::new(crate::i18n::tr("the selected toolpath's colour")).size(11.0).color(MUTED()));
                });
            }
            Machined::Material => {}
        }
    }

    fn carve_options(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.carve.animate, crate::i18n::tr("Animate"));
            ui.checkbox(&mut self.shown.tool, crate::i18n::tr("Show the tool"));
        });
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("3D quality"));
            egui::ComboBox::from_id_salt("quality3d")
                .selected_text(tr(self.surface.quality.name()))
                .width(100.0)
                .show_ui(ui, |ui| self.quality_list(ui));
        });
    }

    fn centre(&mut self, ui: &mut Ui) {
        let whole = ui.max_rect();
        // In narrow windows the view tools get a row of their own.
        let two_rows = whole.width() < 700.0;
        let top = Rect::from_min_size(whole.min, vec2(whole.width(), if two_rows { 60.0 } else { 32.0 }));
        let view = Rect::from_min_max(pos2(whole.left() + 5.0, top.bottom()), whole.max);
        self.top_row(ui, top, view, two_rows);
        let Some(tiling) = self.tiled else {
            if self.view3d {
                self.view_3d(ui, view);
                self.view_rect = view;
            } else {
                self.view_2d(ui, view);
            }
            return;
        };
        let (first, second) = tile_rects(view, tiling);
        let (r2, r3) = if self.view3d { (second, first) } else { (first, second) };
        // A press in the other view makes it the one in use, as clicking a window does.
        if let Some(p) = ui.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }) {
            if r3.contains(p) {
                self.view3d = true;
            } else if r2.contains(p) {
                self.view3d = false;
            }
        }
        self.view_2d(ui, r2);
        self.view_3d(ui, r3);
        if self.view3d {
            self.view_rect = r3;
        }
        // The view in use has its edge lit.
        let (on, off) = if self.view3d { (r3, r2) } else { (r2, r3) };
        ui.painter().rect_stroke(off, 0.0, Stroke::new(1.0, LINE()), egui::StrokeKind::Inside);
        ui.painter().rect_stroke(on, 0.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
    }

    /// Makes one side of a two-sided job the one worked on: only
    /// its shapes and toolpaths show, and what's drawn or made goes on it.
    pub(crate) fn set_active_face(&mut self, face: u8) {
        if !self.doc.job.two_sided || self.doc.active_face == face {
            return;
        }
        self.doc.active_face = face;
        if self.doc.components.iter().any(|c| c.face.is_some()) {
            self.model_dirty = true;
            self.selected_comp = self.selected_comp.filter(|i| self.doc.components.get(*i).is_some_and(|c| self.doc.component_on_side(c)));
        }
        self.selected.clear();
        self.handles_on = None;
        self.selected_tp = None;
        self.carve.sim = None;
        self.carve.floor = None;
        self.status =
            if face == 0 { crate::i18n::tr("Working on the top side.") } else { crate::i18n::tr("Working on the bottom side.") }.into();
    }

    /// Swaps the two faces of a two-sided job: what's drawn and cut on the top goes to the bottom,
    /// and the other way round, on every two-sided sheet. Each face is drawn as seen from its own
    /// side, so nothing moves on the screen but the side it's on.
    pub(crate) fn swap_faces(&mut self) {
        if !self.doc.job.two_sided {
            return;
        }
        self.checkpoint();
        let sheets: Vec<bool> = (0..self.doc.sheet_count()).map(|k| self.doc.sheet_job(k).two_sided).collect();
        let swaps = |sheet: u8| sheets.get(sheet as usize).copied().unwrap_or(false);
        for v in self.doc.vectors.iter_mut().filter(|v| swaps(v.sheet)) {
            v.each_mut(&mut |v| v.face = 1 - v.face.min(1));
        }
        for t in self.doc.toolpaths.iter_mut().filter(|t| swaps(t.sheet)) {
            t.face = 1 - t.face.min(1);
        }
        for c in &mut self.doc.components {
            c.face = c.face.map(|f| 1 - f.min(1));
        }
        self.model_dirty = true;
        self.selected.clear();
        self.handles_on = None;
        self.selected_tp = None;
        self.carve.sim = None;
        self.carve.floor = None;
        self.dirty = true;
        self.status = crate::i18n::tr("The two faces have been swapped.").into();
    }

    /// Change flip direction: the bottom side's shapes are drawn as seen once the block is turned
    /// over, so turning it the other way puts each of them half a turn round the job's middle,
    /// keeping it over the same spot of the material.
    pub(crate) fn change_flip_direction(&mut self) {
        self.checkpoint();
        let (w, h) = (self.doc.job.width, self.doc.job.height);
        for v in self.doc.vectors.iter_mut().filter(|v| v.face == 1) {
            v.each_mut(&mut |v| {
                for q in v.paths.iter_mut().flat_map(|q| q.pts.iter_mut()) {
                    *q = [w - q[0], h - q[1]];
                }
                v.prim = Prim::Free;
            });
        }
        self.doc.job.flip_around_y = !self.doc.job.flip_around_y;
        self.dirty = true;
    }

    /// The same key again goes back to one view, like a maximised window.
    pub(crate) fn tile(&mut self, tiling: crate::app::Tiling) {
        self.tiled = if self.tiled == Some(tiling) { None } else { Some(tiling) };
        self.view2d.auto_fit = true;
    }

    /// The layer drawn on and the others, in the view's bar.
    fn layer_menu(&mut self, ui: &mut Ui) {
        let name = self.doc.layers.get(self.doc.active_layer).map_or(String::new(), |l| l.name.clone());
        // One line, however long the name: the whole of it shows when asked for, and in the list.
        let shown = egui::ComboBox::from_id_salt("layer").selected_text(name.clone()).truncate().width(78.0).show_ui(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            for (i, l) in self.doc.layers.iter().enumerate() {
                ui.selectable_value(&mut self.doc.active_layer, i, l.name.as_str());
            }
        });
        shown.response.on_hover_text(name);
    }

    fn top_row(&mut self, ui: &mut Ui, top: Rect, view: Rect, two_rows: bool) {
        ui.painter().rect_filled(top, 0.0, CHROME());
        let tab_y = top.top() + 8.0;
        let two = Rect::from_min_size(pos2(top.left() + 12.0, tab_y), vec2(76.0, 22.0));
        let three = Rect::from_min_size(pos2(two.right() - 4.0, tab_y), vec2(66.0, 22.0));
        if side_tab(ui, two, crate::i18n::tr("2D View"), !self.view3d).clicked() {
            self.view3d = false;
        }
        if side_tab(ui, three, crate::i18n::tr("3D View"), self.view3d).clicked() {
            self.view3d = true;
        }
        let layer_at = pos2(three.right() + 42.0, top.top() + 6.0);
        ui.painter().line_segment([layer_at - vec2(5.0, -2.0), layer_at + vec2(-5.0, 22.0)], Stroke::new(1.0, LINE()));
        icons::paint(ui.painter(), Rect::from_min_size(layer_at, vec2(22.0, 22.0)), Icon::Layer, true);
        let mut layer_ui =
            ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(layer_at + vec2(22.0, 1.0), vec2(120.0, 24.0))));
        if self.view3d && !self.doc.levels.is_empty() {
            self.level_menu(&mut layer_ui);
        } else {
            self.layer_menu(&mut layer_ui);
        }
        // View tools, placed as in the pictures.
        let (start, tools_y) = if two_rows {
            (top.left() + 12.0, top.top() + 33.0)
        } else {
            ((top.left() + top.width() * 0.482).max(layer_at.x + 138.0), top.top() + 4.0)
        };
        let view3d = self.view3d;
        let items: [(Icon, &str, bool, bool, f32); 14] = [
            (Icon::Snap, crate::i18n::tr("Snap to grid"), true, self.view2d.snap, 27.0),
            (Icon::SnapShapes, crate::i18n::tr("Snap to shapes"), !view3d, self.view2d.snap_shapes, 27.0),
            (Icon::SnapObjects, crate::i18n::tr("Show model outlines in 2D"), true, self.shown.model2d, 27.0),
            (Icon::Grid, crate::i18n::tr("Show grid"), true, self.view2d.grid, 34.0),
            (Icon::Pan, crate::i18n::tr("Pan"), !view3d, self.tool == Tool2::Pan, 27.0),
            (Icon::ZoomBox, crate::i18n::tr("Zoom to box"), !view3d, self.tool == Tool2::ZoomBox, 27.0),
            (Icon::ZoomFit, crate::i18n::tr("Zoom to job"), true, false, 27.0),
            (Icon::ZoomSel, crate::i18n::tr("Zoom to selection"), !view3d, false, 34.0),
            (Icon::ShowVectors, crate::i18n::tr("Show shapes"), true, self.shown.vectors, 27.0),
            (Icon::ShowPaths, crate::i18n::tr("Show toolpaths"), true, self.shown.toolpaths, 34.0),
            (Icon::ShowModel, crate::i18n::tr("Show the 3D model"), true, false, 27.0),
            (Icon::Eye, crate::i18n::tr("What's shown"), true, false, 36.0),
            // The view toolbar ends with Tile Vertical, then Tile Horizontal.
            (Icon::TileSide, crate::i18n::tr("Tile Windows Vertical"), true, self.tiled == Some(crate::app::Tiling::SideBySide), 27.0),
            (Icon::TileStacked, crate::i18n::tr("Tile Windows Horizontal"), true, self.tiled == Some(crate::app::Tiling::Stacked), 27.0),
        ];
        // In a narrow window the gaps between groups close up first, so every tool stays clear of
        // the panel on the right.
        let wanted: f32 = items.iter().map(|i| i.4).sum();
        let start = if two_rows { start } else { start.min(top.right() - 8.0 - wanted).max(layer_at.x + 138.0) };
        let room = top.right() - 8.0 - start;
        let squeeze = if wanted > room { room / wanted } else { 1.0 };
        let mut x = start;
        // The view's own tools in blue, apart from the drawing and machining ones.
        icons::set_tint(Some(theme::HUE_BLUE()));
        for (i, (icon, tip, enabled, active, step)) in items.into_iter().enumerate() {
            let step = (step * squeeze).max(21.0);
            let rect = Rect::from_min_size(pos2(x, tools_y), vec2(step.min(24.0), 24.0));
            let resp = ui
                .interact(rect, ui.scope_id().with(("toolbar", i)), if enabled { Sense::click() } else { Sense::hover() })
                .on_hover_text(tip);
            if active {
                ui.painter().rect_filled(rect, 6.0, theme::ACCENT_SOFT());
            } else if enabled && resp.hovered() {
                ui.painter().rect_filled(rect, 6.0, theme::BUTTON());
            }
            icons::paint(ui.painter(), rect.shrink(1.0), icon, enabled);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
            if icon == Icon::Eye {
                icons::set_tint(None);
                egui::Popup::menu(&resp).width(270.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    self.shown_menu(ui);
                });
                icons::set_tint(Some(theme::HUE_BLUE()));
            }
            if resp.clicked() {
                match icon {
                    Icon::Snap => self.view2d.snap = !self.view2d.snap,
                    Icon::SnapShapes => self.view2d.snap_shapes = !self.view2d.snap_shapes,
                    Icon::SnapObjects => self.shown.model2d = !self.shown.model2d,
                    Icon::Grid => self.view2d.grid = !self.view2d.grid,
                    Icon::Pan => self.tool = if self.tool == Tool2::Pan { Tool2::Select } else { Tool2::Pan },
                    Icon::ZoomBox => self.tool = if self.tool == Tool2::ZoomBox { Tool2::Select } else { Tool2::ZoomBox },
                    Icon::ZoomFit => self.zoom_to_job(),
                    Icon::ZoomSel => {
                        let inner = Rect::from_min_max(view.min + vec2(25.0, 25.0), view.max - vec2(16.0, 16.0));
                        self.fit_selection(inner);
                    }
                    Icon::ShowVectors => self.shown.vectors = !self.shown.vectors,
                    Icon::ShowPaths => self.shown.toolpaths = !self.shown.toolpaths,
                    Icon::ShowModel => {
                        self.view3d = true;
                        self.carve.sim = None;
                        self.carve.anim = Anim::default();
                        self.bump_surface();
                    }
                    Icon::TileSide => self.tile(crate::app::Tiling::SideBySide),
                    Icon::TileStacked => self.tile(crate::app::Tiling::Stacked),
                    _ => {}
                }
            }
            x += step;
        }
        icons::set_tint(None);
        // A two-sided job adds two buttons: which way the block turns over, and which side is in use
        // ("Change flip direction" and "Toggle Top / Bottom Side").
        if self.doc.job.two_sided {
            // When they don't fit after the tools, they go at the end of the row above.
            let (mut x, tools_y) = if x + 7.0 + 2.0 * 27.0 > top.right() - 4.0 && two_rows {
                (top.right() - 7.0 - 2.0 * 27.0 - 4.0, top.top() + 4.0)
            } else {
                (x, tools_y)
            };
            let flip = if self.doc.job.flip_around_y { Icon::FlipAroundY } else { Icon::FlipAroundX };
            let side = if self.doc.active_face == 0 { Icon::SideTop } else { Icon::SideBottom };
            for (i, (icon, tip)) in [(flip, crate::i18n::tr("Change flip direction")), (side, crate::i18n::tr("Toggle Top / Bottom Side"))]
                .into_iter()
                .enumerate()
            {
                let rect = Rect::from_min_size(pos2(x + 7.0, tools_y), vec2(24.0, 24.0));
                let resp = ui.interact(rect, ui.scope_id().with(("sides", i)), Sense::click()).on_hover_text(tip);
                if resp.hovered() {
                    ui.painter().rect_filled(rect, 6.0, theme::BUTTON());
                }
                icons::paint(ui.painter(), rect.shrink(1.0), icon, true);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
                if resp.clicked() {
                    if i == 0 {
                        self.change_flip_direction();
                    } else {
                        self.set_active_face(1 - self.doc.active_face);
                    }
                }
                x += 27.0;
            }
        }
    }

    // ----- Floating windows -----

    fn windows(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.dim_editor(&ctx);
        self.keep_template_window(&ctx);
        self.op_windows(&ctx);
        self.recalc_window(&ctx);
        self.no_go_window(&ctx);
        self.inlay_window(&ctx);
        if self.tool_list.open {
            self.tool_list(&ctx);
        }
        if self.time_open {
            let mut open = true;
            egui::Window::new(crate::i18n::tr("Machining Time")).open(&mut open).collapsible(false).resizable(false).show(&ctx, |ui| {
                let mut total = 0.0;
                let rapid = self.usual_rapid();
                for t in self.doc.toolpaths.iter().filter(|t| t.visible && self.doc.toolpath_on_side(t)) {
                    let s = self.toolpath_seconds(t, rapid);
                    total += s;
                    ui.label(format!("{}: {}", t.op.name, duration(s)));
                }
                ui.separator();
                bold(ui, &tf!("Visible toolpaths: {}", duration(total)));
                // Optimised groups go in the file in a shorter order: the time that order takes.
                let chosen: Vec<&Toolpath> = self.doc.toolpaths.iter().filter(|t| t.visible && self.doc.toolpath_on_side(t)).collect();
                if let Some(list) = self.optimized_for_output(&chosen) {
                    let optimised: f64 = list.iter().map(|t| self.toolpath_seconds(t, rapid)).sum();
                    bold(ui, &tf!("In the optimised order: {}", duration(optimised)));
                    if total - optimised >= 1.0 {
                        ui.label(RichText::new(tf!("{} saved by the optimised groups.", duration(total - optimised))).color(theme::ACCENT));
                    }
                }
                match self.machine_in_use().filter(|_| self.machine_rates().is_some()) {
                    Some(m) => ui.label(RichText::new(tf!("An estimate for {}: its fast moves, fastest cut and acceleration, slowing down for each turn.", m.name)).size(11.5)),
                    None => ui.label(RichText::new(crate::i18n::tr("An estimate: cutting and lifting count double, and fast moves go at 100 mm/s. For your machine's own speeds and acceleration, choose it in CNC machines.")).size(11.5)),
                };
            });
            self.time_open = open;
        }
        if self.about_open {
            let mut open = true;
            egui::Window::new(crate::i18n::tr("About Burin")).open(&mut open).collapsible(false).resizable(false).show(&ctx, |ui| {
                // The version, then how the 3D view is drawn.
                let drawing = crate::startup::drawing_name(&crate::startup::graphics_line(), crate::platform::WEB);
                ui.label(RichText::new(tf!("Burin {} ({})", env!("CARGO_PKG_VERSION"), drawing)).strong().size(16.0));
                ui.label(crate::i18n::tr("Design, model and cut for CNC carving."));
                ui.label(RichText::new(crate::i18n::tr("Free software under the GNU GPL, version 3 or later.")).color(theme::MUTED()));
                ui.hyperlink_to("burin.cc", "https://burin.cc");
                ui.add_space(4.0);
                ui.label(crate::i18n::tr("Check every machine file in a simulator or above the material before cutting."));
            });
            self.about_open = open;
        }
        if let Some(text) = self.message.clone() {
            egui::Window::new("Burin").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(
                &ctx,
                |ui| {
                    ui.label(text);
                    ui.vertical_centered(|ui| {
                        if primary(ui, "OK", 74.0).clicked() {
                            self.message = None;
                        }
                    });
                },
            );
        }
    }
}

/// The shape's icon and name at the head of its form, and whether a shape is being changed.
fn draw_form_head(ui: &mut Ui, kind: DrawKind, editing: bool) {
    let (icon, name) = match kind {
        DrawKind::Circle => (Icon::Circle, crate::i18n::tr("Circle")),
        DrawKind::Ellipse => (Icon::Ellipse, crate::i18n::tr("Ellipse")),
        DrawKind::Rect => (Icon::Rect, crate::i18n::tr("Rectangle")),
        DrawKind::Polygon => (Icon::Polygon, crate::i18n::tr("Polygon")),
        DrawKind::Star => (Icon::Star, crate::i18n::tr("Star")),
        DrawKind::Polyline => (Icon::Lines, crate::i18n::tr("Lines")),
        DrawKind::Arc => (Icon::Arc, crate::i18n::tr("Arc")),
        DrawKind::Curve => (Icon::Curve, crate::i18n::tr("Curve")),
        DrawKind::Spiral => (Icon::Spiral, crate::i18n::tr("Spiral")),
        DrawKind::Text => (Icon::Text, crate::i18n::tr("Text")),
    };
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
        icons::paint(ui.painter(), r, icon, true);
        bold_sized(ui, name, 15.0, TEXT());
        if editing {
            ui.label(RichText::new(crate::i18n::tr("changing it")).size(11.0).color(ACCENT));
        }
    });
}

fn ellipse_size_fields(ui: &mut Ui, f: &mut DrawForm, unit: &str) {
    labelled_formula(ui, crate::i18n::tr("Across"), 54.0, &mut f.rx, slot(&mut f.formulas, "rx"), 54.0, unit);
    labelled_formula(ui, crate::i18n::tr("Up"), 54.0, &mut f.ry, slot(&mut f.formulas, "ry"), 54.0, unit);
}

fn rect_size_fields(ui: &mut Ui, f: &mut DrawForm, unit: &str) {
    labelled_formula(ui, crate::i18n::tr("Width"), 54.0, &mut f.w, slot(&mut f.formulas, "w"), 54.0, unit);
    labelled_formula(ui, crate::i18n::tr("Height"), 54.0, &mut f.h, slot(&mut f.formulas, "h"), 54.0, unit);
    labelled_formula(ui, crate::i18n::tr("Rounded corners"), 54.0, &mut f.corner, slot(&mut f.formulas, "corner"), 54.0, unit);
}

fn polygon_size_fields(ui: &mut Ui, f: &mut DrawForm, unit: &str) {
    labelled_formula(ui, crate::i18n::tr("Radius"), 54.0, &mut f.r, slot(&mut f.formulas, "r"), 54.0, unit);
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr("Sides"));
        count_box(ui, &mut f.sides, 54.0);
    });
    // The length of one side, which sets the radius for the number of sides.
    let mut side = DrawForm::side_of(f.r, f.sides);
    if labelled(ui, crate::i18n::tr("Side length"), 54.0, &mut side, 54.0, unit) && side > 0.0 {
        f.r = DrawForm::radius_for_side(side, f.sides);
        f.formulas.remove("r");
    }
}

fn star_size_fields(ui: &mut Ui, f: &mut DrawForm, unit: &str) {
    labelled_formula(ui, crate::i18n::tr("Tips at"), 54.0, &mut f.r, slot(&mut f.formulas, "r"), 54.0, unit);
    labelled_formula(ui, crate::i18n::tr("Hollows at"), 54.0, &mut f.inner, slot(&mut f.formulas, "inner"), 54.0, unit);
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr("Points"));
        count_box(ui, &mut f.sides, 54.0);
    });
}

fn spiral_size_fields(ui: &mut Ui, f: &mut DrawForm, unit: &str) {
    labelled_formula(ui, crate::i18n::tr("Radius"), 54.0, &mut f.r, slot(&mut f.formulas, "r"), 54.0, unit);
    labelled_formula(ui, crate::i18n::tr("Turns"), 54.0, &mut f.turns, slot(&mut f.formulas, "turns"), 54.0, "");
}

fn arc_size_fields(ui: &mut Ui, f: &mut DrawForm, unit: &str) {
    labelled_formula(ui, crate::i18n::tr("Radius"), 54.0, &mut f.r, slot(&mut f.formulas, "r"), 54.0, unit);
    let degrees = crate::i18n::tr("degrees");
    labelled_formula(ui, crate::i18n::tr("Starts at angle"), 54.0, &mut f.start, slot(&mut f.formulas, "start"), 54.0, degrees);
    labelled_formula(ui, crate::i18n::tr("Goes round"), 54.0, &mut f.sweep, slot(&mut f.formulas, "sweep"), 54.0, degrees);
}

/// The button that fits the text into the chosen shape, and the share of it the text fills.
fn fit_text_row(ui: &mut Ui, f: &mut DrawForm, target: Option<(geom::P, geom::P)>) {
    ui.horizontal(|ui| {
        let fit = ui
            .add_enabled(target.is_some(), egui::Button::new(crate::i18n::tr("Fit to Selected Shape")))
            .on_disabled_hover_text(crate::i18n::tr("Select the shape to fill first."));
        number(ui, &mut f.fill_percent, 40.0);
        ui.label("%");
        if fit.clicked() {
            let layout = crate::fonts::BoxLayout {
                percent: f.fill_percent,
                margin: f.text_margin,
                spread_letters: f.spread_letters,
                centre_across: false,
            };
            if let Some((at, height, spacing)) =
                target.and_then(|(lo, hi)| crate::fonts::lay_out_in_box(&f.text, &f.text_style, lo, hi, &layout))
            {
                f.c = at;
                f.text_height = height;
                f.text_style.spacing = spacing;
            }
        }
    });
}

fn text_margin_pills(ui: &mut Ui, f: &mut DrawForm) {
    use crate::fonts::Margin;
    let margins = [Margin::None, Margin::Normal, Margin::Wide];
    let at = margins.iter().position(|m| *m == f.text_margin).unwrap_or(1);
    if let Some(k) = pictured_pills(
        ui,
        &[
            (Some(Pic::MarginNone), crate::i18n::tr("None")),
            (Some(Pic::MarginNormal), crate::i18n::tr("Normal")),
            (Some(Pic::MarginWide), crate::i18n::tr("Wide")),
        ],
        at,
    ) {
        f.text_margin = margins[k];
    }
}

/// What the form says about changing shapes, and about leaving it.
fn draw_form_hint(ui: &mut Ui, editing: bool) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
        icons::paint(ui.painter(), r, Icon::Select, true);
        let hint = if editing {
            crate::i18n::tr("Changes go to the selected shape. Draw on the sheet for a new one.")
        } else {
            crate::i18n::tr("Shift-click a shape to change it here.")
        };
        ui.vertical(|ui| {
            ui.add(egui::Label::new(RichText::new(hint).size(11.5).color(MUTED())).wrap());
            ui.add(
                egui::Label::new(RichText::new(crate::i18n::tr("A right click on the sheet leaves the form.")).size(11.5).color(MUTED()))
                    .wrap(),
            );
        });
    });
}

/// The side the tool runs on and its direction, then what to leave on the wall.
fn profile_side_card(ui: &mut Ui, op: &mut crate::toolpath::Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        icon_caps(ui, Icon::TpProfile, crate::i18n::tr("Cut"));
        let side = match op.side {
            Side::Outside => 0,
            Side::Inside => 1,
            Side::On => 2,
        };
        if let Some(k) = pictured_pills(
            ui,
            &[
                (Some(Pic::SideOutside), crate::i18n::tr("Outside")),
                (Some(Pic::SideInside), crate::i18n::tr("Inside")),
                (Some(Pic::SideOn), crate::i18n::tr("On the line")),
            ],
            side,
        ) {
            op.side = [Side::Outside, Side::Inside, Side::On][k];
        }
        explain(
            ui,
            [Pic::SideOutside, Pic::SideInside, Pic::SideOn][side.min(2)],
            match op.side {
                Side::Outside => crate::i18n::tr("The tool runs outside the line: the part keeps its size."),
                Side::Inside => crate::i18n::tr("The tool runs inside the line: the hole keeps its size."),
                Side::On => crate::i18n::tr("The middle of the tool follows the line."),
            },
        );
        icon_caps(ui, Icon::Rotate, crate::i18n::tr("Direction"));
        if let Some(k) = pictured_pills(
            ui,
            &[(Some(Pic::Climb), crate::i18n::tr("Climb")), (Some(Pic::Conventional), crate::i18n::tr("Conventional"))],
            if op.climb { 0 } else { 1 },
        ) {
            op.climb = k == 0;
        }
        explain_direction(ui, op.climb);
        let on = match op.side {
            Side::Outside => AllowanceOn::Part,
            Side::Inside => AllowanceOn::Hole,
            Side::On => AllowanceOn::Line,
        };
        allowance_box(ui, &mut op.allowance, &mut op.formulas.allowance, on, unit);
    });
}

/// The finishing pass: a last cut that takes off a little more.
fn finishing_pass_fields(ui: &mut Ui, op: &mut crate::toolpath::Op, unit: &str) {
    ui.checkbox(&mut op.last_pass, crate::i18n::tr("Finishing pass"));
    if op.last_pass {
        labelled(ui, crate::i18n::tr("It takes off"), 0.0, &mut op.last_allowance, 50.0, unit);
        ui.checkbox(&mut op.last_reverse, crate::i18n::tr("The other way round"));
    }
}

/// Open lines: how a line that doesn't close is gone over.
fn open_lines_card(ui: &mut Ui, op: &mut crate::toolpath::Op) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        icon_caps(ui, Icon::Lines, crate::i18n::tr("Open lines"));
        ui.checkbox(&mut op.zigzag_open, crate::i18n::tr("There and back, without lifting"));
        if op.zigzag_open {
            explain(
                ui,
                Pic::OpenThereAndBack,
                crate::i18n::tr("Each pass goes back along the line from where the last one ended, instead of lifting to start again."),
            );
        }
        ui.checkbox(&mut op.open_either_way, crate::i18n::tr("From whichever end is nearer"));
        if op.open_either_way {
            explain(
                ui,
                Pic::OpenEitherWay,
                crate::i18n::tr("A line is started from its end nearer the tool: less travel between lines. Burin's own extra."),
            );
        }
    });
}

/// One of the rarer sections of a profile's form.
fn profile_section(ui: &mut Ui, op: &mut crate::toolpath::Op, unit: &str, section: usize) {
    match section {
        0 => ramp_section(ui, op, unit),
        1 => lead_section(ui, op, unit),
        2 => order_section(ui, op),
        3 => start_section(ui, op),
        _ => corners_section(ui, op),
    }
}

/// Ramping down into the wood instead of plunging.
fn ramp_section(ui: &mut Ui, op: &mut crate::toolpath::Op, unit: &str) {
    ui.spacing_mut().item_spacing.y = 2.0;
    use crate::toolpath::RampKind;
    ui.checkbox(&mut op.ramp, crate::i18n::tr("Ramp down instead of plunging"));
    if op.ramp {
        let kinds = [RampKind::Smooth, RampKind::ZigZag, RampKind::Spiral];
        if let Some(k) = pictured_pills(
            ui,
            &[
                (Some(Pic::RampSmooth), crate::i18n::tr("Smooth")),
                (Some(Pic::RampZigZag), crate::i18n::tr("Zig Zag")),
                (Some(Pic::RampSpiral), crate::i18n::tr("Spiral")),
            ],
            kinds.iter().position(|k| *k == op.ramp_kind).unwrap_or(0),
        ) {
            op.ramp_kind = kinds[k];
        }
        explain(
            ui,
            [Pic::RampSmooth, Pic::RampZigZag, Pic::RampSpiral][kinds.iter().position(|k| *k == op.ramp_kind).unwrap_or(0)],
            match op.ramp_kind {
                RampKind::Smooth => crate::i18n::tr("Goes down along the cut in one slope."),
                RampKind::ZigZag => crate::i18n::tr("Goes down back and forth over a short stretch."),
                RampKind::Spiral => crate::i18n::tr("Goes down little by little all the way round."),
            },
        );
        if op.ramp_kind == RampKind::Spiral {
            ui.label(RichText::new(crate::i18n::tr("Slopes all the way around each closed shape.")).size(11.5).color(MUTED()));
        } else {
            ui.add_enabled_ui(op.lead, |ui| {
                ui.checkbox(&mut op.ramp_on_lead, crate::i18n::tr("Ramp on Lead In"));
            });
            ui.add_enabled_ui(!(op.lead && op.ramp_on_lead), |ui| {
                if let Some(k) = pictured_pills(
                    ui,
                    &[(Some(Pic::RampDistance), crate::i18n::tr("Distance")), (Some(Pic::RampAngle), crate::i18n::tr("Angle"))],
                    usize::from(op.ramp_by_angle),
                ) {
                    op.ramp_by_angle = k == 1;
                }
                if op.ramp_by_angle {
                    labelled(ui, crate::i18n::tr("Angle"), 96.0, &mut op.ramp_angle, 50.0, crate::i18n::tr("degrees"));
                    labelled(ui, crate::i18n::tr("Longest"), 96.0, &mut op.ramp_angle_limit, 50.0, unit);
                } else {
                    labelled(ui, crate::i18n::tr("Distance"), 96.0, &mut op.ramp_distance, 50.0, unit);
                }
            });
        }
    }
}

/// Coming in from the side, and leaving the same way.
fn lead_section(ui: &mut Ui, op: &mut crate::toolpath::Op, unit: &str) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.checkbox(&mut op.lead, crate::i18n::tr("Come in from the side"));
    if op.lead {
        if let Some(k) = pictured_pills(
            ui,
            &[(Some(Pic::LeadStraight), crate::i18n::tr("Straight")), (Some(Pic::LeadCircular), crate::i18n::tr("Circular"))],
            usize::from(op.lead_circular),
        ) {
            op.lead_circular = k == 1;
        }
        explain(
            ui,
            if op.lead_circular { Pic::LeadCircular } else { Pic::LeadStraight },
            if op.lead_circular {
                crate::i18n::tr("Curves into the cut: no mark where it starts.")
            } else {
                crate::i18n::tr("Comes in on a straight line from the waste side.")
            },
        );
        if op.lead_circular {
            labelled(ui, crate::i18n::tr("Radius"), 96.0, &mut op.lead_radius, 50.0, unit);
            // How far it reaches: its length, or how far round it turns on the edge.
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::RampDistance), crate::i18n::tr("Length")), (Some(Pic::RampAngle), crate::i18n::tr("Turn"))],
                usize::from(op.lead_by_angle),
            ) {
                op.lead_by_angle = k == 1;
            }
            if op.lead_by_angle {
                labelled(ui, crate::i18n::tr("Turn"), 96.0, &mut op.lead_sweep, 50.0, crate::i18n::tr("degrees"));
                op.lead_sweep = op.lead_sweep.clamp(1.0, 90.0);
                ui.label(
                    RichText::new(tf!(
                        "A quarter turn at most. That's {} {} of lead.",
                        toolpath::trim((op.lead_length() * 1000.0).round() / 1000.0),
                        unit
                    ))
                    .size(11.5)
                    .color(MUTED()),
                );
            } else {
                labelled(ui, crate::i18n::tr("Lead"), 96.0, &mut op.lead_distance, 50.0, unit);
            }
        } else {
            labelled(ui, crate::i18n::tr("Angle"), 96.0, &mut op.lead_angle, 50.0, crate::i18n::tr("degrees"));
            labelled(ui, crate::i18n::tr("Lead"), 96.0, &mut op.lead_distance, 50.0, unit);
        }
        ui.checkbox(&mut op.lead_out, crate::i18n::tr("Leave the same way"));
        labelled(ui, crate::i18n::tr("Overcut"), 96.0, &mut op.overcut, 50.0, unit);
    }
}

/// The orders to try the shapes in.
fn order_section(ui: &mut Ui, op: &mut crate::toolpath::Op) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(
        RichText::new(crate::i18n::tr(
            "Select one or more ways to try. With several, the one with the shortest travel between shapes is used.",
        ))
        .size(11.5)
        .color(MUTED()),
    );
    let mut c = op.order_choices.unwrap_or_default();
    ui.checkbox(&mut c.selection, crate::i18n::tr("Vector Selection Order"));
    ui.checkbox(&mut c.left_to_right, crate::i18n::tr("Left to Right"));
    ui.checkbox(&mut c.bottom_to_top, crate::i18n::tr("Bottom to Top"));
    ui.checkbox(&mut c.grid, crate::i18n::tr("Grid"));
    ui.checkbox(&mut c.shortest, crate::i18n::tr("Shortest Path"));
    op.order_choices = Some(c);
    // Keeping the order of clicks needs the shapes gathered that way.
    op.order = if c.selection { Order::AsDrawn } else { Order::Nearest };
}

/// Where each shape starts.
fn start_section(ui: &mut Ui, op: &mut crate::toolpath::Op) {
    use crate::toolpath::StartAt;
    ui.spacing_mut().item_spacing.y = 2.0;
    let chosen = match op.start_at {
        StartAt::Keep => 0,
        StartAt::Optimize => 1,
        StartAt::Near(_) => 2,
    };
    explain(
        ui,
        [Pic::StartDrawn, Pic::StartNearest, Pic::StartPoint][chosen],
        match chosen {
            0 => crate::i18n::tr("Each shape starts where it was drawn from."),
            1 => crate::i18n::tr("Each shape starts at its point nearest the tool."),
            _ => crate::i18n::tr("Each shape starts nearest the point picked below."),
        },
    );
    match pictured_pills(
        ui,
        &[
            (Some(Pic::StartDrawn), crate::i18n::tr("As drawn")),
            (Some(Pic::StartNearest), crate::i18n::tr("Nearest")),
            (Some(Pic::StartPoint), crate::i18n::tr("Near a point")),
        ],
        chosen,
    ) {
        Some(0) => {
            op.start_at = StartAt::Keep;
            op.start_mid_span = false;
        }
        Some(1) => op.start_at = StartAt::Optimize,
        Some(2) if chosen != 2 => op.start_at = StartAt::Near(0),
        _ => {}
    }
    let placed = matches!(op.start_at, StartAt::Near(_));
    ui.add_enabled_ui(placed, |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(96.0, 70.0), Sense::hover());
        let inner = rect.shrink(9.0);
        ui.painter().rect_stroke(inner, 0.0, Stroke::new(1.0, LINE()), StrokeKind::Inside);
        let (l, r, t, b, cx, cy) = (inner.left(), inner.right(), inner.top(), inner.bottom(), inner.center().x, inner.center().y);
        let spots = [pos2(l, t), pos2(cx, t), pos2(r, t), pos2(r, cy), pos2(r, b), pos2(cx, b), pos2(l, b), pos2(l, cy)];
        for (i, spot) in spots.iter().enumerate() {
            let hit = Rect::from_center_size(*spot, vec2(14.0, 14.0));
            let resp = ui.interact(hit, ui.scope_id().with(("start_spot", i)), if placed { Sense::click() } else { Sense::hover() });
            ui.painter().circle(*spot, 5.0, INPUT(), Stroke::new(1.0, MUTED()));
            if op.start_at == StartAt::Near(i as u8) {
                ui.painter().circle_filled(*spot, 3.0, ACCENT);
            }
            label_widget(&resp, &tf!("Start point {}", i + 1));
            if resp.clicked() {
                op.start_at = StartAt::Near(i as u8);
            }
        }
    });
}

/// Sharp outside corners.
fn corners_section(ui: &mut Ui, op: &mut crate::toolpath::Op) {
    ui.spacing_mut().item_spacing.y = 3.0;
    ui.add_enabled_ui(op.side == Side::Outside, |ui| {
        ui.checkbox(&mut op.sharp_corners, crate::i18n::tr("Sharp external corners"));
    });
    if op.side != Side::Outside {
        ui.label(RichText::new(crate::i18n::tr("Only for cuts on the outside of a shape.")).size(11.5).color(MUTED()));
    } else {
        ui.label(
            RichText::new(crate::i18n::tr(
                "The tool goes all the way into each outside corner, instead of rounding it. Shapes inside each other stay rounded.",
            ))
            .size(11.5)
            .color(MUTED()),
        );
    }
}

/// The simulation's title.
fn preview_head(ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
        icons::paint(ui.painter(), r, Icon::Preview, true);
        bold_sized(ui, crate::i18n::tr("Simulation"), 15.0, TEXT());
    });
}

/// The big button that starts carving, with a play mark before its words.
fn carve_button(ui: &mut Ui, can: bool) -> egui::Response {
    let carve = ui.add_enabled(
        can,
        egui::Button::new(RichText::new(format!("        {}", crate::i18n::tr("Carve it"))).color(theme::ON_ACCENT).strong())
            .fill(ACCENT)
            .min_size(vec2(ui.available_width(), 28.0)),
    );
    label_widget(&carve, crate::i18n::tr("Carve it"));
    // A play mark before the words, drawn as the font has none.
    let tip = pos2(carve.rect.left() + 20.0, carve.rect.center().y);
    let colour = if can { theme::ON_ACCENT } else { MUTED() };
    ui.painter().add(Shape::convex_polygon(
        vec![tip + vec2(-9.0, -6.0), tip + vec2(0.0, 0.0), tip + vec2(-9.0, 6.0)],
        colour,
        Stroke::NONE,
    ));
    carve
}

/// A hint about offcuts, and how long the last picture took.
fn preview_notes(ui: &mut Ui, surface: &crate::view3d::SurfaceState) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
        icons::paint(ui.painter(), r, Icon::Select, true);
        ui.add(
            egui::Label::new(
                RichText::new(crate::i18n::tr("Double-click a loose offcut in the 3D view to take it away.")).size(11.0).color(MUTED()),
            )
            .wrap(),
        );
    });
    if let Some(picture) = surface.picture_seconds {
        let whole = surface.preview_seconds.map_or(String::new(), |s| tf!(", whole preview {s:.1} s"));
        ui.label(RichText::new(tf!("Last picture {picture:.1} s{whole}")).size(11.0).color(MUTED()));
    }
}

/// The title of the stock and origin form.
fn job_setup_head(ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
        icons::paint(ui.painter(), r, Icon::JobSetup, true);
        bold_sized(ui, crate::i18n::tr("Stock & origin"), 15.0, TEXT());
    });
}

pub(crate) fn duration(seconds: f64) -> String {
    let s = seconds.round() as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// A small slab of wood, used as the picture in several panels.
/// A point on the top of the wood block: 0,0 is the job's bottom left corner, 1,1 its top right.
pub(crate) fn wood_top_point(r: Rect, u: f32, v: f32) -> egui::Pos2 {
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
pub(crate) fn wood_block(p: &egui::Painter, r: Rect) {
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
pub(crate) fn zero_marker(p: &egui::Painter, at: egui::Pos2) {
    let white = Stroke::new(1.4, Color32::WHITE);
    p.circle_stroke(at, 4.0, white);
    p.line_segment([at - vec2(7.0, 0.0), at + vec2(7.0, 0.0)], white);
    p.line_segment([at - vec2(0.0, 7.0), at + vec2(0.0, 7.0)], white);
}

/// The two halves of the view area, the first one for the view in use, with a small gap between.
pub(crate) fn tile_rects(view: Rect, tiling: crate::app::Tiling) -> (Rect, Rect) {
    let gap = TILE_GAP / 2.0;
    match tiling {
        crate::app::Tiling::SideBySide => {
            let mid = view.center().x;
            (Rect::from_min_max(view.min, pos2(mid - gap, view.bottom())), Rect::from_min_max(pos2(mid + gap, view.top()), view.max))
        }
        crate::app::Tiling::Stacked => {
            let mid = view.center().y;
            (Rect::from_min_max(view.min, pos2(view.right(), mid - gap)), Rect::from_min_max(pos2(view.left(), mid + gap), view.max))
        }
    }
}

/// Space between two tiled views, in points.
const TILE_GAP: f32 = 4.0;

/// The place a box keeps its sum in, for one field of a shape's form.
fn slot<'a>(sums: &'a mut std::collections::BTreeMap<String, String>, key: &str) -> &'a mut String {
    sums.entry(key.to_string()).or_default()
}
