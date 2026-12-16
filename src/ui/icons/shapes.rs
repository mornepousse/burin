//! The icons of the drawing tools: the shapes, and text and measures.

use super::{Ctx, Icon, BLACK, BLUE, INK, PAPER, SLATE_EDGE, TEAL, WOOD, WOOD_DARK, YELLOW};
use egui::{Align2, Color32, FontId, StrokeKind};

/// The drawing tools: shapes and curves.
pub(super) fn shape_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::Circle => {
            g.p.circle_filled(g.at(0.0, 0.0), 8.5 * g.s, g.wash(TEAL));
            g.ring(0.0, 0.0, 8.5, TEAL, 1.6);
            // Its radius, from the middle out to a handle.
            g.line(&[(0.0, 0.0), (6.0, -6.0)], BLACK, 1.1);
            g.handle(6.0, -6.0);
        }
        Icon::Ellipse => {
            // Tilted, with its long axis drawn across.
            let (sa, ca) = (-0.45f32).sin_cos();
            let turn = |x: f32, y: f32| (x * ca - y * sa, x * sa + y * ca);
            let pts: Vec<(f32, f32)> = (0..32)
                .map(|i| {
                    let a = std::f32::consts::TAU * i as f32 / 32.0;
                    turn(10.0 * a.cos(), 5.0 * a.sin())
                })
                .collect();
            g.soft(&pts, TEAL);
            g.closed(&pts, TEAL, 1.6);
            let (e0, e1) = (turn(-10.0, 0.0), turn(10.0, 0.0));
            g.line(&[e0, e1], BLACK, 0.9);
            g.handle(e1.0, e1.1);
        }
        Icon::Rect => {
            g.p.rect_filled(g.rect_at(-9.0, -6.5, 9.0, 6.5), 3.0 * g.s, g.wash(TEAL));
            g.p.rect_stroke(g.rect_at(-9.0, -6.5, 9.0, 6.5), 3.0 * g.s, g.stroke(TEAL, 1.6), StrokeKind::Inside);
            g.handle(9.0, 6.5);
        }
        Icon::Polygon => {
            let pts: Vec<(f32, f32)> = (0..6)
                .map(|i| {
                    let a = std::f32::consts::TAU * i as f32 / 6.0;
                    (9.5 * a.cos(), 9.5 * a.sin())
                })
                .collect();
            g.soft(&pts, TEAL);
            g.closed(&pts, TEAL, 1.6);
            g.handle(9.5, 0.0);
        }
        Icon::Star => {
            let pts: Vec<(f32, f32)> = (0..12)
                .map(|i| {
                    let a = std::f32::consts::TAU * (i as f32 / 12.0 - 0.25);
                    let r = if i % 2 == 0 { 10.0 } else { 5.0 };
                    (r * a.cos(), r * a.sin())
                })
                .collect();
            g.soft(&pts, TEAL);
            g.closed(&pts, TEAL, 1.4);
        }
        Icon::Lines => {
            let pts = [(-10.0, -6.0), (-5.0, 7.0), (0.0, -2.0), (5.0, 7.0), (10.0, -6.0)];
            g.line(&pts, TEAL, 2.0);
            for q in pts {
                g.handle(q.0, q.1);
            }
        }
        Icon::Arc => {
            // An arch over a dotted chord.
            let pts: Vec<(f32, f32)> = (0..=16)
                .map(|i| {
                    let a = std::f32::consts::PI * (1.0 + i as f32 / 16.0);
                    (9.5 * a.cos(), 5.0 + 11.0 * a.sin())
                })
                .collect();
            g.line(&pts, TEAL, 2.0);
            for k in 0..5 {
                let x = -8.0 + k as f32 * 4.0;
                g.line(&[(x, 5.0), (x + 2.0, 5.0)], BLACK, 0.9);
            }
            g.handle(-9.5, 5.0);
            g.handle(9.5, 5.0);
        }
        Icon::Pencil => {
            // A pencil drawing a wavy line.
            let wave: Vec<(f32, f32)> = (0..=16)
                .map(|i| {
                    let t = i as f32 / 16.0;
                    (-10.0 + 10.0 * t, 8.0 + 2.0 * (std::f32::consts::TAU * t).sin())
                })
                .collect();
            g.line(&wave, TEAL, 1.8);
            let body = [(-1.0, 6.0), (8.5, -3.5), (11.0, -1.0), (1.5, 8.5)];
            g.closed(&body, WOOD, 1.4);
            g.line(&[(-1.0, 6.0), (0.0, 9.6), (1.5, 8.5)], WOOD_DARK, 1.4);
            g.line(&[(8.5, -3.5), (10.5, -5.5), (13.0, -3.0), (11.0, -1.0)], BLACK, 1.2);
        }
        Icon::Curve => {
            // A wave across, with the pull of one of its controls.
            let pts: Vec<(f32, f32)> = (0..=28)
                .map(|i| {
                    let t = i as f32 / 28.0;
                    (-10.0 + 20.0 * t, 5.0 * (std::f32::consts::TAU * t).sin())
                })
                .collect();
            g.line(&pts, TEAL, 2.2);
            g.line(&[(-5.0, -5.0), (-1.0, -9.0)], BLACK, 0.9);
            g.p.circle_filled(g.at(-1.0, -9.0), 1.5 * g.s, g.tone(BLACK));
            g.handle(-10.0, 0.0);
            g.handle(10.0, 0.0);
        }
        Icon::Spiral => {
            let pts: Vec<(f32, f32)> = (0..=60)
                .map(|i| {
                    let t = i as f32 / 60.0;
                    let a = std::f32::consts::TAU * 2.5 * t;
                    (9.5 * t * a.cos(), 9.5 * t * a.sin())
                })
                .collect();
            g.line(&pts, TEAL, 1.8);
            g.handle(pts[60].0, pts[60].1);
        }
        Icon::Dome => {
            g.tile();
            g.p.circle_filled(g.at(0.0, -1.0), 5.5 * g.s, g.tone(Color32::from_rgb(240, 200, 150)));
            g.p.circle_filled(g.at(-1.5, -2.5), 2.5 * g.s, g.tone(Color32::from_rgb(252, 234, 204)));
        }
        // shape_icons is only called for its own icons: any other draws nothing.
        _ => {}
    }
}

/// Text, dimensions and tracing.
pub(super) fn text_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::Text => {
            g.p.text(g.at(-4.5, 1.0), Align2::CENTER_CENTER, "A", FontId::proportional(20.0 * g.s), g.tone(TEAL));
            g.p.text(g.at(5.0, 3.0), Align2::CENTER_CENTER, "a", FontId::proportional(14.0 * g.s), g.tone(BLACK));
        }
        Icon::Code => code_icon(g),
        Icon::BoxMaker => box_icon(g),
        Icon::ButterflyKey => butterfly_icon(g),
        Icon::Make => make_icon(g),
        Icon::SingleLineText => {
            // An A drawn in three strokes, with the tool's point on the last.
            g.line(&[(-8.0, 9.0), (0.0, -9.0), (8.0, 9.0)], BLACK, 1.4);
            g.line(&[(-5.0, 3.0), (5.0, 3.0)], TEAL, 1.6);
            g.handle(5.0, 3.0);
        }
        Icon::Measure => {
            // A ruler laid across, with its marks.
            let r = [(-10.0, 1.0), (10.0, 1.0), (10.0, 7.0), (-10.0, 7.0)];
            g.fill(&r, WOOD);
            g.closed(&r, WOOD_DARK, 1.0);
            for k in 0..9 {
                let x = -8.0 + k as f32 * 2.0;
                let tall = if k % 2 == 0 { 3.0 } else { 1.8 };
                g.line(&[(x, 1.0), (x, 1.0 + tall)], INK, 0.8);
            }
            g.line(&[(-8.0, -6.0), (8.0, -6.0)], TEAL, 1.2);
            g.handle(-8.0, -6.0);
            g.handle(8.0, -6.0);
        }
        Icon::TextCurve => {
            // Letters riding a wave.
            let wave: Vec<(f32, f32)> = (0..=20)
                .map(|i| {
                    let t = i as f32 / 20.0;
                    (-10.0 + 20.0 * t, 6.0 + 2.5 * (std::f32::consts::TAU * t).sin())
                })
                .collect();
            g.line(&wave, TEAL, 1.4);
            for (k, ch) in ["a", "b", "c"].iter().enumerate() {
                let x = -6.0 + k as f32 * 6.0;
                let y = 6.0 + 2.5 * (std::f32::consts::TAU * ((x + 10.0) / 20.0)).sin() - 5.0;
                g.p.text(g.at(x, y), Align2::CENTER_CENTER, *ch, FontId::proportional(11.0 * g.s), g.tone(BLACK));
            }
        }
        Icon::Dimension => {
            // A part's width with its figure in a tag above.
            g.p.rect_filled(g.rect_at(-9.0, 3.0, 9.0, 9.0), 1.5 * g.s, g.wash(TEAL));
            g.p.rect_stroke(g.rect_at(-9.0, 3.0, 9.0, 9.0), 1.5 * g.s, g.stroke(TEAL, 1.2), StrokeKind::Inside);
            g.line(&[(-9.0, -1.0), (9.0, -1.0)], BLACK, 1.0);
            g.line(&[(-9.0, -3.0), (-9.0, 1.0)], BLACK, 1.0);
            g.line(&[(9.0, -3.0), (9.0, 1.0)], BLACK, 1.0);
            g.p.rect_filled(g.rect_at(-6.0, -10.5, 6.0, -3.0), 1.5 * g.s, g.tone(PAPER));
            g.p.text(g.at(0.0, -6.8), Align2::CENTER_CENTER, "12", FontId::proportional(9.0 * g.s), g.tone(BLACK));
        }
        Icon::Trace => {
            g.filled(-9.0, -8.0, 9.0, 8.0, Color32::from_rgb(70, 92, 110));
            g.fill(&[(-9.0, 8.0), (-3.0, -2.0), (2.0, 4.0), (5.0, 0.0), (9.0, 8.0)], Color32::from_rgb(130, 170, 120));
            g.p.circle_filled(g.at(4.0, -4.0), 2.0 * g.s, g.tone(YELLOW));
            g.boxed(-9.0, -8.0, 9.0, 8.0, BLUE, 1.2);
        }
        // text_icons is only called for its own icons: any other draws nothing.
        _ => {}
    }
}

/// The three corners of a QR code and a few of its squares.
fn code_icon(g: &Ctx) {
    g.fill(&square(-9.5, -9.5, 19.0), Color32::WHITE);
    for (x, y) in [(-8.0, -8.0), (2.0, -8.0), (-8.0, 2.0)] {
        g.fill(&square(x, y, 6.0), BLACK);
        g.fill(&square(x + 1.2, y + 1.2, 3.6), Color32::WHITE);
        g.fill(&square(x + 2.0, y + 2.0, 2.0), BLACK);
    }
    for (x, y) in [(2.0, 2.0), (6.0, 2.0), (4.0, 4.0), (2.0, 6.0), (6.0, 6.0)] {
        g.fill(&square(x, y, 2.0), TEAL);
    }
}

/// A box seen from a corner, its front edge cut into fingers.
fn box_icon(g: &Ctx) {
    let front = [(-9.0, -2.0), (3.0, -2.0), (3.0, 9.0), (-9.0, 9.0)];
    let top = [(-9.0, -2.0), (-4.0, -8.0), (8.0, -8.0), (3.0, -2.0)];
    let side = [(3.0, -2.0), (8.0, -8.0), (8.0, 3.0), (3.0, 9.0)];
    for (face, tone) in [(front, WOOD), (top, PAPER), (side, WOOD_DARK)] {
        g.fill(&face, tone);
        g.closed(&face, INK, 1.0);
    }
    // The fingers along the front's upright edge, where it meets the side.
    for k in 0..3 {
        let y = -0.5 + k as f32 * 3.6;
        g.line(&[(3.0, y), (1.2, y), (1.2, y + 1.8), (3.0, y + 1.8)], TEAL, 1.2);
    }
}

/// Two boards meeting, a bow-tie key across their joint.
fn butterfly_icon(g: &Ctx) {
    for board in [[(-9.0, -7.0), (0.0, -7.0), (0.0, 7.0), (-9.0, 7.0)], [(0.0, -7.0), (9.0, -7.0), (9.0, 7.0), (0.0, 7.0)]] {
        g.fill(&board, WOOD);
        g.closed(&board, INK, 1.0);
    }
    let key = [(-6.0, -3.5), (0.0, -1.2), (6.0, -3.5), (6.0, 3.5), (0.0, 1.2), (-6.0, 3.5)];
    g.fill(&key, WOOD_DARK);
    g.closed(&key, TEAL, 1.2);
}

/// A board with two pieces drawn on it, ready to cut out, and a square laid across its corner.
fn make_icon(g: &Ctx) {
    let board = [(-10.0, -7.0), (10.0, -7.0), (10.0, 8.0), (-10.0, 8.0)];
    g.fill(&board, WOOD);
    g.closed(&board, WOOD_DARK, 1.0);
    g.closed(&[(-7.5, -4.5), (-1.0, -4.5), (-1.0, 5.5), (-7.5, 5.5)], TEAL, 1.3);
    g.ring(4.5, 0.5, 3.2, TEAL, 1.3);
    // The square: a long blade along the top and a short stock down the side.
    g.fill(&[(-3.0, -10.0), (10.5, -10.0), (10.5, -8.0), (-3.0, -8.0)], SLATE_EDGE);
    g.fill(&[(8.5, -10.0), (10.5, -10.0), (10.5, -1.0), (8.5, -1.0)], INK);
}

fn square(x: f32, y: f32, side: f32) -> [(f32, f32); 4] {
    [(x, y), (x + side, y), (x + side, y + side), (x, y + side)]
}
