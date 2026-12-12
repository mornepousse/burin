//! The icons of work on points and lines: nodes, join, weld, offset, trim, fillet.

use super::{Ctx, Icon, BLACK, BLUE, PAPER, RED, SKY, TEAL, YELLOW};

/// Node editing and shape operations.
pub(super) fn node_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::NodeSharp => {
            // Two straight lines meeting at a corner point.
            g.line(&[(-10.0, 7.0), (0.0, -5.0), (10.0, 7.0)], TEAL, 2.0);
            g.filled(-2.6, -7.6, 2.6, -2.4, BLACK);
        }
        Icon::NodeSmooth | Icon::NodeSmart => {
            // A hump with its point on top, its two handles in line.
            let hump: Vec<(f32, f32)> = (0..=20)
                .map(|i| {
                    let t = i as f32 / 20.0;
                    (-10.0 + 20.0 * t, 7.0 - 12.0 * (std::f32::consts::PI * t).sin())
                })
                .collect();
            g.line(&hump, TEAL, 2.0);
            g.line(&[(-8.0, -5.0), (8.0, -5.0)], BLACK, 0.9);
            for x in [-8.0, 8.0] {
                g.p.circle_stroke(g.at(x, -5.0), 1.6 * g.s, g.stroke(BLACK, 0.9));
            }
            if icon == Icon::NodeSmart {
                // Set by itself: the point drawn as a diamond, with a spark beside it.
                g.fill(&[(0.0, -8.0), (3.0, -5.0), (0.0, -2.0), (-3.0, -5.0)], BLACK);
                g.line(&[(7.0, 4.0), (7.0, 10.0)], YELLOW, 1.2);
                g.line(&[(4.0, 7.0), (10.0, 7.0)], YELLOW, 1.2);
            } else {
                g.p.circle_filled(g.at(0.0, -5.0), 2.6 * g.s, g.tone(BLACK));
            }
        }
        Icon::Select => {
            g.fill(&[(-5.0, -10.0), (6.0, 2.0), (1.0, 2.0)], PAPER);
            g.fill(&[(-5.0, -10.0), (1.0, 2.0), (-5.0, 6.0)], PAPER);
            g.closed(&[(-5.0, -10.0), (6.0, 2.0), (1.0, 2.0), (4.0, 8.0), (1.0, 10.0), (-2.0, 3.0), (-5.0, 6.0)], BLACK, 1.1);
        }
        Icon::Nodes => {
            g.line(&[(-8.0, 6.0), (0.0, -7.0), (8.0, 6.0)], RED, 1.3);
            for (x, y) in [(-8.0, 6.0), (0.0, -7.0), (8.0, 6.0)] {
                g.filled(x - 2.0, y - 2.0, x + 2.0, y + 2.0, YELLOW);
                g.boxed(x - 2.0, y - 2.0, x + 2.0, y + 2.0, BLACK, 0.8);
            }
        }
        Icon::Join => {
            g.line(&[(-9.0, 6.0), (-3.0, 0.0)], BLUE, 1.6);
            g.line(&[(3.0, 0.0), (9.0, -6.0)], BLUE, 1.6);
            g.line(&[(-3.0, 0.0), (3.0, 0.0)], RED, 1.6);
            g.dot(-3.0, 0.0, YELLOW);
            g.dot(3.0, 0.0, YELLOW);
        }
        Icon::Close => {
            g.line(&[(-8.0, 8.0), (-8.0, -8.0), (8.0, -8.0), (8.0, 8.0)], BLUE, 1.6);
            g.line(&[(-8.0, 8.0), (8.0, 8.0)], RED, 1.6);
        }
        Icon::Weld => {
            let a: Vec<(f32, f32)> = (0..=26)
                .map(|i| {
                    let t = std::f32::consts::TAU * (0.14 + 0.72 * i as f32 / 26.0);
                    (-3.0 + 6.5 * t.cos(), 6.5 * t.sin())
                })
                .collect();
            let b: Vec<(f32, f32)> = (0..=26)
                .map(|i| {
                    let t = std::f32::consts::TAU * (0.64 + 0.72 * i as f32 / 26.0);
                    (3.0 + 6.5 * t.cos(), 6.5 * t.sin())
                })
                .collect();
            g.line(&a, BLUE, 1.5);
            g.line(&b, BLUE, 1.5);
        }
        Icon::Subtract => {
            g.ring(-3.0, 0.0, 6.5, BLUE, 1.5);
            g.ring(4.0, 0.0, 6.5, RED, 1.1);
        }
        Icon::Intersect => {
            g.ring(-3.0, 0.0, 6.5, SKY, 1.0);
            g.ring(3.0, 0.0, 6.5, SKY, 1.0);
            g.filled(-2.5, -3.0, 2.5, 3.0, BLUE);
        }
        Icon::Offset => {
            g.boxed(-10.0, -10.0, 10.0, 10.0, RED, 1.2);
            g.boxed(-5.0, -5.0, 5.0, 5.0, BLUE, 1.5);
        }
        Icon::Trim => {
            g.ring(-5.0, 7.0, 2.6, BLACK, 1.2);
            g.ring(5.0, 7.0, 2.6, BLACK, 1.2);
            g.line(&[(-3.5, 5.0), (6.0, -9.0)], BLACK, 1.3);
            g.line(&[(3.5, 5.0), (-6.0, -9.0)], BLACK, 1.3);
            g.line(&[(-10.0, -1.0), (10.0, -1.0)], RED, 1.1);
        }
        Icon::Fillet => {
            let arc: Vec<(f32, f32)> = (0..=10)
                .map(|i| {
                    let a = std::f32::consts::FRAC_PI_2 * i as f32 / 10.0;
                    (-8.0 + 8.0 * (1.0 - a.sin()), -8.0 + 8.0 * (1.0 - a.cos()))
                })
                .collect();
            g.line(&arc, RED, 1.8);
            g.line(&[(-8.0, 0.0), (-8.0, 9.0)], BLUE, 1.6);
            g.line(&[(0.0, -8.0), (9.0, -8.0)], BLUE, 1.6);
        }
        Icon::Smooth => {
            // Straight steps, and the curve they stand for.
            let hump = |x: f32, high: f32| (x, 7.0 - high * (std::f32::consts::FRAC_PI_2 * (x + 10.0) / 10.0).sin());
            let steps: Vec<(f32, f32)> = (0..=4).map(|i| hump(-10.0 + 5.0 * i as f32, 8.0)).collect();
            g.line(&steps, BLACK, 1.0);
            let curve: Vec<(f32, f32)> = (0..=20).map(|i| hump(-10.0 + i as f32, 15.0)).collect();
            g.line(&curve, TEAL, 2.2);
        }
        Icon::Distort => {
            // A grid bent into a wave.
            let bend = |x: f32, y: f32| (x, y + 2.5 * (std::f32::consts::PI * (x + 9.0) / 9.0).sin());
            for k in 0..4 {
                let y = -7.5 + k as f32 * 5.0;
                let row: Vec<(f32, f32)> = (0..=12).map(|i| bend(-9.0 + 1.5 * i as f32, y)).collect();
                g.line(&row, TEAL, if k == 0 || k == 3 { 1.4 } else { 0.8 });
            }
            for k in 0..4 {
                let x = -9.0 + k as f32 * 6.0;
                let col: Vec<(f32, f32)> = (0..=6).map(|i| bend(x, -7.5 + 2.5 * i as f32)).collect();
                g.line(&col, TEAL, if k == 0 || k == 3 { 1.4 } else { 0.8 });
            }
            let (a, b) = (bend(-9.0, -7.5), bend(9.0, 7.5));
            g.handle(a.0, a.1);
            g.handle(b.0, b.1);
        }
        // node_icons is only called for its own icons: any other draws nothing.
        _ => {}
    }
}
