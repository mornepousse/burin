//! Allowances: the picture of wood, cut and tool, and the number box that says what an allowance does.

use crate::cam::toolpath::{self, OpKind, Side};
use crate::ui::theme::{ACCENT, CARD, MUTED, TEXT};
use crate::ui::*;
use egui::{pos2, vec2, Color32, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui};

/// The colour of the material in the allowance pictures and their key.
const ALLOWANCE_WOOD: Color32 = Color32::from_rgb(236, 200, 150);
/// The colour of the cut in the allowance pictures and their key.
const ALLOWANCE_CUT: Color32 = Color32::from_rgb(255, 138, 40);
/// The colour of the tool in the allowance pictures and their key.
const ALLOWANCE_TOOL: Color32 = Color32::from_rgb(120, 190, 255);

/// What the allowance pictures are drawn with. Colours are chosen to read on the dark panel and on
/// the wood alike: the material in light wood with a darker edge, a hole dark, the line drawn as
/// white dashes edged in dark, the cut a thick orange edged in dark, the tool a filled circle.
struct AllowancePen<'a> {
    p: &'a egui::Painter,
    r: Rect,
}

impl AllowancePen<'_> {
    /// The colour of the material's edge.
    const EDGE: Color32 = Color32::from_rgb(150, 105, 62);
    /// The colour of a hole through the material.
    const HOLE: Color32 = Color32::from_rgb(28, 31, 38);
    /// The colour of a pocket's floor.
    const FLOOR: Color32 = Color32::from_rgb(150, 105, 62);
    /// The dark colour that edges the line, the cut and the tool.
    const INK: Color32 = Color32::from_rgb(20, 20, 24);

    /// A point given as shares of the square.
    fn at(&self, x: f32, y: f32) -> egui::Pos2 {
        pos2(self.r.left() + x * self.r.width(), self.r.top() + y * self.r.height())
    }

    fn points(&self, pts: &[(f32, f32)]) -> Vec<egui::Pos2> {
        pts.iter().map(|(x, y)| self.at(*x, *y)).collect()
    }

    /// The line being offset, as white dashes edged in dark.
    fn drawn_line(&self, pts: &[(f32, f32)]) {
        let pts = self.points(pts);
        self.p.extend(Shape::dashed_line(&pts, Stroke::new(3.0, Self::INK), 3.5, 2.5));
        self.p.extend(Shape::dashed_line(&pts, Stroke::new(1.4, Color32::WHITE), 3.5, 2.5));
    }

    /// The cut, a thick orange line edged in dark.
    fn cut_line(&self, pts: &[(f32, f32)]) {
        let pts = self.points(pts);
        self.p.add(Shape::line(pts.clone(), Stroke::new(3.6, Self::INK)));
        self.p.add(Shape::line(pts, Stroke::new(2.2, ALLOWANCE_CUT)));
    }

    fn tool(&self, x: f32, y: f32) {
        self.p.circle(self.at(x, y), self.r.width() * 0.1, ALLOWANCE_TOOL, Stroke::new(1.2, Self::INK));
    }

    /// A block of material with a margin `m` all round.
    fn block(&self, m: f32, fill: Color32, border: Color32) {
        let r = Rect::from_two_pos(self.at(m, m), self.at(1.0 - m, 1.0 - m));
        self.p.rect(r, 1.0, fill, Stroke::new(1.0, border), StrokeKind::Inside);
    }
}

/// What an allowance is left on: decides what "bigger" and "smaller" mean.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum AllowanceOn {
    /// A profile outside a part: the part keeps the allowance.
    Part,
    /// A profile inside: the hole.
    Hole,
    /// A profile on the line.
    Line,
    /// A pocket's walls.
    Pocket,
    /// A 3D roughing: over the model.
    Model,
}

/// The allowance pictures: what is left on a part, a hole, a pocket, a line or a model.
pub(crate) fn allowance_pic(p: &egui::Painter, r: Rect, pic: Pic, _c: Color32) -> bool {
    let Pic::Allowance { on, more } = pic else {
        return false;
    };
    let pen = AllowancePen { p, r };
    let d = if more { 0.08 } else { -0.08 };
    match on {
        AllowanceOn::Part => allowance_part(&pen, d),
        AllowanceOn::Hole | AllowanceOn::Pocket => allowance_hole(&pen, on, d),
        AllowanceOn::Line => allowance_line(&pen, more),
        AllowanceOn::Model => allowance_model(&pen, more),
    }
    true
}

/// What an allowance does, in plain words.
pub(crate) fn allowance_says(v: f64, on: AllowanceOn, unit: &str) -> String {
    let n = |x: f64| toolpath::trim((x.abs() * 10_000.0).round() / 10_000.0);
    if v.abs() < crate::geom::NIL {
        return crate::i18n::tr("No allowance: cut to the size drawn.").to_string();
    }
    let (one, two) = (n(v), n(2.0 * v));
    if v > 0.0 {
        match on {
            AllowanceOn::Part => {
                tf!("{} {} left on the wall: the part comes out {} {} bigger across, for a finishing pass.", one, unit, two, unit)
            }
            AllowanceOn::Hole => {
                tf!("{} {} left on the wall: the hole comes out {} {} smaller across, for a finishing pass.", one, unit, two, unit)
            }
            AllowanceOn::Pocket => {
                tf!("{} {} left on the walls: the pocket comes out {} {} smaller across, for a finishing pass.", one, unit, two, unit)
            }
            AllowanceOn::Line => tf!("The tool keeps {} {} away from the line.", one, unit),
            AllowanceOn::Model => tf!("{} {} left over the model, for the finishing pass.", one, unit),
        }
    } else {
        match on {
            AllowanceOn::Part => {
                tf!("{} {} past the line: the part comes out {} {} smaller across (for a tight fit).", one, unit, two, unit)
            }
            AllowanceOn::Hole => {
                tf!("{} {} past the line: the hole comes out {} {} bigger across (for an easy fit).", one, unit, two, unit)
            }
            AllowanceOn::Pocket => {
                tf!("{} {} past the line: the pocket comes out {} {} bigger across (for an easy fit).", one, unit, two, unit)
            }
            AllowanceOn::Line => tf!("The tool goes {} {} past the line.", one, unit),
            AllowanceOn::Model => tf!("{} {} cut into the model.", one, unit),
        }
    }
}

/// The allowance box: its value (a number or a sum), and what it does, with a picture.
pub(super) fn allowance_box(ui: &mut Ui, value: &mut f64, formula: &mut String, on: AllowanceOn, unit: &str) -> bool {
    let says = allowance_says(*value, on, unit);
    let boxed = ui.scope(|ui| labelled_formula(ui, crate::i18n::tr("Allowance"), 0.0, value, formula, 50.0, unit));
    let changed = boxed.inner;
    boxed.response.on_hover_text(&says);
    // With none, the box alone (its tip says so); with some, what it does to the part, in sight.
    if value.abs() >= crate::geom::NIL {
        // The part (or hole, pocket, line, model) in wood, the line drawn dashed, the cut solid.
        let pic = Pic::Allowance { on, more: *value > 0.0 };
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(60.0, 60.0), Sense::hover());
            ui.painter().rect_filled(r, 6.0, CARD());
            draw_pic(ui.painter(), r.shrink(5.0), pic, ACCENT);
            ui.add(egui::Label::new(RichText::new(says).size(11.5).color(MUTED())).wrap());
        });
        allowance_key(ui);
    }
    changed
}

/// What a toolpath's allowance is left on, for the kinds that have one.
pub(super) fn allowance_on(op: &toolpath::Op) -> Option<AllowanceOn> {
    Some(match op.kind {
        OpKind::Profile => match op.side {
            Side::Outside => AllowanceOn::Part,
            Side::Inside => AllowanceOn::Hole,
            Side::On => AllowanceOn::Line,
        },
        OpKind::Pocket => AllowanceOn::Pocket,
        OpKind::Rough3D => AllowanceOn::Model,
        _ => return None,
    })
}

/// An allowance as a short signed value: "+0.5 mm", "-0.2 mm".
pub(super) fn allowance_short(v: f64, unit: &str) -> String {
    format!("{}{} {}", if v > 0.0 { "+" } else { "-" }, toolpath::trim((v.abs() * 10_000.0).round() / 10_000.0), unit)
}

/// The corners of a square with margin `m`, as a closed line.
fn allowance_square(m: f32) -> [(f32, f32); 5] {
    [(m, m), (1.0 - m, m), (1.0 - m, 1.0 - m), (m, 1.0 - m), (m, m)]
}

/// The part in the middle: it comes out bigger with material left.
fn allowance_part(pen: &AllowancePen, d: f32) {
    let m = 0.28 - d;
    pen.block(m, ALLOWANCE_WOOD, AllowancePen::EDGE);
    pen.drawn_line(&allowance_square(0.28));
    pen.cut_line(&allowance_square(m));
    pen.tool(1.0 - m + 0.1, 0.5);
}

/// Wood all round, the hole (or pocket) in the middle: it comes out smaller with material left.
fn allowance_hole(pen: &AllowancePen, on: AllowanceOn, d: f32) {
    pen.block(0.02, ALLOWANCE_WOOD, AllowancePen::EDGE);
    let m = 0.28 + d;
    pen.block(m, if on == AllowanceOn::Pocket { AllowancePen::FLOOR } else { AllowancePen::HOLE }, AllowancePen::INK);
    pen.drawn_line(&allowance_square(0.28));
    pen.cut_line(&allowance_square(m));
    pen.tool(1.0 - m - 0.1, 0.5);
}

/// A profile on the line: the cut runs beside it.
fn allowance_line(pen: &AllowancePen, more: bool) {
    let wood = Rect::from_two_pos(pen.at(0.02, 0.1), pen.at(0.98, 0.9));
    pen.p.rect(wood, 1.0, ALLOWANCE_WOOD, Stroke::new(1.0, AllowancePen::EDGE), StrokeKind::Inside);
    pen.drawn_line(&[(0.5, 0.05), (0.5, 0.95)]);
    let x = 0.5 + if more { 0.18 } else { -0.18 };
    pen.cut_line(&[(x, 0.05), (x, 0.95)]);
    pen.tool(x, 0.5);
}

/// The model's surface, and where the roughing stops above it (or below).
fn allowance_model(pen: &AllowancePen, more: bool) {
    let wave = |y0: f32| -> Vec<(f32, f32)> {
        (0..=12)
            .map(|k| {
                let x = k as f32 / 12.0;
                (x, y0 - 0.12 * (x * std::f32::consts::TAU).sin())
            })
            .collect()
    };
    let surface = wave(0.62);
    let mut fill = pen.points(&surface);
    fill.push(pen.at(1.0, 0.98));
    fill.push(pen.at(0.0, 0.98));
    pen.p.add(Shape::Path(egui::epaint::PathShape {
        points: fill,
        closed: true,
        fill: ALLOWANCE_WOOD,
        stroke: egui::epaint::PathStroke::NONE,
    }));
    pen.drawn_line(&surface);
    pen.cut_line(&wave(if more { 0.44 } else { 0.78 }));
}

/// The key under an allowance picture: each colour with what it stands for.
fn allowance_key(ui: &mut Ui) {
    let ink = Color32::from_rgb(20, 20, 24);
    // Each colour and its word stay together when the line wraps.
    let entry = |ui: &mut Ui, t: &str, draw: &dyn Fn(&egui::Painter, Rect)| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let (r, _) = ui.allocate_exact_size(vec2(18.0, 12.0), Sense::hover());
            draw(ui.painter(), r);
            ui.label(RichText::new(t).size(10.5).color(TEXT()));
        });
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        entry(ui, crate::i18n::tr("material"), &|p, r| {
            p.rect(r.shrink2(vec2(2.0, 1.0)), 1.0, ALLOWANCE_WOOD, Stroke::new(1.0, Color32::from_rgb(150, 105, 62)), StrokeKind::Inside);
        });
        entry(ui, crate::i18n::tr("line drawn"), &|p, r| {
            let pts = [r.left_center(), r.right_center()];
            p.extend(Shape::dashed_line(&pts, Stroke::new(3.0, ink), 3.5, 2.5));
            p.extend(Shape::dashed_line(&pts, Stroke::new(1.4, Color32::WHITE), 3.5, 2.5));
        });
        entry(ui, crate::i18n::tr("cut"), &|p, r| {
            p.line_segment([r.left_center(), r.right_center()], Stroke::new(3.6, ink));
            p.line_segment([r.left_center(), r.right_center()], Stroke::new(2.2, ALLOWANCE_CUT));
        });
        entry(ui, crate::i18n::tr("tool"), &|p, r| {
            p.circle(r.center(), 4.5, ALLOWANCE_TOOL, Stroke::new(1.2, ink));
        });
    });
}
