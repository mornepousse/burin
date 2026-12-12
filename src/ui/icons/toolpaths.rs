//! The icons of toolpaths: the kinds of cut, the tool list, the preview.

use super::{Ctx, Icon, BLACK, BLUE, INK, SLATE, SLATE_EDGE, TEAL, WOOD, WOOD_DARK};
use egui::{Color32, StrokeKind};

/// The toolpath types and the job steps around them.
pub(super) fn toolpath_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::TpGroup => {
            // A folder holding two toolpaths.
            g.closed(&[(-11.0, -7.0), (-4.0, -7.0), (-2.0, -5.0), (11.0, -5.0), (11.0, 8.0), (-11.0, 8.0)], SLATE_EDGE, 1.2);
            g.line(&[(-7.0, 0.0), (7.0, 0.0)], TEAL, 1.8);
            g.line(&[(-7.0, 4.0), (4.0, 4.0)], TEAL, 1.8);
        }
        Icon::TpProfile => {
            g.plate();
            g.p.rect_stroke(g.rect_at(-6.5, -5.5, 6.5, 5.5), 2.5 * g.s, g.stroke(TEAL, 1.8), StrokeKind::Middle);
            // Which way the cut goes round.
            g.line(&[(-1.5, -8.0), (1.5, -5.5), (-1.5, -3.0)], BLACK, 1.3);
        }
        Icon::TpPocket => {
            g.plate();
            g.p.rect_filled(g.rect_at(-7.0, -6.0, 7.0, 6.0), 2.5 * g.s, g.wash(TEAL));
            for (k, r) in [(0.0, 2.5), (2.6, 1.6), (5.0, 0.8)] {
                g.p.rect_stroke(g.rect_at(-7.0 + k, -6.0 + k, 7.0 - k, 6.0 - k), r * g.s, g.stroke(TEAL, 1.3), StrokeKind::Middle);
            }
        }
        Icon::TpDrill => {
            g.plate();
            for (x, y) in [(-5.0, 3.0), (0.0, -3.5), (5.0, 3.0)] {
                g.ring(x, y, 2.6, TEAL, 1.3);
                g.line(&[(x - 4.0, y), (x + 4.0, y)], BLACK, 0.7);
                g.line(&[(x, y - 4.0), (x, y + 4.0)], BLACK, 0.7);
            }
        }
        Icon::TpEngrave => {
            g.plate();
            // A single line, as an engraving tool follows it.
            let pts: Vec<(f32, f32)> = (0..=40)
                .map(|i| {
                    let t = i as f32 / 40.0;
                    let a = std::f32::consts::TAU * 1.5 * t;
                    (-8.0 + 16.0 * t + 2.5 * a.sin(), 3.0 - 5.0 * a.cos() * (1.0 - t * 0.4))
                })
                .collect();
            g.line(&pts, TEAL, 1.4);
        }
        Icon::TpVCarve => {
            g.plate();
            // The groove a V-bit leaves, seen end on.
            g.soft(&[(-4.0, -3.0), (4.0, -3.0), (0.0, 6.0)], TEAL);
            g.line(&[(-9.0, -3.0), (-4.0, -3.0), (0.0, 6.0), (4.0, -3.0), (9.0, -3.0)], TEAL, 1.6);
        }
        Icon::TpRough => {
            g.plate();
            // Terraces, level by level.
            g.line(
                &[
                    (-9.0, 6.5),
                    (-9.0, 3.0),
                    (-5.5, 3.0),
                    (-5.5, -0.5),
                    (-2.0, -0.5),
                    (-2.0, -4.0),
                    (2.0, -4.0),
                    (2.0, -0.5),
                    (5.5, -0.5),
                    (5.5, 3.0),
                    (9.0, 3.0),
                    (9.0, 6.5),
                ],
                TEAL,
                1.6,
            );
        }
        Icon::TpFinish => {
            g.plate();
            // A smooth hill, with the fine passes that leave it so.
            let hill: Vec<(f32, f32)> = (0..=20)
                .map(|i| {
                    let t = i as f32 / 20.0 * 2.0 - 1.0;
                    (t * 9.0, 6.0 - 10.0 * (1.0 - t * t))
                })
                .collect();
            for k in -3..=3 {
                let x = k as f32 * 2.4;
                let t = x / 9.0;
                g.line(&[(x, 6.5), (x, 6.0 - 10.0 * (1.0 - t * t) + 1.0)], SLATE_EDGE, 0.8);
            }
            g.line(&hill, TEAL, 1.8);
        }
        Icon::Tools => {
            // One bit: its shank and its flutes, upright.
            g.filled(-2.5, -10.0, 2.5, -1.0, SLATE_EDGE);
            g.fill(&[(-3.0, -1.0), (3.0, -1.0), (3.0, 7.0), (0.0, 10.0), (-3.0, 7.0)], TEAL);
            for y in [1.0, 4.0, 7.0] {
                g.line(&[(-3.0, y + 1.5), (3.0, y - 1.5)], INK, 1.0);
            }
        }
        Icon::Clock => {
            // A stopwatch.
            g.p.circle_filled(g.at(0.0, 2.0), 8.0 * g.s, g.tone(SLATE));
            g.ring(0.0, 2.0, 8.0, TEAL, 1.6);
            g.filled(-2.0, -10.0, 2.0, -7.0, TEAL);
            g.line(&[(0.0, 2.0), (3.5, -2.5)], BLACK, 1.4);
        }
        Icon::Preview => {
            g.plate();
            g.fill(&[(-4.0, -6.0), (6.5, 0.0), (-4.0, 6.0)], TEAL);
        }
        Icon::Recalc => {
            // Two arrows chasing each other round.
            for half in [0.0f32, 0.5] {
                let pts: Vec<(f32, f32)> = (0..=12)
                    .map(|i| {
                        let a = std::f32::consts::TAU * (half + 0.05 + 0.36 * i as f32 / 12.0);
                        (8.0 * a.cos(), 8.0 * a.sin())
                    })
                    .collect();
                g.line(&pts, TEAL, 2.0);
                let a = std::f32::consts::TAU * (half + 0.41);
                let (tx, ty) = (8.0 * a.cos(), 8.0 * a.sin());
                let (dx, dy) = (-a.sin(), a.cos());
                g.fill(&[(tx + dx * 3.5, ty + dy * 3.5), (tx - dy * 3.0, ty + dx * 3.0), (tx + dy * 3.0, ty - dx * 3.0)], TEAL);
            }
        }
        // A thin flat slab with a dish sunk in it.
        Icon::ZeroPlane => {
            g.fill(&[(-9.0, 0.0), (0.0, -5.0), (9.0, 0.0), (0.0, 5.0)], WOOD);
            g.fill(&[(-9.0, 0.0), (0.0, 5.0), (0.0, 8.0), (-9.0, 3.0)], WOOD_DARK);
            g.fill(&[(9.0, 0.0), (0.0, 5.0), (0.0, 8.0), (9.0, 3.0)], Color32::from_rgb(160, 118, 72));
            g.fill(&[(-4.0, 0.0), (0.0, -2.2), (4.0, 0.0), (0.0, 2.2)], WOOD_DARK);
            g.line(&[(-9.0, 0.0), (0.0, -5.0), (9.0, 0.0), (9.0, 3.0), (0.0, 8.0), (-9.0, 3.0), (-9.0, 0.0)], BLUE, 1.1);
        }
        // toolpath_icons is only called for its own icons: any other draws nothing.
        _ => {}
    }
}

/// The relief, texture and edge toolpath types.
pub(super) fn carving_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::TpPrism => {
            g.plate();
            g.soft(&[(-8.0, 6.0), (0.0, -6.0), (8.0, 6.0)], TEAL);
            g.closed(&[(-8.0, 6.0), (0.0, -6.0), (8.0, 6.0)], TEAL, 1.5);
            g.line(&[(0.0, -6.0), (0.0, 6.0)], BLACK, 0.8);
        }
        Icon::TpTexture => {
            g.plate();
            // Rows of little scoops.
            for (row, y) in [(0, -3.5), (1, 3.5)] {
                for k in 0..4 {
                    let x0 = -8.0 + k as f32 * 4.5 + if row == 1 { 2.2 } else { 0.0 };
                    let cup: Vec<(f32, f32)> = (0..=8)
                        .map(|i| {
                            let a = std::f32::consts::PI * i as f32 / 8.0;
                            (x0 + 1.8 - 1.8 * a.cos(), y + 1.8 * a.sin())
                        })
                        .collect();
                    g.line(&cup, TEAL, 1.2);
                }
            }
        }
        Icon::TpMoulding => {
            g.plate();
            // A moulding's profile: an S, standing on its back.
            let ogee: Vec<(f32, f32)> = (0..=20)
                .map(|i| {
                    let t = i as f32 / 20.0;
                    (
                        -7.0 + 14.0 * t,
                        -6.0 + 12.0 * (0.5 - 0.5 * (std::f32::consts::PI * t).cos()) + 2.0 * (std::f32::consts::TAU * t).sin(),
                    )
                })
                .collect();
            let mut shape = ogee.clone();
            shape.push((7.0, 7.0));
            shape.push((-7.0, 7.0));
            g.soft(&shape, TEAL);
            g.line(&ogee, TEAL, 1.6);
            g.line(&[(-7.0, -6.0), (-7.0, 7.0), (7.0, 7.0)], BLACK, 0.9);
        }
        Icon::TpFlute => {
            g.plate();
            // Slots that taper in and out, side by side.
            for y in [-5.0, 0.0, 5.0] {
                let lens: Vec<(f32, f32)> = (0..16)
                    .map(|i| {
                        let a = std::f32::consts::TAU * i as f32 / 16.0;
                        (8.0 * a.cos(), y + 1.6 * a.sin())
                    })
                    .collect();
                g.soft(&lens, TEAL);
                g.closed(&lens, TEAL, 1.1);
            }
        }
        Icon::TpThread => {
            // A bolt's shank with its thread: slanted ridges down a post.
            g.filled(-4.0, -9.0, 4.0, 9.0, SLATE_EDGE);
            for k in 0..6 {
                let y = -8.0 + k as f32 * 3.2;
                g.line(&[(-6.0, y + 1.2), (6.0, y - 1.2)], TEAL, 1.6);
            }
        }
        Icon::TpPhoto => {
            g.plate();
            // Grooves across, widest round a dark spot in the middle: a picture drawn by grooves.
            for y in [-6.0f32, -3.0, 0.0, 3.0, 6.0] {
                let half = |x: f32| 0.35 + 1.25 * (-(x * x + y * y * 1.4) / 26.0).exp();
                let xs: Vec<f32> = (0..=12).map(|i| -8.0 + 16.0 * i as f32 / 12.0).collect();
                let groove: Vec<(f32, f32)> =
                    xs.iter().map(|&x| (x, y - half(x))).chain(xs.iter().rev().map(|&x| (x, y + half(x)))).collect();
                g.soft(&groove, TEAL);
                g.closed(&groove, TEAL, 0.9);
            }
        }
        Icon::TpChamfer => {
            g.plate();
            // An edge with its corner cut at an angle.
            g.soft(&[(-8.0, -5.0), (2.0, -5.0), (8.0, 1.0), (8.0, 7.0), (-8.0, 7.0)], SLATE_EDGE);
            g.line(&[(-8.0, -5.0), (2.0, -5.0)], BLACK, 1.0);
            g.line(&[(2.0, -5.0), (8.0, 1.0)], TEAL, 2.2);
            g.line(&[(8.0, 1.0), (8.0, 7.0)], BLACK, 1.0);
        }
        // carving_icons is only called for its own icons: any other draws nothing.
        _ => {}
    }
}
