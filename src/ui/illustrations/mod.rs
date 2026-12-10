//! The small illustration pictures on the forms: the `Pic` list and the toolpath families that paint them.

use crate::ui::drawing_pics::drawing_pic;
use crate::ui::icons;
use crate::ui::model_pics::model_pic;
use egui::{Color32, Rect};
use toolpath_pics::toolpath_pic;

pub(super) use pic::Pic;

mod pic;
mod toolpath_pics;

/// The helpers every picture is drawn with, made in the function that draws it: `at` places a
/// point given as shares of the square, `line`, `rect` and `arc` draw with a stroke such as `s`
/// (the picture's own colour) or `faint`, and `w` is the square's width.
macro_rules! pic_pen {
    ($p:ident, $r:ident, $c:ident, $at:ident, $s:ident, $faint:ident, $line:ident, $rect:ident, $arc:ident, $w:ident) => {
        let $at = |x: f32, y: f32| pos2($r.left() + x * $r.width(), $r.top() + y * $r.height());
        let $s = Stroke::new(1.3, $c);
        let $faint = Stroke::new(1.0, MUTED());
        let $line = |pts: &[(f32, f32)], st: Stroke| {
            $p.add(Shape::line(pts.iter().map(|(x, y)| $at(*x, *y)).collect(), st));
        };
        let $rect = |x0: f32, y0: f32, x1: f32, y1: f32, st: Stroke| {
            $p.rect_stroke(Rect::from_two_pos($at(x0, y0), $at(x1, y1)), 1.0, st, StrokeKind::Inside);
        };
        let $arc = |cx: f32, cy: f32, rad: f32, from: f32, to: f32, st: Stroke| {
            let n = 16;
            let pts: Vec<egui::Pos2> = (0..=n)
                .map(|i| {
                    let t = (from + (to - from) * i as f32 / n as f32).to_radians();
                    $at(cx + rad * t.cos(), cy - rad * t.sin())
                })
                .collect();
            $p.add(Shape::line(pts, st));
        };
        let $w = $r.width();
        // Not every family of pictures uses every helper.
        let _ = (&$at, &$s, &$faint, &$line, &$rect, &$arc, &$w, &$p);
    };
}
pub(super) use pic_pen;

/// Draws a choice's picture into a square, in the given colour.
pub(super) fn draw_pic(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) {
    if let Pic::Icon(icon) = pic {
        icons::paint(p, r, icon, true);
        return;
    }
    let drawn = toolpath_pic(p, r, pic, c) || drawing_pic(p, r, pic, c) || model_pic(p, r, pic, c);
    debug_assert!(drawn, "no picture drawn for {pic:?}");
}
