//! The icons of what a code can say: a web address, a Wi-Fi network, a person...

use super::{Ctx, Icon, BLACK, SLATE_EDGE, TEAL};

pub(super) fn content_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::WebAddress => {
            g.ring(0.0, 0.0, 9.0, BLACK, 1.3);
            g.line(&[(-9.0, 0.0), (9.0, 0.0)], BLACK, 1.0);
            let side = |x: f32| [(0.0, -9.0), (x * 0.8, -5.0), (x, 0.0), (x * 0.8, 5.0), (0.0, 9.0)];
            g.line(&side(4.5), TEAL, 1.3);
            g.line(&side(-4.5), TEAL, 1.3);
        }
        Icon::Wifi => {
            for (r, col) in [(3.5, TEAL), (8.0, BLACK), (12.5, BLACK)] {
                let bow = |k: i32| (k as f32 * 9.0).to_radians();
                let pts: Vec<(f32, f32)> = (-5..=5).map(|k| (r * bow(k).sin(), 7.0 - r * bow(k).cos())).collect();
                g.line(&pts, col, 1.8);
            }
            g.p.circle_filled(g.at(0.0, 7.0), 1.8 * g.s, g.tone(TEAL));
        }
        Icon::Contact => {
            g.p.circle_filled(g.at(0.0, -4.0), 4.2 * g.s, g.tone(TEAL));
            g.closed(&[(-8.0, 9.0), (-7.0, 4.5), (-3.5, 2.0), (3.5, 2.0), (7.0, 4.5), (8.0, 9.0)], BLACK, 1.5);
        }
        Icon::Phone => {
            g.boxed(-5.0, -9.5, 5.0, 9.5, BLACK, 1.4);
            g.filled(-3.5, -7.5, 3.5, 5.0, SLATE_EDGE);
            g.p.circle_filled(g.at(0.0, 7.2), 1.2 * g.s, g.tone(TEAL));
        }
        Icon::TextMessage => {
            g.closed(&[(-9.0, -7.0), (9.0, -7.0), (9.0, 4.0), (0.0, 4.0), (-5.0, 8.5), (-5.0, 4.0), (-9.0, 4.0)], BLACK, 1.4);
            g.line(&[(-5.5, -3.0), (5.5, -3.0)], TEAL, 1.3);
            g.line(&[(-5.5, 0.5), (2.0, 0.5)], TEAL, 1.3);
        }
        Icon::Mail => {
            g.boxed(-9.0, -6.5, 9.0, 6.5, BLACK, 1.4);
            g.line(&[(-8.5, -6.0), (0.0, 1.0), (8.5, -6.0)], TEAL, 1.4);
        }
        Icon::PlaceOnEarth => {
            g.closed(&[(0.0, 9.5), (-6.0, -0.5), (-5.0, -6.0), (0.0, -9.0), (5.0, -6.0), (6.0, -0.5)], BLACK, 1.5);
            g.p.circle_filled(g.at(0.0, -3.0), 2.4 * g.s, g.tone(TEAL));
        }
        Icon::Event => {
            g.boxed(-8.5, -7.0, 8.5, 8.5, BLACK, 1.4);
            g.filled(-8.5, -7.0, 8.5, -3.0, TEAL);
            for (x, y) in [(-6.0, -0.5), (-1.0, -0.5), (4.0, -0.5), (-6.0, 4.0), (-1.0, 4.0)] {
                g.filled(x, y, x + 2.4, y + 2.4, SLATE_EDGE);
            }
        }
        Icon::Payment => {
            let curve: Vec<(f32, f32)> =
                (-13..=13).map(|k| ((k as f32 * 10.0).to_radians(), 8.0)).map(|(a, r)| (2.0 - r * a.cos(), r * a.sin())).collect();
            g.line(&curve, BLACK, 1.6);
            g.line(&[(-9.0, -2.0), (3.0, -2.0)], TEAL, 1.5);
            g.line(&[(-9.0, 2.0), (2.0, 2.0)], TEAL, 1.5);
        }
        // content_icons is only called for its own icons: any other draws nothing.
        _ => {}
    }
}
