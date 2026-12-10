//! The material form: the size of the stock and the heights it sets for the job.

use crate::cam::toolpath::{self};
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::panels::{datum_grid, note};
use crate::ui::theme;
use crate::ui::{card, labelled, primary, wide};
use egui::{vec2, Sense, Ui};

impl App {
    pub fn material_form(&mut self, ui: &mut Ui, backup: Box<Doc>) {
        let width = ui.available_width();
        let unit = self.doc.job.unit();
        let mut close: Option<bool> = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| {
                ui.set_width(width - 30.0);
                ui.spacing_mut().item_spacing.y = 6.0;
                // Burin's own layout: the board seen from the side with every height drawn on it,
                // then the settings under icon headings.
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                    crate::ui::icons::paint(ui.painter(), r, Icon::JobSetup, true);
                    crate::ui::bold_sized(ui, crate::i18n::tr("Board and heights"), 15.0, theme::TEXT());
                });
                if self.doc.sheet_count() > 1 {
                    let says = tf!(
                        "Sheet {} of {}: its material and origin are its own.",
                        self.doc.active_sheet as usize + 1,
                        self.doc.sheet_count()
                    );
                    ui.label(egui::RichText::new(says).color(theme::ACCENT));
                }
                self.heights_picture(ui);
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Board"));
                    labelled(
                        ui,
                        crate::i18n::tr("Thickness"),
                        theme::LABEL_AUTO,
                        &mut self.doc.job.thickness,
                        theme::FIELD_FORM_WIDER,
                        unit,
                    );
                    if labelled(
                        ui,
                        crate::i18n::tr("Sacrificial board"),
                        theme::LABEL_AUTO,
                        &mut self.doc.job.spoil_board,
                        theme::FIELD_FORM_WIDER,
                        unit,
                    ) {
                        self.doc.job.spoil_board = self.doc.job.spoil_board.max(0.0);
                    }
                    note(ui, crate::i18n::tr("Cutting into it brings no warning; going past it does."));
                });
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    crate::ui::icon_caps(ui, Icon::Move, crate::i18n::tr("Zero"));
                    ui.horizontal(|ui| {
                        datum_grid(ui, &mut self.doc.job.datum, crate::i18n::tr("XY datum"));
                        ui.vertical(|ui| {
                            ui.checkbox(&mut self.doc.job.use_offset, crate::i18n::tr("Move the origin by"));
                            ui.add_enabled_ui(self.doc.job.use_offset, |ui| {
                                labelled(ui, "X", theme::LABEL_AXIS, &mut self.doc.job.offset[0], theme::FIELD_FORM, "");
                                labelled(ui, "Y", theme::LABEL_AXIS, &mut self.doc.job.offset[1], theme::FIELD_FORM, "");
                            });
                        });
                    });
                    if let Some(k) = crate::ui::pictured_pills(
                        ui,
                        &[
                            (Some(crate::ui::Pic::ZOnTop), crate::i18n::tr("Z on top")),
                            (Some(crate::ui::Pic::ZOnBed), crate::i18n::tr("Z on the bed")),
                        ],
                        usize::from(self.doc.job.z_on_bed),
                    ) {
                        self.doc.job.z_on_bed = k == 1;
                    }
                });
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    crate::ui::icon_caps(ui, Icon::Dome, crate::i18n::tr("The 3D model in the board"));
                    let mut changed = false;
                    let above = self.doc.machine.gap_below.is_none();
                    if let Some(k) = crate::ui::pictured_pills(
                        ui,
                        &[
                            (Some(crate::ui::Pic::ModelGapAbove), crate::i18n::tr("Gap above")),
                            (Some(crate::ui::Pic::ModelGapBelow), crate::i18n::tr("Gap below")),
                        ],
                        if above { 0 } else { 1 },
                    ) {
                        if (k == 0) != above {
                            self.doc.machine.gap_below = if k == 0 { None } else { Some(0.0) };
                            changed = true;
                        }
                    }
                    match &mut self.doc.machine.gap_below {
                        None => {
                            changed |= labelled(
                                ui,
                                crate::i18n::tr("Gap"),
                                theme::LABEL_AUTO,
                                &mut self.doc.machine.gap_above,
                                theme::FIELD_FORM,
                                unit,
                            )
                        }
                        Some(g) => changed |= labelled(ui, crate::i18n::tr("Gap"), theme::LABEL_AUTO, g, theme::FIELD_FORM, unit),
                    }
                    let high = self.model.as_ref().map_or(0.0, |m| m.max() as f64);
                    note(ui, &tf!("Model Thickness  {high:.3} {unit}"));
                    if changed {
                        self.bump_surface();
                    }
                });
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    crate::ui::icon_caps(ui, Icon::Clock, crate::i18n::tr("Fast moves"));
                    labelled(
                        ui,
                        crate::i18n::tr("Travel at"),
                        theme::LABEL_MACHINE_ROWS,
                        &mut self.doc.machine.safe_z,
                        theme::FIELD_FORM,
                        unit,
                    );
                    labelled(
                        ui,
                        crate::i18n::tr("Slow from"),
                        theme::LABEL_MACHINE_ROWS,
                        &mut self.doc.machine.plunge_gap,
                        theme::FIELD_FORM,
                        unit,
                    );
                    note(ui, crate::i18n::tr("Heights above the board, drawn as dashed lines above."));
                    crate::ui::icon_caps(ui, Icon::Pin, crate::i18n::tr("Start and end at"));
                    ui.horizontal(|ui| {
                        labelled(ui, "X", theme::LABEL_AXIS, &mut self.doc.machine.home[0], theme::FIELD_FORM, "");
                        labelled(ui, "Y", theme::LABEL_AXIS, &mut self.doc.machine.home[1], theme::FIELD_FORM, "");
                    });
                    labelled(
                        ui,
                        crate::i18n::tr("Height"),
                        theme::LABEL_MACHINE_ROWS,
                        &mut self.doc.machine.home[2],
                        theme::FIELD_FORM,
                        unit,
                    );
                });
                ui.horizontal(|ui| {
                    if primary(ui, "OK", 74.0).clicked() {
                        close = Some(true);
                    }
                    ui.add_space((ui.available_width() - 80.0).max(0.0));
                    if wide(ui, crate::i18n::tr("Cancel"), 74.0).clicked() {
                        close = Some(false);
                    }
                });
            });
        });
        match close {
            Some(true) => {
                self.doc.job.thickness = self.doc.job.thickness.max(0.001);
                self.right = RightMode::List;
                self.carve.sim = None;
                self.material_accepted(&backup);
                self.bump_surface();
            }
            Some(false) => {
                self.doc = *backup;
                self.right = RightMode::List;
                self.bump_surface();
            }
            None => {}
        }
    }

    /// The board from the side, in proportion: the sacrificial board under it, the model inside,
    /// the slow-down and travel heights above it as dashed lines, the start point and the zero.
    fn heights_picture(&self, ui: &mut Ui) {
        use egui::{pos2, Rect};
        let unit = self.doc.job.unit();
        let job = &self.doc.job;
        let m = &self.doc.machine;
        let w = ui.available_width();
        let (area, _) = ui.allocate_exact_size(vec2(w, 120.0), Sense::hover());
        let p = ui.painter_at(area);
        p.rect_filled(area, 8.0, theme::CARD());
        let t = job.thickness.max(crate::geom::NEAR);
        let board = job.spoil_board.max(0.0);
        let above = m.safe_z.max(m.plunge_gap).max(m.home[2]).max(0.0);
        let total = board + t + above;
        let room = Rect::from_min_max(area.min + vec2(40.0, 16.0), area.max - vec2(58.0, 12.0));
        // The spoil board keeps at least 16 px so it stays visible; the rest is in proportion.
        let band = if board > 0.0 { ((board * room.height() as f64 / total.max(crate::geom::NEAR)) as f32).max(16.0) } else { 0.0 };
        let k = (room.height() - band) as f64 / (t + above).max(crate::geom::NEAR);
        let y = |z: f64| {
            if z >= 0.0 || board <= 0.0 {
                room.bottom() - band - (z * k) as f32
            } else {
                room.bottom() - band * (1.0 + (z / board) as f32)
            }
        };
        let (l, r) = (room.left(), room.right());
        if board > 0.0 {
            // The spoil board: MDF brown with hatching, so it reads on both the dark and light grounds.
            let sb = egui::Rect::from_min_max(pos2(l, y(0.0)), pos2(r, y(-board)));
            let edge = egui::Color32::from_rgb(70, 42, 20);
            p.rect_filled(sb, 1.0, egui::Color32::from_rgb(168, 118, 72));
            let hatch = p.with_clip_rect(sb);
            let mut x = sb.left() - sb.height();
            while x < sb.right() {
                hatch.line_segment(
                    [pos2(x, sb.bottom()), pos2(x + sb.height(), sb.top())],
                    egui::Stroke::new(1.0, egui::Color32::from_rgb(120, 80, 45)),
                );
                x += 6.0;
            }
            p.rect_stroke(sb, 1.0, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
            p.text(
                pos2(r + 4.0, sb.center().y),
                egui::Align2::LEFT_CENTER,
                tf!("spoil {}", toolpath::trim(board)),
                egui::FontId::proportional(10.5),
                egui::Color32::from_rgb(190, 135, 85),
            );
        }
        p.rect(
            egui::Rect::from_min_max(pos2(l, y(t)), pos2(r, y(0.0))),
            1.0,
            egui::Color32::from_rgb(255, 180, 0),
            egui::Stroke::new(1.0, egui::Color32::from_rgb(90, 28, 0)),
            egui::StrokeKind::Inside,
        );
        if let Some(model) = &self.model {
            let high = (model.max() as f64).min(t);
            let base = match m.gap_below {
                Some(g) => g.min(t - high).max(0.0),
                None => (t - m.gap_above - high).max(0.0),
            };
            let pts =
                vec![pos2(l + 10.0, y(base)), pos2(l + 30.0, y(base + high)), pos2(r - 30.0, y(base + high)), pos2(r - 10.0, y(base))];
            p.add(egui::Shape::line(pts, egui::Stroke::new(1.6, egui::Color32::from_rgb(90, 28, 0))));
        }
        let dashed = |z: f64, text: String, colour: egui::Color32| {
            let yy = y(t + z);
            p.extend(egui::Shape::dashed_line(&[pos2(l, yy), pos2(r, yy)], egui::Stroke::new(1.0, colour), 4.0, 3.0));
            p.text(pos2(r + 4.0, yy), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(10.5), colour);
        };
        // The two lines' words keep apart when the heights are close.
        let close = ((m.safe_z - m.plunge_gap) * k).abs() < 12.0;
        dashed(m.safe_z, tf!("travel {}", toolpath::trim(m.safe_z)), theme::ACCENT);
        if close {
            let yy = y(t + m.plunge_gap);
            p.extend(egui::Shape::dashed_line(&[pos2(l, yy), pos2(r, yy)], egui::Stroke::new(1.0, theme::MUTED()), 4.0, 3.0));
            p.text(
                pos2(r + 4.0, yy + 11.0),
                egui::Align2::LEFT_CENTER,
                tf!("slow {}", toolpath::trim(m.plunge_gap)),
                egui::FontId::proportional(10.5),
                theme::MUTED(),
            );
        } else {
            dashed(m.plunge_gap, tf!("slow {}", toolpath::trim(m.plunge_gap)), theme::MUTED());
        }
        let home = pos2(l + 12.0, y(t + m.home[2]));
        p.circle_filled(home, 3.5, theme::ACCENT);
        p.text(
            home + vec2(7.0, 0.0),
            egui::Align2::LEFT_CENTER,
            crate::i18n::tr("start"),
            egui::FontId::proportional(10.5),
            theme::MUTED(),
        );
        let zero_y = if job.z_on_bed { y(0.0) } else { y(t) };
        p.text(pos2(l - 6.0, zero_y), egui::Align2::RIGHT_CENTER, "Z0", egui::FontId::proportional(11.0), theme::TEXT());
        p.text(
            pos2(r + 4.0, (y(t) + y(0.0)) / 2.0),
            egui::Align2::LEFT_CENTER,
            format!("{} {unit}", toolpath::trim(t)),
            egui::FontId::proportional(10.5),
            theme::TEXT(),
        );
    }
}
