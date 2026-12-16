//! The clearing cards of the toolpath form: the larger tools that clear first, and how a pocket or the flats of a V-carve are cleared.

use crate::cam::toolpath::{self, Op, ProfilePass};
use crate::project::Doc;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::theme;
use crate::ui::toolpaths::allowance::allowance_box;
use crate::ui::toolpaths::clearing_diagrams::{pocket_diagram, ramp_straight_diagram};
use crate::ui::{card, framed_group, labelled};
use egui::{RichText, Ui};

impl ToolListState {
    /// The larger tool used to clear a pocket or the flats of a V-carve.
    pub(super) fn clearance_card(&mut self, doc: &Doc, ui: &mut Ui, op: &mut Op, title: &str, enabled: bool) {
        card(ui, |ui| {
            ui.add_enabled_ui(enabled, |ui| {
                let mut on = op.clearance_tool.is_some();
                if ui.checkbox(&mut on, title).changed() {
                    if on {
                        self.open_tool_list(doc, Some(1));
                    } else {
                        op.clearance_tool = None;
                    }
                }
                let Some(first) = op.clearance_tool.clone() else { return };
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(first.label()).strong());
                    if ui.small_button(crate::i18n::tr("Change...")).clicked() {
                        self.open_tool_list(doc, Some(1));
                    }
                });
                // Smaller ones after it, each only where the one before couldn't reach.
                let chain = op.clearing_chain();
                let mut gone = None;
                for (k, t) in op.more_clearance.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(tf!("then {}", t.label())).strong());
                        if crate::ui::icon_button_saying(
                            ui,
                            Icon::Trash,
                            crate::i18n::tr("Take this tool out"),
                            crate::i18n::tr("Take this tool out"),
                            true,
                            false,
                        )
                        .clicked()
                        {
                            gone = Some(k);
                        }
                    });
                    if !chain.iter().any(|c| c.same_cutter(t)) {
                        let wording = crate::i18n::tr(
                            "Not used: it has to be smaller than the one before and bigger \
                            than the toolpath's own tool.",
                        );
                        ui.label(RichText::new(wording).size(11.5).color(theme::WARNING));
                    }
                }
                if let Some(k) = gone {
                    op.more_clearance.remove(k);
                }
                let tooltip = crate::i18n::tr(
                    "Each smaller tool clears only where the one before it couldn't reach: \
                    corners and narrow parts. The toolpath's own tool comes last.",
                );
                if crate::ui::worded_button(ui, true, Icon::Tools, crate::i18n::tr("Add a smaller one...")).on_hover_text(tooltip).clicked()
                {
                    self.open_tool_list(doc, Some(2));
                }
            });
        });
    }

    pub(super) fn vcarve_cards(&mut self, doc: &Doc, ui: &mut Ui, op: &mut Op, unit: &str) {
        let flat = op.flat_depth > 0.0;
        self.clearance_card(doc, ui, op, crate::i18n::tr("A flat cutter clears the flat bottoms"), flat);
        if flat && op.clearance_tool.is_some() {
            card(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                crate::ui::icon_caps(ui, Icon::TpVCarve, crate::i18n::tr("Clearing the flats"));
                if let Some(k) = crate::ui::pictured_pills(
                    ui,
                    &[
                        (Some(crate::ui::Pic::ClearOffset), crate::i18n::tr("Offset")),
                        (Some(crate::ui::Pic::ClearRaster), crate::i18n::tr("Raster")),
                    ],
                    usize::from(op.raster),
                ) {
                    op.raster = k == 1;
                }
                if op.raster {
                    ui.horizontal(|ui| {
                        ui.label(crate::i18n::tr("Rows at"));
                        crate::ui::number(ui, &mut op.raster_angle, 44.0);
                        ui.label("°");
                    });
                }
                // Every clearing tool, largest to smallest, comes down this way.
                ui.checkbox(&mut op.ramp, crate::i18n::tr("Ramp down instead of plunging"));
                if op.ramp {
                    labelled(ui, crate::i18n::tr("over"), theme::LABEL_AUTO, &mut op.ramp_distance, theme::FIELD_OPTION, unit);
                }
            });
        }
        if flat && op.clearance_tool.is_none() && op.tool.angle < toolpath::FLAT_TOOL_ANGLE {
            card(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                crate::ui::icon_caps(ui, Icon::TpVCarve, crate::i18n::tr("Clearing the flats"));
                let tooltip = crate::i18n::tr(
                    "Usually only one ring a radius inside is cut. This clears the \
                    flat bottom too: a ring every stepover, until nothing is left. Burin's own extra.",
                );
                ui.checkbox(&mut op.clear_flat, crate::i18n::tr("Clear the whole flat with this end mill")).on_hover_text(tooltip);
            });
        }
    }
}

impl Machining {
    pub(super) fn pocket_cards(&mut self, doc: &Doc, ui: &mut Ui, op: &mut Op, unit: &str) {
        if self.show_advanced {
            self.tool_list.clearance_card(doc, ui, op, crate::i18n::tr("A bigger cutter clears first"), true);
        }
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            crate::ui::icon_caps(ui, Icon::TpPocket, crate::i18n::tr("Clearing"));
            clearing_way(ui, op);
            // Always drawn: what the rings or rows do with the stepover and the values below.
            pocket_diagram(ui, op, unit);
            if op.raster {
                framed_group(ui, |ui| raster_fields(ui, op, unit));
            }
            cut_direction(ui, op);
            if !op.raster && !op.adaptive {
                framed_group(ui, |ui| {
                    let tooltip = crate::i18n::tr(
                        "Brings the rings a little closer than the stepover, so that they are all the same distance apart and \
                        the last one falls on the middle of the pocket where it is widest. Burin's own extra.",
                    );
                    ui.checkbox(&mut op.even_rings, crate::i18n::tr("Space the passes evenly")).on_hover_text(tooltip);
                });
            }
            framed_group(ui, |ui| {
                allowance_box(ui, &mut op.allowance, &mut op.formulas.allowance, crate::ui::AllowanceOn::Pocket, unit);
            });
            framed_group(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.checkbox(&mut op.ramp, crate::i18n::tr("Ramp down instead of plunging"));
                if op.ramp {
                    labelled(ui, crate::i18n::tr("over"), theme::LABEL_AUTO, &mut op.ramp_distance, theme::FIELD_OPTION, unit);
                }
                ramp_straight_diagram(ui, op, unit);
            });
            framed_group(ui, |ui| {
                let tooltip = crate::i18n::tr(
                    "When the way to the next depth's start runs through what was just cleared, \
                    the tool goes across at that depth and down, instead of lifting: fewer lifts, a shorter time.",
                );
                ui.checkbox(&mut op.fewer_lifts, crate::i18n::tr("Stay down from one depth to the next")).on_hover_text(tooltip);
            });
        });
    }
}

/// How a pocket is cleared: in rings, in rows, or never biting more than the stepover.
fn clearing_way(ui: &mut Ui, op: &mut Op) {
    let way = if op.adaptive {
        2
    } else if op.raster {
        1
    } else {
        0
    };
    if let Some(k) = crate::ui::pictured_pills(
        ui,
        &[
            (Some(crate::ui::Pic::ClearOffset), crate::i18n::tr("Offset")),
            (Some(crate::ui::Pic::ClearRaster), crate::i18n::tr("Raster")),
            (Some(crate::ui::Pic::ClearAdaptive), crate::i18n::tr("Adaptive")),
        ],
        way,
    ) {
        op.raster = k == 1;
        op.adaptive = k == 2;
    }
    crate::ui::explain(
        ui,
        [crate::ui::Pic::ClearOffset, crate::ui::Pic::ClearRaster, crate::ui::Pic::ClearAdaptive][if op.adaptive {
            2
        } else if op.raster {
            1
        } else {
            0
        }],
        if op.adaptive {
            crate::i18n::tr("The cutter never bites more than its stepover: gentler on small cutters. Taken from other CAM programs.")
        } else if op.raster {
            crate::i18n::tr("Back and forth in straight rows.")
        } else {
            crate::i18n::tr("Rings that follow the shape, from the middle out.")
        },
    );
    if op.adaptive {
        // Where it matters most: a full-width cut in a hard material heats and breaks small cutters.
        ui.add(
            egui::Label::new(
                RichText::new(crate::i18n::tr(
                    "Suits metals and hard woods, deep pockets and small cutters: less heat, fewer broken tools.",
                ))
                .size(11.5)
                .color(theme::TEXT()),
            )
            .wrap(),
        );
    }
}

/// Which way round the cutter goes.
fn cut_direction(ui: &mut Ui, op: &mut Op) {
    crate::ui::icon_caps(ui, Icon::Rotate, crate::i18n::tr("Direction"));
    if let Some(k) = crate::ui::pictured_pills(
        ui,
        &[(Some(crate::ui::Pic::Climb), crate::i18n::tr("Climb")), (Some(crate::ui::Pic::Conventional), crate::i18n::tr("Conventional"))],
        if op.climb { 0 } else { 1 },
    ) {
        op.climb = k == 0;
    }
    crate::ui::explain_direction(ui, op.climb);
}

/// A pocket cleared in rows: their angle, and the pass round the wall.
fn raster_fields(ui: &mut Ui, op: &mut Op, unit: &str) {
    if op.raster {
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Rows at"));
            crate::ui::number(ui, &mut op.raster_angle, 44.0);
            ui.label("°");
        });
        ui.checkbox(&mut op.raster_second, crate::i18n::tr("Second raster at 90°"));
        ui.label(RichText::new(crate::i18n::tr("Round the wall")).size(12.0).color(theme::MUTED()));
        let pass = match op.profile_pass {
            ProfilePass::First => 0,
            ProfilePass::Last => 1,
            ProfilePass::None => 2,
        };
        if let Some(k) = crate::ui::pictured_pills(
            ui,
            &[
                (Some(crate::ui::Pic::WallFirst), crate::i18n::tr("before")),
                (Some(crate::ui::Pic::WallLast), crate::i18n::tr("after")),
                (Some(crate::ui::Pic::WallNever), crate::i18n::tr("never")),
            ],
            pass,
        ) {
            op.profile_pass = [ProfilePass::First, ProfilePass::Last, ProfilePass::None][k];
        }
        if op.profile_pass != ProfilePass::None {
            labelled(ui, crate::i18n::tr("Rows stop short by"), theme::LABEL_AUTO, &mut op.raster_allowance, theme::FIELD_OPTION, unit);
        }
    }
}
