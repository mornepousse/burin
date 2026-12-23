//! The icons of editing: clipboard, undo, delete, layers, eyes and locks.

use super::{Ctx, Icon, BLACK, BLUE, PAPER, RED, SKY, SLATE, SLATE_EDGE, TEAL, YELLOW};
use egui::{Color32, StrokeKind};

/// Selecting, clipboard and the list tools.
pub(super) fn edit_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::SelectAll => {
            g.boxed(-8.0, -8.0, 8.0, 8.0, BLUE, 1.0);
            g.filled(-4.0, -4.0, 4.0, 4.0, BLACK);
            for (x, y) in [(-8.0, -8.0), (8.0, -8.0), (-8.0, 8.0), (8.0, 8.0)] {
                g.dot(x, y, BLACK);
            }
        }
        Icon::Cut => {
            g.line(&[(-5.0, -9.0), (4.0, 4.0)], Color32::from_gray(190), 1.5);
            g.line(&[(5.0, -9.0), (-4.0, 4.0)], Color32::from_gray(190), 1.5);
            g.ring(-5.0, 7.0, 3.0, RED, 1.4);
            g.ring(5.0, 7.0, 3.0, RED, 1.4);
        }
        Icon::Copy | Icon::Duplicate => {
            g.p.rect_filled(g.rect_at(-9.0, -9.0, 3.0, 3.0), 2.5 * g.s, g.tone(SLATE));
            g.p.rect_stroke(g.rect_at(-9.0, -9.0, 3.0, 3.0), 2.5 * g.s, g.stroke(SLATE_EDGE, 1.2), StrokeKind::Inside);
            g.p.rect_filled(g.rect_at(-3.0, -3.0, 9.0, 9.0), 2.5 * g.s, g.wash(TEAL));
            g.p.rect_stroke(g.rect_at(-3.0, -3.0, 9.0, 9.0), 2.5 * g.s, g.stroke(TEAL, 1.5), StrokeKind::Inside);
        }
        Icon::Paste => {
            g.filled(-8.0, -7.0, 7.0, 9.0, Color32::from_rgb(190, 150, 90));
            g.filled(-3.0, -9.0, 2.0, -5.0, Color32::from_gray(110));
            g.fill(&[(-3.0, -2.0), (9.0, -2.0), (9.0, 10.0), (-3.0, 10.0)], PAPER);
            g.closed(&[(-3.0, -2.0), (9.0, -2.0), (9.0, 10.0), (-3.0, 10.0)], BLUE, 1.0);
        }
        Icon::Undo | Icon::Redo => {
            let k = if icon == Icon::Undo { 1.0 } else { -1.0 };
            let curve: Vec<(f32, f32)> = (0..=12)
                .map(|i| {
                    let a = std::f32::consts::PI * (1.1 - i as f32 / 12.0 * 1.3);
                    (k * 6.0 * a.cos(), 2.0 - 6.0 * a.sin())
                })
                .collect();
            g.line(&curve, SKY, 2.2);
            g.line(&[(k * -8.0, -5.0), (k * -6.5, 2.5), (-k, -1.0)], BLUE, 1.6);
        }
        Icon::Variables => {
            // A named value: {x} on a small card.
            g.boxed(-11.0, -8.0, 11.0, 8.0, SLATE_EDGE, 1.0);
            g.line(&[(-4.0, -6.0), (-6.0, -5.0), (-6.0, -1.0), (-8.0, 0.0), (-6.0, 1.0), (-6.0, 5.0), (-4.0, 6.0)], BLACK, 1.3);
            g.line(&[(4.0, -6.0), (6.0, -5.0), (6.0, -1.0), (8.0, 0.0), (6.0, 1.0), (6.0, 5.0), (4.0, 6.0)], BLACK, 1.3);
            g.line(&[(-2.5, -3.0), (2.5, 3.0)], TEAL, 2.0);
            g.line(&[(2.5, -3.0), (-2.5, 3.0)], TEAL, 2.0);
        }
        Icon::Delete | Icon::Trash => {
            // A bin with its lid.
            g.line(&[(-9.0, -6.0), (9.0, -6.0)], RED, 1.8);
            g.line(&[(-3.0, -6.0), (-2.0, -9.0), (2.0, -9.0), (3.0, -6.0)], RED, 1.4);
            g.closed(&[(-6.5, -4.0), (6.5, -4.0), (5.0, 9.0), (-5.0, 9.0)], RED, 1.6);
            for x in [-2.5, 2.5] {
                g.line(&[(x, -1.0), (x * 0.8, 6.0)], RED, 1.0);
            }
        }
        Icon::Layer => {
            g.closed(&[(-9.0, 3.0), (0.0, 7.0), (9.0, 3.0), (0.0, -1.0)], Color32::from_gray(200), 1.2);
            g.fill(&[(-9.0, -2.0), (0.0, -6.5), (9.0, -2.0), (0.0, 2.5)], Color32::from_gray(180));
            g.closed(&[(-9.0, -2.0), (0.0, -6.5), (9.0, -2.0), (0.0, 2.5)], Color32::from_gray(200), 1.2);
        }
        Icon::Up | Icon::Down => {
            let k = if icon == Icon::Up { 1.0 } else { -1.0 };
            let pts = [(0.0, -9.0 * k), (8.0, -k), (3.0, -k), (3.0, 8.0 * k), (-3.0, 8.0 * k), (-3.0, -k), (-8.0, -k)];
            g.closed(&pts, Color32::from_gray(190), 1.2);
        }
        Icon::Edit => {
            // Sliders, set to different places.
            for (y, k) in [(-6.0, -3.0), (0.0, 4.0), (6.0, -1.0)] {
                g.line(&[(-9.0, y), (9.0, y)], SLATE_EDGE, 1.4);
                g.p.circle_filled(g.at(k, y), 2.6 * g.s, g.tone(TEAL));
            }
        }
        Icon::Pin => {
            g.filled(-3.0, -8.0, 3.0, 2.0, Color32::from_gray(200));
            g.line(&[(-6.0, 2.0), (6.0, 2.0)], Color32::from_gray(200), 1.5);
            g.line(&[(0.0, 2.0), (0.0, 9.0)], Color32::from_gray(200), 1.5);
        }
        Icon::Collapse => {
            g.line(&[(3.0, -5.0), (-3.0, 0.0), (3.0, 5.0)], Color32::WHITE, 2.0);
        }
        Icon::CloseForm => {
            // A cross: what closes a form.
            g.line(&[(-6.0, -6.0), (6.0, 6.0)], BLACK, 2.0);
            g.line(&[(6.0, -6.0), (-6.0, 6.0)], BLACK, 2.0);
        }
        Icon::Validate => {
            g.ring(0.0, 0.0, 8.5, BLUE, 1.4);
            g.line(&[(-5.0, 0.0), (-1.0, 5.0), (6.0, -6.0)], Color32::from_rgb(110, 210, 130), 2.2);
        }
        Icon::Eye | Icon::EyeOff => {
            let on = icon == Icon::Eye;
            let lid: Vec<(f32, f32)> = (0..=16)
                .map(|i| {
                    let t = i as f32 / 16.0 * 2.0 - 1.0;
                    (t * 9.0, -5.0 * (1.0 - t * t))
                })
                .collect();
            g.line(&lid, if on { YELLOW } else { BLACK }, 1.3);
            let under: Vec<(f32, f32)> = lid.iter().map(|q| (q.0, -q.1)).collect();
            g.line(&under, if on { YELLOW } else { BLACK }, 1.3);
            if on {
                g.p.circle_filled(g.c, 2.6 * g.s, g.tone(YELLOW));
            } else {
                g.line(&[(-7.0, 7.0), (7.0, -7.0)], RED, 1.5);
            }
        }
        Icon::Locked | Icon::Unlocked => {
            g.filled(-6.0, -1.0, 6.0, 8.0, if icon == Icon::Locked { YELLOW } else { Color32::from_gray(150) });
            let shift = if icon == Icon::Locked { 0.0 } else { 7.0 };
            let top: Vec<(f32, f32)> = (0..=10)
                .map(|i| {
                    let a = std::f32::consts::PI * i as f32 / 10.0;
                    (shift + 4.0 * a.cos(), -3.0 - 5.0 * a.sin())
                })
                .collect();
            g.line(&top, Color32::from_gray(190), 1.4);
            g.line(&[(-4.0 + shift, -3.0), (-4.0 + shift, -1.0)], Color32::from_gray(190), 1.4);
            g.line(&[(4.0 + shift, -3.0), (4.0 + shift, -1.0)], Color32::from_gray(190), 1.4);
        }
        Icon::Similar => {
            for (x, y, on) in [(-6.0, -6.0, true), (6.0, -6.0, true), (-6.0, 6.0, true), (6.0, 6.0, false)] {
                g.ring(x, y, 3.6, if on { YELLOW } else { Color32::from_gray(140) }, 1.4);
            }
        }
        Icon::Bulk => {
            for (x, y) in [(-6.0, -5.0), (6.0, -5.0), (-6.0, 6.0), (6.0, 6.0)] {
                g.ring(x, y, 2.4, BLUE, 1.2);
                g.ring(x, y, 4.2, YELLOW, 1.1);
            }
        }
        // edit_icons is only called for its own icons: any other draws nothing.
        _ => {}
    }
}
