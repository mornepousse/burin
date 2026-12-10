//! The cards of the profile toolpath form: sides, tabs, ramps, leads, order, start and corners.

use crate::cam::toolpath::{self, Order, Side};
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::theme::{ACCENT, INPUT, LINE, MUTED};
use crate::ui::*;
use egui::{pos2, vec2, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

impl App {
    pub(crate) fn profile_cards(&mut self, ui: &mut Ui, op: &mut crate::cam::toolpath::Op, unit: &str, tab: &mut usize) {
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
    fn tab_fields(&mut self, ui: &mut Ui, op: &mut crate::cam::toolpath::Op, unit: &str) {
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
    fn place_tabs_row(&mut self, ui: &mut Ui, op: &mut crate::cam::toolpath::Op) {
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
                    op.tab_spots = crate::cam::toolpath::spread_tabs(&op.paths, op.tab_count);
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
}

/// The side the tool runs on and its direction, then what to leave on the wall.
fn profile_side_card(ui: &mut Ui, op: &mut crate::cam::toolpath::Op, unit: &str) {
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
fn finishing_pass_fields(ui: &mut Ui, op: &mut crate::cam::toolpath::Op, unit: &str) {
    ui.checkbox(&mut op.last_pass, crate::i18n::tr("Finishing pass"));
    if op.last_pass {
        labelled(ui, crate::i18n::tr("It takes off"), 0.0, &mut op.last_allowance, 50.0, unit);
        ui.checkbox(&mut op.last_reverse, crate::i18n::tr("The other way round"));
    }
}

/// Open lines: how a line that doesn't close is gone over.
fn open_lines_card(ui: &mut Ui, op: &mut crate::cam::toolpath::Op) {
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
fn profile_section(ui: &mut Ui, op: &mut crate::cam::toolpath::Op, unit: &str, section: usize) {
    match section {
        0 => ramp_section(ui, op, unit),
        1 => lead_section(ui, op, unit),
        2 => order_section(ui, op),
        3 => start_section(ui, op),
        _ => corners_section(ui, op),
    }
}

/// Ramping down into the wood instead of plunging.
fn ramp_section(ui: &mut Ui, op: &mut crate::cam::toolpath::Op, unit: &str) {
    ui.spacing_mut().item_spacing.y = 2.0;
    use crate::cam::toolpath::RampKind;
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
fn lead_section(ui: &mut Ui, op: &mut crate::cam::toolpath::Op, unit: &str) {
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
fn order_section(ui: &mut Ui, op: &mut crate::cam::toolpath::Op) {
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
fn start_section(ui: &mut Ui, op: &mut crate::cam::toolpath::Op) {
    use crate::cam::toolpath::StartAt;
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
fn corners_section(ui: &mut Ui, op: &mut crate::cam::toolpath::Op) {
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
