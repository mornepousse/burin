//! The box maker's window: the sizes, the board, the fingers and the cutter, with the panels drawn as
//! they will be cut.

use super::box_form::BOLTS_MM;
use super::{make_box, BoxForm};
use crate::boxes::{Lid, Measured, Panel};
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::theme::{ACCENT, ERROR, MUTED};
use egui::{pos2, vec2, Align2, RichText, Sense, Stroke};

/// The height of the drawing of the panels, in points.
const PREVIEW_HEIGHT: f32 = 260.0;
/// How many dividers can be asked for each way, at the outside.
const DIVIDER_LIMIT: usize = 20;
/// How many fingers an edge can be asked to have, at the outside.
const FINGER_LIMIT: usize = 199;
/// The room between panels in the drawing, in points.
const PREVIEW_GAP: f32 = 8.0;

impl ShapeWindows {
    /// The Box Maker window, while open; whether it has just put a box on the sheet.
    pub(in crate::ui) fn box_maker_window(&mut self, ctx: &egui::Context, work: &mut Work) -> bool {
        let Some(mut f) = self.box_maker.take() else { return false };
        let unit = work.doc.job.unit();
        let mut open = true;
        let mut make = false;
        egui::Window::new(tr("Box Maker"))
            .id(egui::Id::unique("box-maker"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show_fitting(ctx, |ui| {
                box_sizes(ui, &mut f, unit);
                ui.add_space(6.0);
                board_and_cutter(ui, &mut f, unit);
                if !f.spec.mitred {
                    fingers(ui, &mut f, unit);
                    screws(ui, &mut f, unit);
                }
                handles(ui, &mut f, unit);
                if !f.spec.mitred {
                    dividers(ui, &mut f);
                }
                ui.add_space(6.0);
                make = preview_and_make(ui, &mut f);
            });
        let mut made = false;
        if make {
            match make_box(work, &f) {
                Ok(()) => made = true,
                Err(why) => f.problem = Some(why),
            }
        }
        if !made && open {
            self.box_maker = Some(f);
        }
        made
    }
}

/// The box's three sizes, whether they are inside or outside, and its top.
fn box_sizes(ui: &mut egui::Ui, f: &mut BoxForm, unit: &str) {
    ui.label(RichText::new(tr("Size of the box")).strong());
    let names = [tr("Width"), tr("Depth"), tr("Height")];
    ui.horizontal(|ui| {
        for (k, name) in names.iter().enumerate() {
            ui.label(*name);
            crate::ui::number(ui, &mut f.spec.size[k], 56.0);
        }
        ui.label(unit);
    });
    let measured = [tr("Outside sizes"), tr("Inside sizes")];
    let chosen = usize::from(f.spec.measured == Measured::Inside);
    if let Some(k) = crate::ui::pills(ui, &measured, chosen) {
        f.spec.measured = if k == 0 { Measured::Outside } else { Measured::Inside };
    }
    joints(ui, f);
    let lids = [
        (Lid::Closed, tr("Closed box")),
        (Lid::Open, tr("Open at the top")),
        (Lid::SetOn, tr("Lid set on top")),
        (Lid::SlipOn, tr("Lid that slips over")),
        (Lid::Sliding, tr("Sliding lid")),
    ];
    // A mitred box is open or has a lid set on it.
    let lids: Vec<(Lid, &str)> = lids.into_iter().filter(|(lid, _)| !f.spec.mitred || matches!(lid, Lid::Open | Lid::SetOn)).collect();
    if !lids.iter().any(|(lid, _)| *lid == f.spec.lid) {
        f.spec.lid = Lid::Open;
    }
    let names: Vec<&str> = lids.iter().map(|(_, name)| *name).collect();
    let chosen = lids.iter().position(|(lid, _)| *lid == f.spec.lid).unwrap_or(0);
    if let Some(k) = crate::ui::pills(ui, &names, chosen) {
        f.spec.lid = lids[k].0;
    }
    let about = match f.spec.lid {
        Lid::SetOn => Some(tr("A flat lid, with a plug glued under it that fits inside the box.")),
        Lid::SlipOn => Some(tr("A shallow box turned over, that fits over the top of the box.")),
        Lid::Sliding => Some(tr("A flat lid sliding in grooves in the back and the sides, over a lower front. The grooves are cut on the face up: cut those panels inside face up.")),
        Lid::Closed | Lid::Open => None,
    };
    if let Some(about) = about {
        ui.label(RichText::new(about).size(11.5).color(MUTED()));
    }
}

/// How the walls meet: fingers, or mitred with a V-bit.
fn joints(ui: &mut egui::Ui, f: &mut BoxForm) {
    let ways = [tr("Fingers"), tr("Mitred at 45°")];
    if let Some(k) = crate::ui::pills(ui, &ways, usize::from(f.spec.mitred)) {
        f.spec.mitred = k == 1;
    }
    if f.spec.mitred {
        let about = tr("Each wall's upright edges are cut at 45° with a 90° V-bit, and the bottom sits in a groove. Lay the walls face down edge to edge, tape across the joints, then glue and fold them up: the tape holds the corners while the glue sets.");
        ui.label(RichText::new(about).size(11.5).color(MUTED()));
    }
}

/// The board's thickness, the play, the cutter and the lid's sizes, and whether the inside corners are cleared.
fn board_and_cutter(ui: &mut egui::Ui, f: &mut BoxForm, unit: &str) {
    let lid = f.spec.lid;
    egui::Grid::new("box-board").num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
        let rows: [(&str, &mut f64, &str); 5] = [
            (tr("Board thickness"), &mut f.spec.thickness, tr("Measure the real board: it is rarely what it says.")),
            (tr("Joint play"), &mut f.spec.play, tr("Fingers this much narrower than their gaps, so the panels go together.")),
            (tr("Cutter diameter"), &mut f.spec.cutter, tr("Inside corners are cleared for it.")),
            (tr("Lid play"), &mut f.spec.lid_play, tr("Room left between the lid and the box, on each side.")),
            (tr("Lid height"), &mut f.spec.lid_height, tr("How far the lid comes down over the box, from outside.")),
        ];
        for (k, (name, value, tip)) in rows.into_iter().enumerate() {
            let shown = match k {
                3 => matches!(lid, Lid::SetOn | Lid::SlipOn),
                4 => lid == Lid::SlipOn,
                _ => true,
            };
            if !shown {
                continue;
            }
            ui.label(name).on_hover_text(tip);
            crate::ui::number(ui, value, 64.0);
            ui.label(unit);
            ui.end_row();
        }
    });
    ui.checkbox(&mut f.spec.reliefs, tr("Corner reliefs (dog-bones)")).on_hover_text(tr(
        "A round cutter can't cut a square inside corner: a dog-bone goes past it, so the finger that goes in fits to the end. Untick for a laser, or to square the corners by hand.",
    ));
}

/// How many fingers on the edges along each size of the box.
fn fingers(ui: &mut egui::Ui, f: &mut BoxForm, unit: &str) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Fingers")).strong())
            .on_hover_text(tr("How many fingers and gaps on each edge: an odd number, so both ends are alike."));
        if ui.small_button(tr("Suggest")).on_hover_text(tr("Fingers about three boards wide.")).clicked() {
            f.spec.fingers = BoxForm::fingers_wanted(&f.spec);
        }
    });
    ui.horizontal(|ui| {
        let mut on = f.spec.tenons.is_some();
        ui.checkbox(&mut on, tr("Through tenons at the bottom and top")).on_hover_text(tr(
            "The walls stand on the bottom with tenons through mortises in it, and the bottom reaches past them all round; the same under a closed top.",
        ));
        if on {
            ui.label(tr("Reaching past"));
            crate::ui::number(ui, &mut f.overhang, 56.0);
            ui.label(unit);
        }
        f.spec.tenons = on.then_some(f.overhang);
    });
    ui.horizontal(|ui| {
        let ways = [tr("Along the width"), tr("the depth"), tr("the height")];
        for (k, way) in ways.iter().enumerate() {
            ui.label(*way);
            let before = f.spec.fingers[k];
            ui.add(egui::DragValue::new(&mut f.spec.fingers[k]).range(3..=FINGER_LIMIT).speed(0.1));
            f.spec.fingers[k] = odd_from(before, f.spec.fingers[k]);
        }
    });
}

/// The count `now`, made odd the way it was going from `before`: down to the odd below, up to the one above.
fn odd_from(before: usize, now: usize) -> usize {
    match now % 2 {
        1 => now,
        _ if now < before => now.saturating_sub(1).max(3),
        _ => now + 1,
    }
}

/// Screw holes in the fingers, and how wide.
fn screws(ui: &mut egui::Ui, f: &mut BoxForm, unit: &str) {
    ui.horizontal(|ui| {
        let mut on = f.spec.screws.is_some();
        ui.checkbox(&mut on, tr("Screw holes"))
            .on_hover_text(tr("A hole in the middle of every finger, through it into the end of the panel it meets."));
        if on {
            ui.label(tr("Diameter"));
            crate::ui::number(ui, &mut f.screw, 56.0);
            ui.label(unit);
        }
        f.spec.screws = on.then_some(f.screw);
    });
    if f.spec.screws.is_none() {
        return;
    }
    bolts(ui, f, unit);
    if f.spec.screws.is_some_and(|d| d <= f.spec.cutter) {
        ui.label(RichText::new(tr("Narrower than the cutter: they go on a layer of their own, to drill.")).size(11.5).color(MUTED()));
    }
}

/// Wood screws, or bolts of a metric size with their nut held in a T-shaped slot, and how long.
fn bolts(ui: &mut egui::Ui, f: &mut BoxForm, unit: &str) {
    let per_mm = if unit == "mm" { 1.0 } else { 1.0 / 25.4 };
    let mut names = vec![tr("Wood screws")];
    names.extend(BOLTS_MM.iter().map(|(name, ..)| *name));
    // The size whose nut is the one chosen, if any.
    let chosen = f.spec.nuts.and_then(|n| BOLTS_MM.iter().position(|b| (b.2 * per_mm - n.width).abs() < 1e-6)).map_or(0, |k| k + 1);
    if let Some(k) = crate::ui::pills(ui, &names, chosen) {
        match k {
            0 => f.spec.nuts = None,
            _ => f.take_bolts(k - 1, per_mm),
        }
    }
    if let Some(nut) = &mut f.spec.nuts {
        ui.horizontal(|ui| {
            ui.label(tr("Bolt length"))
                .on_hover_text(tr("Under its head. Its nut sits in a T-shaped slot cut into the panel it goes into."));
            crate::ui::number(ui, &mut f.bolt_length, 56.0);
            ui.label(unit);
        });
        nut.length = f.bolt_length;
    }
}

/// Hand holes in the left and right panels, and how big.
fn handles(ui: &mut egui::Ui, f: &mut BoxForm, unit: &str) {
    ui.horizontal(|ui| {
        let mut on = f.spec.handles.is_some();
        ui.checkbox(&mut on, tr("Handles"))
            .on_hover_text(tr("A hand hole, rounded at its ends, near the top of the left and right panels."));
        if on {
            ui.label(tr("Width"));
            crate::ui::number(ui, &mut f.handle[0], 56.0);
            ui.label(tr("Height"));
            crate::ui::number(ui, &mut f.handle[1], 56.0);
            ui.label(unit);
        }
        f.spec.handles = on.then_some(f.handle);
    });
}

/// How many dividers stand inside, each way.
fn dividers(ui: &mut egui::Ui, f: &mut BoxForm) {
    ui.add_space(4.0);
    ui.label(RichText::new(tr("Dividers")).strong())
        .on_hover_text(tr("Held by tabs through slots in the bottom and the walls; where two cross, each is cut halfway."));
    ui.horizontal(|ui| {
        let ways = [tr("Front to back"), tr("Side to side")];
        for (k, way) in ways.iter().enumerate() {
            ui.label(*way);
            ui.add(egui::DragValue::new(&mut f.spec.dividers[k]).range(0..=DIVIDER_LIMIT));
        }
    });
}

/// The panels drawn as they come out, what is wrong if anything, and the button that makes them.
fn preview_and_make(ui: &mut egui::Ui, f: &mut BoxForm) -> bool {
    match f.spec.panels() {
        Ok(panels) => draw_panels(ui, &panels),
        Err(problem) => {
            ui.label(RichText::new(super::said(problem)).color(ERROR));
        }
    }
    if let Some(why) = &f.problem {
        ui.label(RichText::new(why).color(ERROR));
    }
    ui.label(RichText::new(tr("Each panel is a shape of its own. The outlines, the holes, the grooves, the mitre lines and the names each go on a layer of their own, to make their toolpaths from.")).size(11.5).color(MUTED()));
    ui.checkbox(&mut f.labels, tr("Write each panel's name on it, to engrave"));
    ui.add_space(4.0);
    ui.button(tr("Make the box")).clicked()
}

/// The panels in two rows, scaled to the window.
fn draw_panels(ui: &mut egui::Ui, panels: &[Panel]) {
    let rows: Vec<&[Panel]> = panels.chunks(panels.len().div_ceil(2).max(1)).collect();
    let row_width = |row: &[Panel]| row.iter().map(|p| p.size()[0]).sum::<f64>();
    let row_height = |row: &[Panel]| row.iter().map(|p| p.size()[1]).fold(0.0, f64::max);
    let widest = rows.iter().map(|r| row_width(r)).fold(0.0, f64::max);
    let tall: f64 = rows.iter().map(|r| row_height(r)).sum();
    if widest <= 0.0 || tall <= 0.0 {
        return;
    }
    let width = ui.available_width().max(200.0);
    let most = rows.iter().map(|r| r.len()).max().unwrap_or(1) as f32;
    let room = [width - PREVIEW_GAP * (most + 1.0), PREVIEW_HEIGHT - PREVIEW_GAP * (rows.len() as f32 + 1.0)];
    let scale = (room[0] as f64 / widest).min(room[1] as f64 / tall);
    let used = (tall * scale) as f32 + PREVIEW_GAP * (rows.len() as f32 + 1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, used), Sense::hover());
    let stroke = Stroke::new(1.2, ACCENT);
    let mut top = rect.top() + PREVIEW_GAP;
    for row in rows {
        let h_row = (row_height(row) * scale) as f32;
        let mut x = rect.center().x - ((row_width(row) * scale) as f32 + PREVIEW_GAP * (row.len() as f32 - 1.0)) / 2.0;
        for panel in row {
            let [w, h] = panel.size();
            let bottom = top + h_row / 2.0 + (h * scale / 2.0) as f32;
            let on_screen = |pts: &[crate::geom::P]| -> Vec<egui::Pos2> {
                pts.iter().map(|p| pos2(x + (p[0] * scale) as f32, bottom - (p[1] * scale) as f32)).collect()
            };
            // The outline, then the slots through it, then the screw holes.
            for line in std::iter::once(panel.outline()).chain(panel.holes().iter().map(Vec::as_slice)) {
                ui.painter().add(egui::Shape::closed_line(on_screen(line), stroke));
            }
            for [lo, hi] in panel.grooves() {
                let corners = [*lo, [hi[0], lo[1]], *hi, [lo[0], hi[1]]];
                ui.painter().add(egui::Shape::closed_line(on_screen(&corners), Stroke::new(1.0, MUTED())));
            }
            for line in panel.chamfers() {
                ui.painter().add(egui::Shape::dashed_line(&on_screen(line), Stroke::new(1.0, MUTED()), 3.0, 2.0));
            }
            for s in panel.screws() {
                ui.painter().circle_filled(on_screen(&[*s])[0], 1.5, ACCENT);
            }
            x += (w * scale) as f32 + PREVIEW_GAP;
        }
        top += h_row + PREVIEW_GAP;
    }
}
