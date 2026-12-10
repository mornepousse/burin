//! The window: menus, side panels, forms and the status bar.

pub mod allowance;
pub mod app;
pub mod app_state;
#[cfg(test)]
pub mod app_tests;
pub mod backups;
pub mod bars;
pub mod bitmap;
pub mod boardpicture;
pub mod bulk;
pub mod canvas;
pub mod centre;
pub mod checks;
pub mod clipart;
pub mod complist;
pub mod constraints;
pub mod cornerhandle;
pub mod crash;
pub mod curvefit;
pub mod curvetextform;
#[cfg(not(target_arch = "wasm32"))]
pub mod desktop;
pub mod dialog;
pub mod dimhandle;
pub mod distort;
pub mod doc;
pub mod draw3d;
pub mod draw_forms;
pub mod drawing_pics;
pub mod drawing_tab;
pub mod edit;
pub mod faces;
pub mod feedback;
pub mod file_actions;
pub mod filletmarks;
pub mod folders;
pub mod fontpick;
pub mod form_types;
pub mod gcodeimport;
pub mod guides;
pub mod help;
pub mod history;
pub mod icons;
pub mod illustrations;
pub mod importing;
pub mod inlay;
pub mod inspector;
pub mod job_setup;
pub mod jobsheet;
pub mod keys;
pub mod layerlist;
pub mod linetool;
pub mod linuxmenu;
pub mod livehelp;
pub mod machines;
pub mod machinesetup;
pub mod material_form;
pub mod measure;
pub mod menus;
pub mod merge;
pub mod model_pics;
pub mod modeltools;
#[cfg(test)]
pub mod monkey;
pub mod nesting;
pub mod nodes;
pub mod nogo;
pub mod op_cards;
pub mod op_forms;
pub mod opdialogs;
pub mod palette;
pub mod panels;
pub mod pencil;
pub mod picture_widgets;
pub mod pictures;
pub mod pieces;
pub mod plates;
pub mod preferences;
pub mod preview_carve;
pub mod preview_panel;
pub mod printing;
pub mod profile_forms;
pub mod project_io;
pub mod projtemplates;
pub mod rails;
pub mod recalc;
pub mod recovery;
pub mod relief_import;
pub mod replacebelow;
pub mod save_form;
pub mod sculpt;
pub mod selection_edit;
pub mod settings;
pub mod settings_io;
pub mod shapeform;
pub mod sheets;
pub mod sheets_output;
pub mod shortcuts;
pub mod snap;
pub mod solidcraft;
pub mod spellcheck;
pub mod start_screen;
pub mod starters;
pub mod startup;
pub mod states;
pub mod support;
pub mod sweepwin;
pub mod templates;
pub mod theme;
pub mod thumbs;
pub mod tool_list;
pub mod toolpath_actions;
pub mod toolpath_array;
pub mod toolpath_list;
pub mod toolpath_ops;
pub mod tpgroups;
pub mod turnedbox;
#[cfg(test)]
pub mod ui_tests;
pub mod update;
pub mod varcopy;
pub mod variables;
pub mod view3d;
pub mod viewcube;
pub mod viewprefs;
pub mod wavetexture;
#[cfg(target_arch = "wasm32")]
pub mod web;
pub mod widgets;
pub mod xform_bulk;
pub mod xform_copies;
pub mod xform_forms;

use crate::ui::app::*;
use egui::{Frame, Margin, Rect, Ui};

pub(crate) use crate::ui::allowance::*;
pub(crate) use crate::ui::illustrations::*;
pub(crate) use crate::ui::job_setup::*;
pub(crate) use crate::ui::picture_widgets::*;
pub(crate) use crate::ui::rails::*;
pub use crate::ui::theme::setup_style;
use crate::ui::theme::{CHROME, WORKSPACE};
pub use crate::ui::widgets::*;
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
                crate::ui::app::Job::WIDEST_MM / 1000.0,
                crate::ui::app::Job::THICKEST_MM / 1000.0
            );
        }
        if self.message.is_none() {
            self.message = crate::ui::settings::trouble();
        }
        crate::ui::icons::set_tint(None);
        crate::formula::set_context(self.formula_context());
        if let Some(filter) = self.open_font_list.take() {
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique(crate::ui::fontpick::OPEN_FONT_LIST), filter));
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
        crate::ui::crash::set_job(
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
}

pub(crate) fn duration(seconds: f64) -> String {
    let s = seconds.round() as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
