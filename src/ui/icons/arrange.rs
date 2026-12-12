//! The icons of moving and arranging shapes, and of groups and pieces.

use super::{Ctx, Icon, BLACK, BLUE, PAPER, RED, SKY, SLATE_EDGE, TEAL, WOOD, YELLOW};
use egui::StrokeKind;

/// Moving, copying and turning shapes.
pub(super) fn arrange_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::Move => {
            // A shape with arrows out on all four sides.
            g.p.rect_filled(g.rect_at(-3.5, -3.5, 3.5, 3.5), 1.5 * g.s, g.wash(TEAL));
            g.p.rect_stroke(g.rect_at(-3.5, -3.5, 3.5, 3.5), 1.5 * g.s, g.stroke(TEAL, 1.3), StrokeKind::Inside);
            for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let (tx, ty) = (dx * 10.0, dy * 10.0);
                g.line(&[(dx * 5.5, dy * 5.5), (tx, ty)], BLACK, 1.2);
                g.fill(
                    &[
                        (tx + dx * 0.5, ty + dy * 0.5),
                        (tx - dx * 3.0 - dy * 2.5, ty - dy * 3.0 + dx * 2.5),
                        (tx - dx * 3.0 + dy * 2.5, ty - dy * 3.0 - dx * 2.5),
                    ],
                    BLACK,
                );
            }
        }
        Icon::Scale => {
            // A small square grown into a large one from its corner.
            g.p.rect_stroke(g.rect_at(-9.0, -9.0, 9.0, 9.0), 2.0 * g.s, g.stroke(SLATE_EDGE, 1.2), StrokeKind::Inside);
            g.p.rect_filled(g.rect_at(-9.0, 1.0, 1.0, 9.0), 1.5 * g.s, g.wash(TEAL));
            g.p.rect_stroke(g.rect_at(-9.0, 1.0, 1.0, 9.0), 1.5 * g.s, g.stroke(TEAL, 1.3), StrokeKind::Inside);
            g.line(&[(-1.0, 1.0), (7.0, -7.0)], BLACK, 1.2);
            g.line(&[(2.5, -7.0), (7.0, -7.0), (7.0, -2.5)], BLACK, 1.2);
        }
        Icon::Rotate => {
            // A tilted shape with the way it turns.
            let r = [(0.0, -6.0), (6.0, 0.0), (0.0, 6.0), (-6.0, 0.0)];
            g.soft(&r, TEAL);
            g.closed(&r, TEAL, 1.3);
            let pts: Vec<(f32, f32)> = (0..=18)
                .map(|i| {
                    let a = std::f32::consts::TAU * (0.6 + 0.55 * i as f32 / 18.0);
                    (9.5 * a.cos(), 9.5 * a.sin())
                })
                .collect();
            g.line(&pts, BLACK, 1.2);
            let (tx, ty) = pts[18];
            g.fill(&[(tx + 2.0, ty - 2.5), (tx + 2.5, ty + 2.5), (tx - 2.5, ty + 1.0)], BLACK);
        }
        Icon::Mirror => {
            // A triangle and its reflection across a dashed line.
            for k in 0..5 {
                let y = -10.0 + k as f32 * 4.5;
                g.line(&[(0.0, y), (0.0, y + 2.5)], BLACK, 1.0);
            }
            g.soft(&[(-2.5, -6.0), (-2.5, 7.0), (-10.0, 7.0)], TEAL);
            g.closed(&[(-2.5, -6.0), (-2.5, 7.0), (-10.0, 7.0)], TEAL, 1.3);
            g.closed(&[(2.5, -6.0), (2.5, 7.0), (10.0, 7.0)], SLATE_EDGE, 1.3);
        }
        Icon::Align => {
            // Bars of different lengths, all against one line.
            g.line(&[(-9.0, -10.0), (-9.0, 10.0)], BLACK, 1.2);
            for (y, len) in [(-6.0, 16.0), (0.0, 10.0), (6.0, 13.0)] {
                g.p.rect_filled(g.rect_at(-8.0, y - 2.0, -8.0 + len, y + 2.0), 1.0 * g.s, g.wash(TEAL));
                g.p.rect_stroke(g.rect_at(-8.0, y - 2.0, -8.0 + len, y + 2.0), 1.0 * g.s, g.stroke(TEAL, 1.1), StrokeKind::Inside);
            }
        }
        Icon::BlockCopy => {
            for (x, y) in [(-9.0, -9.0), (1.0, -9.0), (-9.0, 1.0), (1.0, 1.0)] {
                g.boxed(x, y, x + 8.0, y + 8.0, BLACK, 1.3);
            }
        }
        Icon::CircularCopy => {
            for i in 0..6 {
                let a = std::f32::consts::TAU * i as f32 / 6.0;
                g.ring(7.0 * a.cos(), 7.0 * a.sin(), 2.6, BLUE, 1.2);
            }
        }
        // The block and the line it's turned over about, with the way it turns.
        Icon::FlipAroundX | Icon::FlipAroundY => {
            g.fill(&[(-9.0, -6.0), (9.0, -6.0), (9.0, 6.0), (-9.0, 6.0)], WOOD);
            if icon == Icon::FlipAroundY {
                g.line(&[(0.0, -10.0), (0.0, 10.0)], RED, 1.4);
                g.line(&[(-6.0, -8.5), (6.0, -8.5)], BLUE, 1.2);
                g.line(&[(3.5, -10.5), (6.0, -8.5), (3.5, -6.5)], BLUE, 1.2);
            } else {
                g.line(&[(-11.0, 0.0), (11.0, 0.0)], RED, 1.4);
                g.line(&[(10.5, -5.0), (10.5, 5.0)], BLUE, 1.2);
                g.line(&[(8.5, 2.5), (10.5, 5.0), (12.5, 2.5)], BLUE, 1.2);
            }
        }
        Icon::CopyAlong => {
            let curve: Vec<(f32, f32)> = (0..=14)
                .map(|i| {
                    let t = i as f32 / 14.0;
                    (-9.0 + 18.0 * t, 7.0 - 14.0 * t * t)
                })
                .collect();
            g.line(&curve, BLUE, 1.2);
            for t in [0.0f32, 0.5, 1.0] {
                g.ring(-9.0 + 18.0 * t, 7.0 - 14.0 * t * t, 2.4, YELLOW, 1.3);
            }
        }
        Icon::Nest => {
            g.boxed(-9.0, -9.0, 9.0, 9.0, BLUE, 1.2);
            g.filled(-7.0, -7.0, -1.0, -1.0, SKY);
            g.filled(1.0, -7.0, 7.0, -3.0, YELLOW);
            g.filled(-7.0, 1.0, 2.0, 7.0, YELLOW);
            g.filled(4.0, -1.0, 7.0, 7.0, SKY);
        }
        // arrange_icons is only called for its own icons: any other draws nothing.
        _ => {}
    }
}

/// Groups and pieces.
pub(super) fn piece_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::Group => {
            // Two shapes held inside one frame.
            g.boxed(-10.0, -10.0, 10.0, 10.0, YELLOW, 1.2);
            g.boxed(-7.0, -7.0, -0.5, -0.5, BLUE, 1.4);
            g.ring(3.5, 3.5, 3.4, BLUE, 1.4);
        }
        Icon::Ungroup | Icon::UngroupAll => {
            // The group's frame broken open, around one shape to a side, or more when it's every level.
            g.line(&[(-10.5, -4.0), (-10.5, -10.5), (-4.0, -10.5)], RED, 1.5);
            g.line(&[(4.0, -10.5), (10.5, -10.5), (10.5, -4.0)], RED, 1.5);
            g.line(&[(10.5, 4.0), (10.5, 10.5), (4.0, 10.5)], RED, 1.5);
            g.line(&[(-4.0, 10.5), (-10.5, 10.5), (-10.5, 4.0)], RED, 1.5);
            if icon == Icon::Ungroup {
                g.boxed(-7.0, -7.0, -0.5, -0.5, BLUE, 1.4);
                g.ring(3.5, 3.5, 3.4, BLUE, 1.4);
            } else {
                g.boxed(-7.0, -7.0, -2.0, -2.0, BLUE, 1.3);
                g.ring(4.5, -4.5, 2.5, BLUE, 1.3);
                g.ring(-4.5, 4.5, 2.5, BLUE, 1.3);
                g.boxed(2.0, 2.0, 7.0, 7.0, BLUE, 1.3);
            }
        }
        Icon::MakePiece => {
            g.boxed(-10.0, -4.0, 8.0, 10.0, TEAL, 1.4);
            g.ring(-5.0, 3.0, 2.0, BLUE, 1.2);
            g.ring(3.0, 3.0, 2.0, BLUE, 1.2);
            g.line(&[(7.5, -11.0), (7.5, -3.0)], YELLOW, 1.8);
            g.line(&[(3.5, -7.0), (11.5, -7.0)], YELLOW, 1.8);
        }
        Icon::SelectPiece => {
            g.boxed(-11.0, -10.0, 7.0, 4.0, TEAL, 1.4);
            g.ring(-6.5, -3.0, 2.0, BLUE, 1.2);
            g.ring(1.5, -3.0, 2.0, BLUE, 1.2);
            g.fill(&[(1.0, 0.0), (9.0, 7.5), (4.5, 8.0)], PAPER);
            g.closed(&[(1.0, 0.0), (9.5, 7.0), (6.0, 7.5), (8.0, 11.0), (6.0, 12.0), (4.0, 8.5), (1.5, 10.5)], BLACK, 1.1);
        }
        Icon::AdjustPiece => {
            g.boxed(-11.0, -8.0, 11.0, 8.0, TEAL, 1.4);
            g.ring(-5.5, 0.0, 2.2, BLUE, 1.2);
            // The one shape moving on its own, with arrows out of it.
            g.ring(4.0, 0.0, 2.4, RED, 1.5);
            g.line(&[(4.0, -6.0), (4.0, -3.4)], RED, 1.3);
            g.line(&[(4.0, 3.4), (4.0, 6.0)], RED, 1.3);
            g.line(&[(-1.5, 0.0), (0.6, 0.0)], RED, 1.3);
            g.line(&[(7.4, 0.0), (9.5, 0.0)], RED, 1.3);
        }
        Icon::ReleasePiece => {
            // The piece's outline broken open.
            g.line(&[(-10.5, -2.5), (-10.5, -8.0), (-4.5, -8.0)], TEAL, 1.5);
            g.line(&[(4.5, -8.0), (10.5, -8.0), (10.5, -2.5)], TEAL, 1.5);
            g.line(&[(10.5, 2.5), (10.5, 8.0), (4.5, 8.0)], TEAL, 1.5);
            g.line(&[(-4.5, 8.0), (-10.5, 8.0), (-10.5, 2.5)], TEAL, 1.5);
            g.ring(-4.0, 0.0, 2.2, BLUE, 1.2);
            g.ring(4.0, 0.0, 2.2, BLUE, 1.2);
        }
        // piece_icons is only called for its own icons: any other draws nothing.
        _ => {}
    }
}
