//! The window: menus, side panels, forms and the status bar.

use crate::ui::app::*;
use crate::ui::drawing::guides;
use egui::{Frame, Margin, Rect, Ui};

use crate::ui::illustrations::*;
use crate::ui::job_setup::*;
use crate::ui::picture_widgets::*;
use crate::ui::rails::*;
use crate::ui::side_panels::PanelSide;
use crate::ui::theme::setup_style;
use crate::ui::theme::{CHROME, WORKSPACE};
use crate::ui::toolpaths::allowance::*;
use crate::ui::widgets::*;

mod app;
mod app_state;
#[cfg(test)]
mod app_tests;
mod bars;
mod centre;
mod clipart;
mod crash;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod desktop;
mod dialog;
mod drawing;
mod drawing_pics;
mod faces;
mod feedback;
mod files;
mod folders;
mod form_types;
mod help;
mod icons;
mod illustrations;
mod job_setup;
mod keys;
mod linuxmenu;
mod menus;
mod model;
mod model_pics;
#[cfg(test)]
mod monkey;
mod palette;
mod panels;
mod picture_widgets;
mod pieces;
mod preferences;
mod rails;
mod settings;
mod settings_io;
mod sheets;
mod sheets_output;
mod shortcuts;
mod side_panels;
mod solidcraft;
mod start_screen;
mod starters;
mod startup;
mod states;
mod support;
mod theme;
mod thumbs;
mod toolpaths;
#[cfg(test)]
mod ui_tests;
mod update;
mod variables;
#[cfg(target_arch = "wasm32")]
mod web;
mod widgets;

/// The width of the strip of section icons along the left edge, in points.
const RAIL_W: f32 = 44.0;

impl App {
    // ----- The whole window -----

    fn frame(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.frame_setup(ui, &ctx);
        self.follow_folders();
        self.dialog_windows(&ctx);
        self.frame_bookkeeping(&ctx);
        self.keep_wave_preview();
        self.busy_apply_step(&ctx);
        if let Some(text) = self.clipboard.text_out.take() {
            ctx.copy_text(text);
        }
        self.poll_solidcraft();
        if self.files.solidcraft_job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        self.keyboard(ui);
        self.drawing.maintain_constraints(&mut self.work);
        self.play_preview(ui);
        self.layout_panels(ui, &ctx);
        self.windows(ui);
        // Last, so that a shape let go this frame counts at once, whatever is on the screen.
        self.machining.note_changed_shapes(&mut self.work, &self.drawing);
        // Started just now, by the shape let go or a button above.
        if self.machining.recalc.is_some() {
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
        if self.work.doc.job.keep_sizes_sane() {
            self.work.notices.status = tf!(
                "The job's sizes are kept between 1 mm and {} m across, and up to {} m thick.",
                crate::project::Job::WIDEST_MM / 1000.0,
                crate::project::Job::THICKEST_MM / 1000.0
            );
        }
        if self.work.notices.message.is_none() {
            self.work.notices.message = crate::ui::settings::trouble();
        }
        crate::ui::icons::set_tint(None);
        crate::formula::set_context(self.work.doc.variables.context(&self.work.doc.job));
        if let Some(filter) = self.shape_forms.open_font_list.take() {
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique(crate::ui::drawing::fontpick::OPEN_FONT_LIST), filter));
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.work.has_unsaved_work() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.files.leave = Some(Leave::Close);
        }
    }

    /// The windows that open over the work, each when it has been asked for.
    fn dialog_windows(&mut self, ctx: &egui::Context) {
        self.leave_window(ctx);
        self.preferences_window(ctx);
        self.machining.tp_tools.merge_window(&mut self.work, &mut self.model3d, ctx);
        self.array_window(ctx);
        guides::guide_window(&mut self.drawing, &mut self.work, &self.layout, ctx);
        self.var_copy_window(ctx);
        self.shape_windows.missing_fonts_window(&mut self.work, ctx);
        self.pick_wanted_font(ctx);
        self.drawing.rules_window(&mut self.work, &self.layout, ctx);
        self.template_window(ctx);
        self.support_window(ctx);
        self.help_window(ctx);
        self.model3d.scale_z_window(&mut self.work, ctx);
        self.model3d.model_tools.smooth_window(&mut self.work, ctx);
        self.model3d.model_tools.offset_model_window(&mut self.work, ctx);
        self.model3d.texture_area_window(&mut self.work, ctx);
        self.model3d.sculpt_window(&mut self.work, ctx);
        self.model3d.replace_below_window(&mut self.work, ctx);
        self.model3d.emboss_window(&mut self.work, ctx);
        self.model3d.sweep_window(&mut self.work, ctx);
        self.model3d.extrude_window(&mut self.work, ctx);
        self.model3d.model_tools.slice_model_window(&mut self.work, ctx);
        self.model3d.model_tools.draft_model_window(&mut self.work, ctx);
        self.model3d.model_tools.turn_spin_window(&mut self.work, ctx);
        self.variables_window(ctx);
        self.print_setup_window(ctx);
        self.notes_window(ctx);
        self.backups_window(ctx);
        self.machining.checks_window(&mut self.work, &mut self.model3d, ctx);
        self.machining.resume_window(&mut self.work, &mut self.model3d, ctx);
        self.curve_fit_window(ctx);
        self.import_notice_window(ctx);
        self.plates_window(ctx);
        self.machining.machine_setup_window(&mut self.work.notices, ctx);
        self.feedback_window(ctx);
        self.crash_window(ctx);
        self.after_crash_window(ctx);
        self.palette_window(ctx);
    }

    /// The checks and background work that go with every frame.
    fn frame_bookkeeping(&mut self, ctx: &egui::Context) {
        self.drawing.follow_curves(&mut self.work);
        self.keep_recovery();
        self.files_dropped(ctx);
        self.opening_window(ctx);
        crate::ui::crash::set_job(
            self.work.doc.vectors.len(),
            self.work.doc.toolpaths.len(),
            self.work.doc.toolpaths.iter().map(|t| t.moves.len() as u64).sum(),
        );
        self.recalc_question(ctx);
        self.poll_recalc();
    }

    fn keep_wave_preview(&mut self) {
        // The texture form shows its lines on the sheet as its settings change.
        if matches!(&self.drawing.left, LeftForm::Xform(f) if f.kind == Xform::WaveTexture) {
            let _ = self.drawing.wave_preview_lines(&self.work);
        } else {
            self.drawing.wave_preview = None;
        }
    }

    /// A form applied a frame late, so that "Working it out..." shows first.
    fn busy_apply_step(&mut self, ctx: &egui::Context) {
        match self.shape_forms.busy_apply {
            Some(0) => {
                self.shape_forms.busy_apply = None;
                self.drawing.apply_xform(&mut self.work, &mut self.model3d);
            }
            Some(n) => {
                self.shape_forms.busy_apply = Some(n - 1);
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
        if self.model3d.carve.anim.playing {
            let total: usize = self
                .model3d
                .carve
                .anim
                .queue
                .iter()
                .filter_map(|i| self.model3d.carve.anim.queued(&self.work.doc, *i))
                .map(|t| t.moves.len())
                .sum();
            let mut left = if self.model3d.carve.anim.rush {
                usize::MAX
            } else {
                1 + (self.model3d.carve.speed.powi(4) * total as f32 / 45.0) as usize
            };
            // A little at a time, and never for long: the window must go on answering.
            let started = crate::platform::Instant::now();
            let budget = if self.model3d.surface.in_background { std::time::Duration::from_millis(14) } else { std::time::Duration::MAX };
            while left > 0 {
                let some = left.min(500);
                let more = self.model3d.carve.advance_preview(&self.work.doc, some);
                left -= some;
                if !more || started.elapsed() >= budget {
                    break;
                }
            }
            if !self.model3d.carve.anim.playing {
                self.model3d.carve.anim.rush = false;
            }
            self.model3d.bump_surface();
            ui.ctx().request_repaint();
        }
    }

    /// The menu bar, the status bar, the side panels and the drawing.
    fn layout_panels(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        egui::Panel::top("menu")
            .exact_size(34.0)
            .frame(Frame::new().fill(CHROME()).inner_margin(Margin::symmetric(8, 3)))
            .show(ui, |ui| self.menu_bar(ui));
        if self.layout.screen == Screen::Start {
            self.start_screen(ui);
        } else {
            egui::Panel::bottom("status")
                .exact_size(22.0)
                .frame(Frame::new().fill(CHROME()).inner_margin(Margin::symmetric(4, 2)))
                .show(ui, |ui| self.status_bar(ui));
            self.follow_persona();
            let left = self.left_panel(ui);
            let right = self.right_panel(ui);
            egui::CentralPanel::default().frame(Frame::new().fill(WORKSPACE())).show(ui, |ui| self.centre(ui));
            for (side, panel) in [(PanelSide::Left, left), (PanelSide::Right, right)] {
                if let Some(panel) = panel {
                    self.panel_edge(ui, side, panel);
                }
            }
            self.shape_forms.inspector(&mut self.work, &self.layout, ctx);
        }
    }

    fn zoom_to_job(&mut self) {
        if self.layout.view3d {
            self.model3d.cam.zoom = 1.0;
            self.model3d.cam.pan = egui::Vec2::ZERO;
        } else {
            self.drawing.view2d.auto_fit = true;
            self.drawing.view2d.rect = Rect::NOTHING;
        }
    }
}

fn duration(seconds: f64) -> String {
    let s = seconds.round() as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
