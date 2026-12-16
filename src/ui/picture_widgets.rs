//! Widgets built on the illustration pictures: picture buttons, explanations, pills and the shape preview.

use crate::geom;
use crate::project::DrawForm;
use crate::ui::theme::{self, ACCENT, CARD, INPUT, LINE, MUTED, TEXT};
use crate::ui::*;
use egui::{pos2, vec2, Align2, FontId, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui};

/// The size of the words on a pill.
const PILL_TEXT_SIZE: f32 = 12.0;

/// A small button with a picture of what it does before its words.
pub(super) fn pic_button(ui: &mut Ui, pic: Pic, label: &str) -> egui::Response {
    let galley = button_words(ui, label, 36.0, TEXT());
    let size = vec2(16.0 + 14.0 + galley.size().x + 6.0, (galley.size().y + 6.0).max(24.0));
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if resp.hovered() { theme::BUTTON_HOVER() } else { theme::BUTTON() };
    ui.painter().rect_filled(r, 6.0, fill);
    draw_pic(
        ui.painter(),
        Rect::from_min_size(pos2(r.left() + 5.0, r.center().y - 8.0), vec2(16.0, 16.0)),
        pic,
        if resp.hovered() { ACCENT } else { TEXT() },
    );
    ui.painter().galley(pos2(r.min.x + 25.0, r.center().y - galley.size().y / 2.0), galley, TEXT());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    resp
}

/// Which way round the cutter goes, as the two pictured pills of the profile's form, with what the
/// chosen one means under them. Says whether it was changed.
pub(super) fn direction_pills(ui: &mut Ui, climb: &mut bool) -> bool {
    let choices = [(Some(Pic::Climb), crate::i18n::tr("Climb")), (Some(Pic::Conventional), crate::i18n::tr("Conventional"))];
    let picked = pictured_pills(ui, &choices, if *climb { 0 } else { 1 });
    if let Some(k) = picked {
        *climb = k == 0;
    }
    explain_direction(ui, *climb);
    picked.is_some()
}

/// What climb and conventional cutting mean, with their pictures.
pub(super) fn explain_direction(ui: &mut Ui, climb: bool) {
    let suits = if climb {
        explain(ui, Pic::Climb, crate::i18n::tr("Climb: the cutter rolls along the wall. A cleaner edge, for a stiff machine."));
        crate::i18n::tr("Suits wood, plywood, MDF and plastics, on a stiff machine: a clean edge, less tearing.")
    } else {
        explain(ui, Pic::Conventional, crate::i18n::tr("Conventional: the cutter bites against its way. Gentler on a light machine."));
        crate::i18n::tr("Suits aluminium and other metals, hard materials, and machines with play in their screws.")
    };
    // The materials each way is for.
    ui.add(egui::Label::new(RichText::new(suits).size(11.5).color(TEXT())).wrap());
}

/// The chosen option drawn large, with a sentence on what it does: so a choice can be understood
/// without knowing the word for it.
pub(super) fn explain(ui: &mut Ui, pic: Pic, text: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(46.0, 46.0), Sense::hover());
        ui.painter().rect_filled(r, 8.0, CARD());
        draw_pic(ui.painter(), r.shrink(7.0), pic, ACCENT);
        ui.add(egui::Label::new(RichText::new(text).size(11.5).color(MUTED())).wrap());
    });
}

/// A row of joined pill buttons, one chosen; returns the one clicked, if any. When they don't
/// fit across, they go on as many rows as they need.
pub(super) fn pills(ui: &mut Ui, options: &[&str], chosen: usize) -> Option<usize> {
    let plain: Vec<(Option<Pic>, &str)> = options.iter().map(|o| (None, *o)).collect();
    pictured_pills(ui, &plain, chosen)
}

/// How wide a row of plain pills is, all on one line.
pub(super) fn pills_width(ui: &Ui, options: &[&str]) -> f32 {
    let plain: Vec<(Option<Pic>, &str)> = options.iter().map(|o| (None, *o)).collect();
    pill_widths(ui, &plain).iter().sum()
}

/// The width of each pill: its words, its picture if it has one, and room round them.
fn pill_widths(ui: &Ui, options: &[(Option<Pic>, &str)]) -> Vec<f32> {
    let font = FontId::proportional(PILL_TEXT_SIZE);
    options
        .iter()
        .map(|(pic, o)| {
            ui.painter().layout_no_wrap(o.to_string(), font.clone(), TEXT()).size().x + 20.0 + if pic.is_some() { 20.0 } else { 0.0 }
        })
        .collect()
}

/// Pills that each show a small picture of what they do before their words.
pub(super) fn pictured_pills(ui: &mut Ui, options: &[(Option<Pic>, &str)], chosen: usize) -> Option<usize> {
    let font = FontId::proportional(PILL_TEXT_SIZE);
    let widths = pill_widths(ui, options);
    let tall = if options.iter().any(|(p, _)| p.is_some()) { 26.0 } else { 22.0 };
    let room = ui.available_width().max(60.0);
    let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
    let mut used = 0.0;
    for (k, w) in widths.iter().enumerate() {
        if used + w > room && rows.last().is_some_and(|r| !r.is_empty()) {
            rows.push(Vec::new());
            used = 0.0;
        }
        // `rows` starts with one row and only grows.
        if let Some(row) = rows.last_mut() {
            row.push(k);
        }
        used += w;
    }
    let mut clicked = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        for row in &rows {
            let total: f32 = row.iter().map(|k| widths[*k]).sum();
            let (whole, _) = ui.allocate_exact_size(vec2(total, tall), Sense::hover());
            ui.painter().rect(whole, tall / 2.0, INPUT(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
            let mut x = whole.left();
            for &k in row {
                let ((pic, o), w) = (options[k], widths[k]);
                let r = Rect::from_min_size(pos2(x, whole.top()), vec2(w, whole.height()));
                let resp = ui.interact(r, ui.scope_id().with(("pill", o)), Sense::click());
                if k == chosen {
                    ui.painter().rect(r.shrink(2.0), tall / 2.0 - 2.0, theme::ACCENT_SOFT(), Stroke::new(1.0, ACCENT), StrokeKind::Inside);
                } else if resp.hovered() {
                    ui.painter().rect_filled(r.shrink(2.0), tall / 2.0 - 2.0, theme::BUTTON());
                }
                let colour = if k == chosen { TEXT() } else { MUTED() };
                let text_left = if let Some(pic) = pic {
                    let square = Rect::from_min_size(pos2(r.left() + 9.0, r.center().y - 8.0), vec2(16.0, 16.0));
                    draw_pic(ui.painter(), square, pic, if k == chosen { ACCENT } else { MUTED() });
                    r.left() + 29.0
                } else {
                    r.left() + 10.0
                };
                ui.painter().text(pos2(text_left, r.center().y), Align2::LEFT_CENTER, o, font.clone(), colour);
                label_widget(&resp, o);
                if resp.clicked() {
                    clicked = Some(k);
                }
                x += w;
            }
        }
    });
    clicked
}

/// The shape the form will make, drawn small from its numbers as they're typed.
pub(super) fn shape_preview(ui: &mut Ui, f: &DrawForm) {
    let w = ui.available_width();
    let (area, _) = ui.allocate_exact_size(vec2(w, 84.0), Sense::hover());
    let p = ui.painter_at(area);
    p.rect_filled(area, 8.0, CARD());
    let Some(prim) = f.prim() else { return };
    let paths = prim.paths();
    let Some((lo, hi)) = geom::bbox(&paths) else { return };
    let size = [(hi[0] - lo[0]).max(geom::SAME), (hi[1] - lo[1]).max(geom::SAME)];
    let room = area.shrink(12.0);
    let k = (room.width() as f64 / size[0]).min(room.height() as f64 / size[1]);
    let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let at = |q: [f64; 2]| pos2(room.center().x + ((q[0] - mid[0]) * k) as f32, room.center().y - ((q[1] - mid[1]) * k) as f32);
    for path in &paths {
        let mut pts: Vec<egui::Pos2> = path.pts.iter().map(|q| at(*q)).collect();
        if path.closed {
            if let Some(first) = pts.first().copied() {
                pts.push(first);
            }
        }
        p.add(Shape::line(pts, Stroke::new(1.6, ACCENT)));
    }
}
