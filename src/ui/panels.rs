//! The left panel's tabs and forms, and the right panel's toolpath forms and tool list: the small widgets they share, and the
//! re-exports of what moved to the files next to it.

use crate::ui::app::*;
use crate::ui::label_widget;
use crate::ui::theme;
use egui::{vec2, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

pub(super) use crate::ui::drawing::xform_copies::grid_spacing_fields;
pub(super) use crate::ui::toolpaths::op_cards::op_icon;
#[cfg(test)]
pub(super) use crate::ui::toolpaths::op_cards::{vcarve_can_use, vcarve_clearing_can_use};
#[cfg(test)]
pub(super) use crate::ui::toolpaths::tool_list::{group_paths, move_group, web_links};

/// Every point a shape can be held or placed by.
const ALL_SPOTS: [Datum; 9] = [
    Datum::TopLeft,
    Datum::Top,
    Datum::TopRight,
    Datum::Left,
    Datum::Centre,
    Datum::Right,
    Datum::BottomLeft,
    Datum::Bottom,
    Datum::BottomRight,
];

pub(super) fn note(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(11.5).color(theme::MUTED()));
}

/// Picks a point of a box: a corner, the middle of a side, or the middle.
pub(super) fn anchor_grid(ui: &mut Ui, value: &mut Datum, name: &str) {
    anchor_spots(ui, value, name, &ALL_SPOTS);
}

/// The job's zero: a corner or the middle.
pub(super) fn datum_grid(ui: &mut Ui, value: &mut Datum, name: &str) {
    anchor_spots(ui, value, name, &[Datum::TopLeft, Datum::TopRight, Datum::Centre, Datum::BottomLeft, Datum::BottomRight]);
}

/// How the grid of copies will look: one square per copy, the rows and columns shifted as asked.
pub(super) fn copies_grid_preview(ui: &mut Ui, rows: usize, cols: usize, shift: [f64; 2]) {
    let w = ui.available_width();
    let (area, _) = ui.allocate_exact_size(vec2(w, 74.0), Sense::hover());
    let p = ui.painter_at(area);
    p.rect_filled(area, 8.0, theme::CARD());
    let (r, c) = (rows.min(8), cols.min(12));
    let cell = ((area.width() - 24.0) / c as f32).min((area.height() - 16.0) / r as f32).min(18.0);
    let lean = [if shift[0] != 0.0 { cell * 0.3 } else { 0.0 }, if shift[1] != 0.0 { cell * 0.3 } else { 0.0 }];
    let start = area.center() - vec2(cell * c as f32 / 2.0, -cell * r as f32 / 2.0);
    for i in 0..r {
        for j in 0..c {
            let at = start + vec2(j as f32 * cell + i as f32 * lean[0], -(i as f32 * cell + j as f32 * lean[1]) - cell);
            let sq = Rect::from_min_size(at, vec2(cell * 0.72, cell * 0.72));
            let first = i == 0 && j == 0;
            p.rect(
                sq,
                2.0,
                if first { theme::ACCENT } else { theme::ACCENT_SOFT() },
                egui::Stroke::new(1.0, theme::ACCENT),
                egui::StrokeKind::Inside,
            );
        }
    }
}

/// How the copies round a point will look: one square per copy on a circle, turned or not.
pub(super) fn copies_round_preview(ui: &mut Ui, count: usize, turned: bool) {
    let w = ui.available_width();
    let (area, _) = ui.allocate_exact_size(vec2(w, 84.0), Sense::hover());
    let p = ui.painter_at(area);
    p.rect_filled(area, 8.0, theme::CARD());
    let n = count.min(36);
    let rad = 28.0;
    p.circle_filled(area.center(), 2.0, theme::MUTED());
    for k in 0..n {
        let a = std::f32::consts::TAU * k as f32 / n as f32;
        let at = area.center() + vec2(a.cos(), -a.sin()) * rad;
        let side = 7.0;
        let pts: Vec<egui::Pos2> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .map(|(x, y)| {
                let (x, y) = (x * side / 2.0, y * side / 2.0);
                let t = if turned { -a } else { 0.0 };
                at + vec2(x * t.cos() - y * t.sin(), x * t.sin() + y * t.cos())
            })
            .collect();
        let fill = if k == 0 { theme::ACCENT } else { theme::ACCENT_SOFT() };
        p.add(egui::Shape::convex_polygon(pts, fill, egui::Stroke::new(1.0, theme::ACCENT)));
    }
}

/// The corners, with or without the middle: nesting starts from one of the four corners only.
pub(super) fn anchor_grid_with(ui: &mut Ui, value: &mut Datum, name: &str, centre: bool) {
    if centre {
        datum_grid(ui, value, name);
    } else {
        anchor_spots(ui, value, name, &[Datum::TopLeft, Datum::TopRight, Datum::BottomLeft, Datum::BottomRight]);
    }
}

/// A small square with a dot for each of `spots` on it, the chosen one filled.
fn anchor_spots(ui: &mut Ui, value: &mut Datum, name: &str, spots: &[Datum]) {
    let (square, _) = ui.allocate_exact_size(vec2(58.0, 54.0), Sense::hover());
    let inner = square.shrink(7.0);
    ui.painter().rect_stroke(inner, 0.0, Stroke::new(1.0, theme::LINE()), StrokeKind::Inside);
    for &datum in spots {
        let spot = match datum {
            Datum::TopLeft => inner.left_top(),
            Datum::Top => inner.center_top(),
            Datum::TopRight => inner.right_top(),
            Datum::Left => inner.left_center(),
            Datum::Centre => inner.center(),
            Datum::Right => inner.right_center(),
            Datum::BottomLeft => inner.left_bottom(),
            Datum::Bottom => inner.center_bottom(),
            Datum::BottomRight => inner.right_bottom(),
        };
        let hit = Rect::from_center_size(spot, vec2(12.0, 12.0));
        let resp = ui.interact(hit, ui.make_persistent_id((name, format!("{datum:?}"))), Sense::click());
        let ring = if resp.hovered() { theme::ACCENT } else { theme::MUTED() };
        ui.painter().circle(spot, 5.0, theme::INPUT(), Stroke::new(1.0, ring));
        if *value == datum {
            ui.painter().circle_filled(spot, 3.0, theme::ACCENT);
        }
        label_widget(&resp, &format!("{name} {datum:?}"));
        if resp.on_hover_text(datum.label()).clicked() {
            *value = datum;
        }
    }
}
