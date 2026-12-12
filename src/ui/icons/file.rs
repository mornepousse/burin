//! The icons of files: new, open, save, import, export, the machine, the job.

use super::{Ctx, Icon, BLACK, BLUE, INK, SLATE, SLATE_EDGE, TEAL, WOOD, WOOD_DARK, YELLOW};
use egui::Color32;

/// The file icons: new, open, save, import and export.
pub(super) fn file_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::New | Icon::Doc => {
            let page = [(-7.0, -9.0), (2.0, -9.0), (7.0, -4.0), (7.0, 9.0), (-7.0, 9.0)];
            g.fill(&page, SLATE);
            g.closed(&page, SLATE_EDGE, 1.1);
            if icon == Icon::New {
                g.p.circle_filled(g.at(4.0, 5.0), 5.0 * g.s, g.tone(TEAL));
                g.line(&[(1.5, 5.0), (6.5, 5.0)], INK, 1.6);
                g.line(&[(4.0, 2.5), (4.0, 7.5)], INK, 1.6);
            } else {
                for y in [-3.0, 0.5, 4.0] {
                    g.line(&[(-4.0, y), (4.0, y)], TEAL, 1.0);
                }
            }
        }
        Icon::Open | Icon::Folder => {
            // A tray with what's in it coming up and out.
            g.line(&[(-9.0, 1.0), (-9.0, 8.0), (9.0, 8.0), (9.0, 1.0)], SLATE_EDGE, 1.8);
            g.soft(&[(-9.0, 3.0), (9.0, 3.0), (9.0, 8.0), (-9.0, 8.0)], TEAL);
            g.line(&[(0.0, 4.0), (0.0, -8.0)], TEAL, 2.0);
            g.line(&[(-4.0, -4.0), (0.0, -8.5), (4.0, -4.0)], TEAL, 2.0);
        }
        Icon::Save | Icon::SaveTp => {
            // Down into a tray.
            g.line(&[(-9.0, 1.0), (-9.0, 8.0), (9.0, 8.0), (9.0, 1.0)], SLATE_EDGE, 1.8);
            g.soft(&[(-9.0, 3.0), (9.0, 3.0), (9.0, 8.0), (-9.0, 8.0)], TEAL);
            g.line(&[(0.0, -9.0), (0.0, 3.5)], TEAL, 2.0);
            g.line(&[(-4.0, -0.5), (0.0, 4.0), (4.0, -0.5)], TEAL, 2.0);
            if icon == Icon::SaveTp {
                g.line(&[(-7.0, 11.0), (-3.0, 9.5), (1.0, 11.0), (5.0, 9.5)], BLACK, 1.0);
            }
        }
        Icon::Import => {
            // In from the side, into the tray.
            g.line(&[(-9.0, 1.0), (-9.0, 8.0), (9.0, 8.0), (9.0, 1.0)], SLATE_EDGE, 1.8);
            g.line(&[(9.0, -8.0), (1.0, -8.0), (1.0, 4.0)], TEAL, 2.0);
            g.line(&[(-2.5, 0.5), (1.0, 4.5), (4.5, 0.5)], TEAL, 2.0);
        }
        Icon::Export => {
            // Up out of the tray and away to the side.
            g.line(&[(-9.0, 1.0), (-9.0, 8.0), (9.0, 8.0), (9.0, 1.0)], SLATE_EDGE, 1.8);
            g.line(&[(-1.0, 4.0), (-1.0, -6.0), (8.0, -6.0)], TEAL, 2.0);
            g.line(&[(4.5, -9.5), (8.5, -6.0), (4.5, -2.5)], TEAL, 2.0);
        }
        Icon::Machine => {
            // A gantry machine: its table, the bridge on two legs and the spindle hanging down.
            g.filled(-10.0, 6.0, 10.0, 9.0, SLATE_EDGE);
            g.filled(-9.0, -8.0, -6.5, 6.0, SLATE);
            g.filled(6.5, -8.0, 9.0, 6.0, SLATE);
            g.filled(-9.0, -9.0, 9.0, -6.0, TEAL);
            g.filled(-2.0, -6.0, 2.0, 0.0, SLATE_EDGE);
            g.line(&[(0.0, 0.0), (0.0, 4.0)], TEAL, 1.4);
        }
        Icon::ReliefPicture => {
            g.filled(-9.0, -8.0, 9.0, 8.0, Color32::from_rgb(70, 92, 110));
            let hill: Vec<(f32, f32)> = (0..=14)
                .map(|i| {
                    let t = i as f32 / 14.0;
                    (-9.0 + 18.0 * t, 6.0 - 11.0 * (std::f32::consts::PI * t).sin().powi(2))
                })
                .collect();
            g.line(&hill, YELLOW, 1.6);
            g.boxed(-9.0, -8.0, 9.0, 8.0, BLUE, 1.2);
        }
        Icon::ImportModel => {
            g.fill(&[(-8.0, -3.0), (0.0, -8.0), (8.0, -3.0), (0.0, 2.0)], WOOD);
            g.fill(&[(-8.0, -3.0), (0.0, 2.0), (0.0, 9.0), (-8.0, 4.0)], WOOD_DARK);
            g.fill(&[(8.0, -3.0), (0.0, 2.0), (0.0, 9.0), (8.0, 4.0)], Color32::from_rgb(160, 118, 72));
            g.line(&[(-8.0, -3.0), (0.0, -8.0), (8.0, -3.0), (8.0, 4.0), (0.0, 9.0), (-8.0, 4.0), (-8.0, -3.0)], BLUE, 1.1);
        }
        Icon::JobSetup => {
            g.fill(&[(-9.0, 7.0), (-3.0, -6.0), (10.0, -6.0), (4.0, 7.0)], Color32::from_rgb(196, 150, 96));
            g.line(&[(-9.0, 7.0), (-3.0, -6.0), (10.0, -6.0), (4.0, 7.0), (-9.0, 7.0)], BLUE, 1.2);
            g.p.circle_filled(g.at(-9.0, 7.0), 2.6 * g.s, g.tone(Color32::from_rgb(230, 40, 30)));
        }
        Icon::Sample => {
            g.p.circle_filled(g.c, 9.0 * g.s, g.tone(Color32::from_gray(45)));
            g.fill(&[(-5.0, 3.0), (3.0, -6.0), (5.0, -4.0), (-3.0, 5.0)], Color32::from_gray(220));
        }
        // file_icons is only called for its own icons: any other draws nothing.
        _ => {}
    }
}
