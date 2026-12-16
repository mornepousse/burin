//! The cards of the profile toolpath form: sides, tabs, ramps, leads, order, start and corners.

use crate::cam::toolpath::{self, Order, RampKind, Side, StartAt};
use crate::i18n::tr;
use crate::ui::app::{Machining, ToolpathListState, Work};
use crate::ui::icons::Icon;
use crate::ui::theme::{ACCENT, INPUT, LINE, MUTED};
use crate::ui::toolpaths::allowance::allowance_box;
use crate::ui::toolpaths::profile_diagrams::{lead_diagram, ramp_diagram};
use crate::ui::*;
use egui::{pos2, vec2, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

impl Machining {
    pub(super) fn profile_cards(&mut self, work: &Work, ui: &mut Ui, op: &mut toolpath::Op, unit: &str, tab: &mut usize) {
        // Burin's own layout: pills for the side and the direction, then what to leave on the wall.
        profile_side_card(ui, op, unit);
        if !self.show_advanced {
            return;
        }
        // Each choice in its own framed group, so they stand apart from one another.
        ui.add_space(4.0);
        group(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            finishing_pass_fields(ui, op, unit);
        });
        group(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            self.tp_list.tab_fields(ui, op, unit);
        });
        // Open lines: how a line that doesn't close is gone over.
        let has_open = op.paths.iter().any(|p| !p.closed)
            || work.selection.shapes.iter().any(|id| work.doc.vectors.iter().any(|v| v.id() == *id && v.paths.iter().any(|p| !p.closed)));
        if has_open {
            open_lines_card(ui, op);
        }
        // The rarer choices, one section open at a time.
        for (i, name) in [tr("Ramps"), tr("Leads"), tr("Order"), tr("Start point"), tr("Corners")].into_iter().enumerate() {
            let shown = group(ui, |ui| {
                egui::CollapsingHeader::new(RichText::new(name).strong())
                    .id_salt(("op-section", i))
                    .open(Some(*tab == i))
                    .show(ui, |ui| profile_section(ui, op, unit, i))
            });
            if shown.header_response.clicked() {
                *tab = if *tab == i { 99 } else { i };
            }
        }
    }
}

impl ToolpathListState {
    /// The tabs that hold the part: whether to leave them, how big, and where: spread by Burin
    /// or placed by hand on the drawing. The form's tabs show on the drawing either way.
    fn tab_fields(&mut self, ui: &mut Ui, op: &mut toolpath::Op, unit: &str) {
        // Ticked, the tabs start as none placed by hand: Burin puts none by itself.
        if ui.checkbox(&mut op.tabs, tr("Tabs to hold the part")).changed() && op.tabs {
            op.tab_spots.clear();
            op.tabs_by_hand = true;
            self.placing_tabs = true;
        }
        if !op.tabs {
            self.placing_tabs = false;
            return;
        }
        // One a line: side by side they're wider than the panel in French.
        labelled(ui, tr("Length"), 96.0, &mut op.tab_length, 50.0, unit);
        labelled(ui, tr("Thickness"), 96.0, &mut op.tab_thickness, 50.0, unit);
        let by_hand = op.placed_tabs();
        let choices = [(Some(Pic::Icon(Icon::BlockCopy)), tr("Spread by Burin")), (Some(Pic::Icon(Icon::Pencil)), tr("Placed by hand"))];
        match pictured_pills(ui, &choices, usize::from(by_hand)) {
            // Starting from where Burin had them, so nothing jumps.
            Some(1) if !by_hand => {
                op.tab_spots = toolpath::tabs_to_show(op);
                op.tabs_by_hand = true;
                self.placing_tabs = true;
            }
            Some(0) if by_hand => {
                op.tab_spots.clear();
                op.tabs_by_hand = false;
                self.placing_tabs = false;
            }
            _ => {}
        }
        if !op.placed_tabs() {
            ui.horizontal(|ui| {
                ui.label(tr("Tabs per shape"));
                count_box(ui, &mut op.tab_count, 44.0);
            });
            ui.checkbox(&mut op.tabs_off_corners, tr("Keep them off corners and curves")).on_hover_text(tr(
                "Each tab moves to the nearest straight side, clear of its corners: it holds better and cleans off more easily.",
            ));
        } else {
            self.hand_tabs(ui, op);
        }
    }

    /// Tabs placed by hand: how many, the switch that lets clicks on the drawing place them (lit
    /// while on), and what each click does.
    fn hand_tabs(&mut self, ui: &mut Ui, op: &toolpath::Op) {
        ui.label(
            RichText::new(tn!(op.tab_spots.len(), "{} tab on the shapes", "{} tabs on the shapes", op.tab_spots.len()))
                .size(11.5)
                .color(MUTED()),
        );
        // The mode said in words: on, an orange box saying clicks on the drawing place tabs, with
        // the button that ends it; off, the button that starts it.
        if self.placing_tabs {
            egui::Frame::new().fill(ACCENT.gamma_multiply(0.18)).stroke(Stroke::new(1.5, ACCENT)).corner_radius(6.0).inner_margin(6).show(
                ui,
                |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(tr("Placing tabs on the drawing")).strong().color(ACCENT));
                    if ui.button(tr("Done placing tabs")).clicked() {
                        self.placing_tabs = false;
                    }
                },
            );
        } else if ui.button(tr("Place tabs on the drawing")).clicked() {
            self.placing_tabs = true;
        }
        if self.placing_tabs {
            for line in
                [tr("Click on a shape: adds a tab there"), tr("Click on a tab: takes it off"), tr("Drag a tab: slides it along its shape")]
            {
                ui.label(RichText::new(format!("• {line}")).size(11.5).color(MUTED()));
            }
        }
    }
}

impl View3d {
    pub(crate) fn quality_list(&mut self, ui: &mut Ui) {
        for q in Quality3d::ALL {
            if ui.selectable_label(self.surface.quality == q, tr(q.name())).on_hover_text(q.hint()).clicked() {
                self.set_quality(q);
                ui.close();
            }
        }
    }
}

/// The side the tool runs on and its direction, then what to leave on the wall.
fn profile_side_card(ui: &mut Ui, op: &mut toolpath::Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        icon_caps(ui, Icon::TpProfile, crate::i18n::tr_in("what the tool does", "Cut"));
        let side = match op.side {
            Side::Outside => 0,
            Side::Inside => 1,
            Side::On => 2,
        };
        if let Some(k) = pictured_pills(
            ui,
            &[(Some(Pic::SideOutside), tr("Outside")), (Some(Pic::SideInside), tr("Inside")), (Some(Pic::SideOn), tr("On the line"))],
            side,
        ) {
            op.side = [Side::Outside, Side::Inside, Side::On][k];
        }
        explain(
            ui,
            [Pic::SideOutside, Pic::SideInside, Pic::SideOn][side.min(2)],
            match op.side {
                Side::Outside => tr("The tool runs outside the line: the part keeps its size."),
                Side::Inside => tr("The tool runs inside the line: the hole keeps its size."),
                Side::On => tr("The middle of the tool follows the line."),
            },
        );
        icon_caps(ui, Icon::Rotate, tr("Direction"));
        direction_pills(ui, &mut op.climb);
        let on = match op.side {
            Side::Outside => AllowanceOn::Part,
            Side::Inside => AllowanceOn::Hole,
            Side::On => AllowanceOn::Line,
        };
        allowance_box(ui, &mut op.allowance, &mut op.formulas.allowance, on, unit);
    });
}

/// The finishing pass: a last cut that takes off a little more.
fn finishing_pass_fields(ui: &mut Ui, op: &mut toolpath::Op, unit: &str) {
    ui.checkbox(&mut op.last_pass, tr("Finishing pass"));
    if op.last_pass {
        labelled(ui, tr("It takes off"), 0.0, &mut op.last_allowance, 50.0, unit);
        ui.checkbox(&mut op.last_reverse, tr("The other way round"));
    }
}

/// Open lines: how a line that doesn't close is gone over.
fn open_lines_card(ui: &mut Ui, op: &mut toolpath::Op) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        icon_caps(ui, Icon::Lines, tr("Open lines"));
        ui.checkbox(&mut op.zigzag_open, tr("There and back, without lifting"));
        if op.zigzag_open {
            explain(
                ui,
                Pic::OpenThereAndBack,
                tr("Each pass goes back along the line from where the last one ended, instead of lifting to start again."),
            );
        }
        ui.checkbox(&mut op.open_either_way, tr("From whichever end is nearer"));
        if op.open_either_way {
            explain(
                ui,
                Pic::OpenEitherWay,
                tr("A line is started from its end nearer the tool: less travel between lines. Burin's own extra."),
            );
        }
    });
}

/// One of the rarer sections of a profile's form.
fn profile_section(ui: &mut Ui, op: &mut toolpath::Op, unit: &str, section: usize) {
    match section {
        0 => ramp_section(ui, op, unit),
        1 => lead_section(ui, op, unit),
        2 => order_section(ui, op),
        3 => start_section(ui, op),
        _ => corners_section(ui, op),
    }
}

/// Ramping down into the wood instead of plunging.
fn ramp_section(ui: &mut Ui, op: &mut toolpath::Op, unit: &str) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.checkbox(&mut op.ramp, tr("Ramp down instead of plunging"));
    if !op.ramp {
        ramp_diagram(ui, op, unit);
    }
    if op.ramp {
        let kinds = [RampKind::Smooth, RampKind::ZigZag, RampKind::Spiral];
        if let Some(k) = pictured_pills(
            ui,
            &[(Some(Pic::RampSmooth), tr("Smooth")), (Some(Pic::RampZigZag), tr("Zig Zag")), (Some(Pic::RampSpiral), tr("Spiral"))],
            kinds.iter().position(|k| *k == op.ramp_kind).unwrap_or(0),
        ) {
            op.ramp_kind = kinds[k];
        }
        let says = match op.ramp_kind {
            RampKind::Smooth => tr("Goes down along the cut in one slope."),
            RampKind::ZigZag => tr("Goes down back and forth over a short stretch."),
            RampKind::Spiral => tr("Goes down little by little all the way round."),
        };
        ramp_diagram(ui, op, unit);
        ui.label(RichText::new(says).size(11.5).color(MUTED()));
        if op.ramp_kind == RampKind::Spiral {
            ui.label(RichText::new(tr("Slopes all the way around each closed shape.")).size(11.5).color(MUTED()));
        } else {
            ui.add_enabled_ui(op.lead, |ui| {
                ui.checkbox(&mut op.ramp_on_lead, tr("Ramp on Lead In"));
            });
            ui.add_enabled_ui(!(op.lead && op.ramp_on_lead), |ui| {
                if let Some(k) = pictured_pills(
                    ui,
                    &[(Some(Pic::RampDistance), tr("Distance")), (Some(Pic::RampAngle), tr("Angle"))],
                    usize::from(op.ramp_by_angle),
                ) {
                    op.ramp_by_angle = k == 1;
                }
                if op.ramp_by_angle {
                    labelled(ui, tr("Angle"), 96.0, &mut op.ramp_angle, 50.0, tr("degrees"));
                    labelled(ui, tr("Longest"), 96.0, &mut op.ramp_angle_limit, 50.0, unit);
                } else {
                    labelled(ui, tr("Distance"), 96.0, &mut op.ramp_distance, 50.0, unit);
                }
            });
        }
    }
}

/// Coming in from the side, and leaving the same way.
fn lead_section(ui: &mut Ui, op: &mut toolpath::Op, unit: &str) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.checkbox(&mut op.lead, tr("Come in from the side"));
    if !op.lead {
        lead_diagram(ui, op, unit);
    }
    if op.lead {
        if let Some(k) = pictured_pills(
            ui,
            &[(Some(Pic::LeadStraight), tr("Straight")), (Some(Pic::LeadCircular), tr("Circular"))],
            usize::from(op.lead_circular),
        ) {
            op.lead_circular = k == 1;
        }
        let says = if op.lead_circular {
            tr("Curves into the cut: no mark where it starts.")
        } else {
            tr("Comes in on a straight line from the waste side.")
        };
        lead_diagram(ui, op, unit);
        ui.label(RichText::new(says).size(11.5).color(MUTED()));
        if op.lead_circular {
            labelled(ui, tr("Radius"), 96.0, &mut op.lead_radius, 50.0, unit);
            // How far it reaches: its length, or how far round it turns on the edge.
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::RampDistance), tr("Length")), (Some(Pic::RampAngle), tr("Turn"))],
                usize::from(op.lead_by_angle),
            ) {
                op.lead_by_angle = k == 1;
            }
            if op.lead_by_angle {
                labelled(ui, tr("Turn"), 96.0, &mut op.lead_sweep, 50.0, tr("degrees"));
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
                labelled(ui, tr("Lead"), 96.0, &mut op.lead_distance, 50.0, unit);
            }
        } else {
            labelled(ui, tr("Angle"), 96.0, &mut op.lead_angle, 50.0, tr("degrees"));
            labelled(ui, tr("Lead"), 96.0, &mut op.lead_distance, 50.0, unit);
        }
        ui.checkbox(&mut op.lead_out, tr("Leave the same way"));
        labelled(ui, tr("Overcut"), 96.0, &mut op.overcut, 50.0, unit);
    }
}

/// The orders to try the shapes in.
fn order_section(ui: &mut Ui, op: &mut toolpath::Op) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(
        RichText::new(tr("Select one or more ways to try. With several, the one with the shortest travel between shapes is used."))
            .size(11.5)
            .color(MUTED()),
    );
    let mut c = op.order_choices.unwrap_or_default();
    ui.checkbox(&mut c.selection, tr("Vector Selection Order"));
    ui.checkbox(&mut c.left_to_right, tr("Left to Right"));
    ui.checkbox(&mut c.bottom_to_top, tr("Bottom to Top"));
    ui.checkbox(&mut c.grid, tr("Grid"));
    ui.checkbox(&mut c.shortest, tr("Shortest Path"));
    op.order_choices = Some(c);
    // Keeping the order of clicks needs the shapes gathered that way.
    op.order = if c.selection { Order::AsDrawn } else { Order::Nearest };
    super::profile_diagrams::order_diagram(ui, op);
}

/// Where each shape starts.
fn start_section(ui: &mut Ui, op: &mut toolpath::Op) {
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
            0 => tr("Each shape starts where it was drawn from."),
            1 => tr("Each shape starts at its point nearest the tool."),
            _ => tr("Each shape starts nearest the point picked below."),
        },
    );
    match pictured_pills(
        ui,
        &[(Some(Pic::StartDrawn), tr("As drawn")), (Some(Pic::StartNearest), tr("Nearest")), (Some(Pic::StartPoint), tr("Near a point"))],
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
    super::profile_diagrams::start_diagram(ui, op);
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
fn corners_section(ui: &mut Ui, op: &mut toolpath::Op) {
    ui.spacing_mut().item_spacing.y = 3.0;
    ui.add_enabled_ui(op.side == Side::Outside, |ui| {
        ui.checkbox(&mut op.sharp_corners, tr("Sharp external corners"));
    });
    super::profile_diagrams::corners_diagram(ui, op);
    if op.side != Side::Outside {
        ui.label(RichText::new(tr("Only for cuts on the outside of a shape.")).size(11.5).color(MUTED()));
    } else {
        ui.label(
            RichText::new(tr(
                "The tool goes all the way into each outside corner, instead of rounding it. Shapes inside each other stay rounded.",
            ))
            .size(11.5)
            .color(MUTED()),
        );
    }
}

/// A framed group of the profile form: a fine border, rounded, with room around it, so each
/// choice reads apart from the next.
fn group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let out = egui::Frame::new()
        .stroke(Stroke::new(1.0, LINE()))
        .corner_radius(6.0)
        .inner_margin(egui::Margin { left: 4, right: 4, top: 2, bottom: 2 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
    ui.add_space(3.0);
    out.inner
}
