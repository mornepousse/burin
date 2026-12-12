//! The icons of the drawing's constraints.

use super::{Ctx, Icon, BLACK, BLUE, SKY, TEAL, YELLOW};
use egui::{Align2, FontId};

/// The sketch constraints.
pub(super) fn constraint_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::RAngle => {
            // Two lines from a point, and the arc of the angle between them.
            g.line(&[(-9.0, 8.0), (10.0, 8.0)], TEAL, 2.0);
            g.line(&[(-9.0, 8.0), (6.0, -8.0)], TEAL, 2.0);
            let arc: Vec<(f32, f32)> = (0..=10)
                .map(|k| {
                    let a = (k as f32 / 10.0) * 46.8_f32.to_radians();
                    (-9.0 + 10.0 * a.cos(), 8.0 - 10.0 * a.sin())
                })
                .collect();
            g.line(&arc, BLACK, 1.3);
        }
        Icon::RDimension => {
            g.line(&[(-9.0, 6.0), (9.0, 6.0)], YELLOW, 1.4);
            g.line(&[(-9.0, 2.0), (-9.0, 9.0)], BLACK, 1.2);
            g.line(&[(9.0, 2.0), (9.0, 9.0)], BLACK, 1.2);
            g.line(&[(-5.0, 4.0), (-9.0, 6.0), (-5.0, 8.0)], YELLOW, 1.1);
            g.line(&[(5.0, 4.0), (9.0, 6.0), (5.0, 8.0)], YELLOW, 1.1);
            g.p.text(g.at(0.0, -4.0), Align2::CENTER_CENTER, "1.5", FontId::proportional(10.0 * g.s), g.tone(BLACK));
        }
        Icon::RCoincident => {
            g.line(&[(-9.0, 7.0), (0.0, 0.0)], BLUE, 1.5);
            g.line(&[(9.0, 7.0), (0.0, 0.0)], BLUE, 1.5);
            g.p.circle_filled(g.at(0.0, 0.0), 3.0 * g.s, g.tone(YELLOW));
        }
        Icon::RHorizontal => {
            g.line(&[(-9.0, 0.0), (9.0, 0.0)], BLUE, 2.0);
            g.dot(-9.0, 0.0, YELLOW);
            g.dot(9.0, 0.0, YELLOW);
        }
        Icon::RVertical => {
            g.line(&[(0.0, -9.0), (0.0, 9.0)], BLUE, 2.0);
            g.dot(0.0, -9.0, YELLOW);
            g.dot(0.0, 9.0, YELLOW);
        }
        Icon::RParallel => {
            g.line(&[(-7.0, 7.0), (3.0, -8.0)], BLUE, 1.8);
            g.line(&[(-1.0, 8.0), (8.0, -7.0)], YELLOW, 1.8);
        }
        Icon::RPerpendicular => {
            g.line(&[(-9.0, 8.0), (9.0, 8.0)], BLUE, 1.8);
            g.line(&[(0.0, 8.0), (0.0, -9.0)], YELLOW, 1.8);
            g.line(&[(0.0, 3.0), (5.0, 3.0), (5.0, 8.0)], BLACK, 1.0);
        }
        Icon::REqual => {
            g.line(&[(-8.0, -3.0), (8.0, -3.0)], YELLOW, 2.2);
            g.line(&[(-8.0, 3.0), (8.0, 3.0)], YELLOW, 2.2);
        }
        Icon::RCollinear => {
            g.line(&[(-10.0, 7.0), (-2.0, 1.5)], BLUE, 2.0);
            g.line(&[(2.0, -1.5), (10.0, -7.0)], YELLOW, 2.0);
        }
        Icon::RTangent => {
            g.ring(0.0, 2.0, 6.0, BLUE, 1.5);
            g.line(&[(-10.0, -4.0), (10.0, -4.0)], YELLOW, 1.7);
        }
        Icon::RConcentric => {
            g.ring(0.0, 0.0, 8.5, BLUE, 1.4);
            g.ring(0.0, 0.0, 4.5, YELLOW, 1.4);
            g.p.circle_filled(g.c, 1.3 * g.s, g.tone(BLACK));
        }
        Icon::RMidpoint => {
            g.line(&[(-10.0, 4.0), (10.0, 4.0)], BLUE, 1.8);
            g.dot(-10.0, 4.0, BLUE);
            g.dot(10.0, 4.0, BLUE);
            g.p.circle_filled(g.at(0.0, 4.0), 3.0 * g.s, g.tone(YELLOW));
            g.line(&[(0.0, -8.0), (0.0, 0.0)], BLACK, 1.0);
        }
        Icon::RPointOn => {
            g.line(&[(-10.0, 7.0), (10.0, -7.0)], BLUE, 1.8);
            g.p.circle_filled(g.at(3.0, -2.0), 3.0 * g.s, g.tone(YELLOW));
        }
        Icon::RSymmetric => {
            g.line(&[(0.0, -10.0), (0.0, 10.0)], BLACK, 1.1);
            g.dot(-7.0, 0.0, YELLOW);
            g.dot(7.0, 0.0, YELLOW);
            g.line(&[(-4.0, -3.0), (-7.0, 0.0), (-4.0, 3.0)], BLUE, 1.1);
            g.line(&[(4.0, -3.0), (7.0, 0.0), (4.0, 3.0)], BLUE, 1.1);
        }
        Icon::RFixed => {
            g.filled(-6.0, -1.0, 6.0, 8.0, YELLOW);
            let top: Vec<(f32, f32)> = (0..=10)
                .map(|i| {
                    let a = std::f32::consts::PI * i as f32 / 10.0;
                    (4.0 * a.cos(), -3.0 - 5.0 * a.sin())
                })
                .collect();
            g.line(&top, BLACK, 1.4);
        }
        Icon::RConstruction => {
            for x in [-10.0f32, -4.0, 2.0, 8.0] {
                g.line(&[(x, 5.0 - x * 0.8), (x + 3.5, 5.0 - (x + 3.5) * 0.8)], YELLOW, 1.8);
            }
        }
        Icon::Constraint => {
            g.line(&[(-8.0, 7.0), (8.0, 7.0)], BLUE, 1.5);
            g.line(&[(-8.0, 7.0), (-8.0, -8.0)], BLUE, 1.5);
            g.boxed(-8.0, 3.0, -4.0, 7.0, YELLOW, 1.2);
            g.ring(4.0, -3.0, 4.0, SKY, 1.3);
            g.dot(4.0, -3.0, YELLOW);
        }
        // constraint_icons is only called for its own icons: any other draws nothing.
        _ => {}
    }
}
