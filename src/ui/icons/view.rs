//! The icons of the views: snapping, zoom, what is shown, the sides, and playing the preview.

use super::{Ctx, Icon, BLACK, BLUE, RED, SKY, WOOD, YELLOW};
use egui::{Align2, Color32, FontId};

/// Snapping, zooming, windows and the 3D views.
pub(super) fn view_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::Snap => {
            g.boxed(-9.0, -9.0, 9.0, 9.0, BLUE, 1.4);
            g.line(&[(-5.0, 5.0), (5.0, -5.0)], BLUE, 1.2);
            g.line(&[(0.0, -5.0), (5.0, -5.0), (5.0, 0.0)], BLUE, 1.2);
        }
        Icon::SnapObjects => {
            g.boxed(-9.0, -9.0, 9.0, 9.0, BLUE, 1.4);
            g.word("A", 12.0, BLUE);
            g.filled(-8.0, -8.0, -3.0, -3.0, SKY);
        }
        Icon::Grid => {
            for i in 0..5 {
                let o = -9.0 + i as f32 * 4.5;
                g.line(&[(o, -9.0), (o, 9.0)], BLACK, 1.2);
                g.line(&[(-9.0, o), (9.0, o)], BLACK, 1.2);
            }
        }
        Icon::Pan => {
            g.line(&[(-10.0, 0.0), (10.0, 0.0)], BLUE, 1.7);
            g.line(&[(0.0, -10.0), (0.0, 10.0)], BLUE, 1.7);
            for pts in [
                [(-10.0, 0.0), (-6.0, -3.0), (-6.0, 3.0)],
                [(10.0, 0.0), (6.0, -3.0), (6.0, 3.0)],
                [(0.0, -10.0), (-3.0, -6.0), (3.0, -6.0)],
                [(0.0, 10.0), (-3.0, 6.0), (3.0, 6.0)],
            ] {
                g.fill(&pts, BLUE);
            }
        }
        Icon::ZoomBox | Icon::ZoomFit | Icon::ZoomSel => {
            g.boxed(-9.0, -9.0, 9.0, 9.0, BLUE, 1.3);
            g.p.circle_filled(g.at(0.0, 0.0), 5.5 * g.s, g.tone(Color32::from_rgb(215, 225, 245)));
            g.ring(0.0, 0.0, 5.5, Color32::from_gray(200), 1.3);
            g.line(&[(4.0, 4.0), (9.0, 9.0)], Color32::from_gray(200), 2.0);
            if icon == Icon::ZoomSel {
                g.ring(0.0, 0.0, 2.2, Color32::from_rgb(190, 50, 190), 1.2);
            }
        }
        Icon::ShowVectors => {
            g.filled(-9.0, -9.0, 9.0, 9.0, Color32::from_rgb(70, 110, 220));
            g.closed(&[(0.0, -7.0), (7.0, 0.0), (0.0, 7.0), (-7.0, 0.0)], YELLOW, 2.0);
        }
        Icon::ShowPaths => {
            for i in 0..3 {
                let o = i as f32 * 4.0 - 4.0;
                g.line(&[(-8.0 + o, 5.0), (o, -5.0), (8.0 + o, -5.0)], BLUE, 1.2);
            }
        }
        Icon::ShowModel => {
            g.p.circle_filled(g.c, 8.0 * g.s, g.tone(Color32::from_rgb(170, 215, 170)));
            g.p.circle_filled(g.at(0.0, 1.0), 3.5 * g.s, g.tone(Color32::from_rgb(70, 140, 80)));
        }
        // The side being worked on: a block with its number, the bottom one orange.
        Icon::SideTop | Icon::SideBottom => {
            let (col, t) = if icon == Icon::SideTop { (WOOD, "1") } else { (Color32::from_rgb(0xED, 0xC2, 0x64), "2") };
            g.fill(&[(-9.0, -7.0), (9.0, -7.0), (9.0, 7.0), (-9.0, 7.0)], col);
            g.p.text(g.at(0.0, 0.0), Align2::CENTER_CENTER, t, FontId::proportional(13.0 * g.s), g.tone(BLACK));
        }
        // Two windows, the one in use filled: side by side, or one above the other.
        Icon::TileSide => {
            g.boxed(-10.0, -8.0, 10.0, 8.0, Color32::from_gray(190), 1.0);
            g.filled(-10.0, -8.0, -1.0, 8.0, Color32::from_rgb(120, 150, 210));
            g.line(&[(0.0, -8.0), (0.0, 8.0)], Color32::from_gray(190), 1.0);
        }
        Icon::TileStacked => {
            g.boxed(-10.0, -8.0, 10.0, 8.0, Color32::from_gray(190), 1.0);
            g.filled(-10.0, -8.0, 10.0, -1.0, Color32::from_rgb(120, 150, 210));
            g.line(&[(-10.0, 0.0), (10.0, 0.0)], Color32::from_gray(190), 1.0);
        }
        Icon::ViewFit => {
            g.boxed(-9.0, -9.0, 9.0, 9.0, BLACK, 1.5);
            g.boxed(-4.0, -4.0, 4.0, 4.0, BLACK, 1.2);
        }
        Icon::ViewFlat => {
            g.boxed(-9.0, -4.0, 4.0, 9.0, BLACK, 1.4);
            g.line(&[(-9.0, -4.0), (-4.0, -9.0), (9.0, -9.0), (9.0, 4.0), (4.0, 9.0)], BLACK, 1.4);
            g.line(&[(4.0, -4.0), (9.0, -9.0)], BLACK, 1.4);
        }
        Icon::ViewIso | Icon::ViewZ | Icon::ViewX | Icon::ViewY => {
            g.line(&[(-4.0, 6.0), (-4.0, -8.0)], Color32::from_rgb(40, 140, 60), 1.4);
            g.line(&[(-4.0, 6.0), (8.0, 8.0)], Color32::from_rgb(40, 60, 210), 1.4);
            g.line(&[(-4.0, 6.0), (-9.0, 9.0)], RED, 1.4);
            let t = match icon {
                Icon::ViewZ => "Z",
                Icon::ViewX => "X",
                Icon::ViewY => "Y",
                _ => "",
            };
            g.p.text(g.at(3.0, -4.0), Align2::CENTER_CENTER, t, FontId::proportional(14.0 * g.s), g.tone(BLACK));
        }
        Icon::SnapShapes => {
            g.line(&[(-8.0, 7.0), (7.0, -8.0)], BLUE, 1.3);
            g.boxed(-3.0, -3.0, 3.0, 3.0, YELLOW, 1.6);
        }
        // view_icons is only called for its own icons: any other draws nothing.
        _ => {}
    }
}

/// The simulation controls.
pub(super) fn playback_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::Play => g.fill(&[(-5.0, -8.0), (7.0, 0.0), (-5.0, 8.0)], BLUE),
        Icon::Pause => {
            g.filled(-6.0, -8.0, -2.0, 8.0, BLUE);
            g.filled(2.0, -8.0, 6.0, 8.0, BLUE);
        }
        Icon::Step => {
            g.fill(&[(-6.0, -8.0), (4.0, 0.0), (-6.0, 8.0)], BLUE);
            g.filled(4.0, -8.0, 7.0, 8.0, BLUE);
        }
        Icon::End => {
            g.fill(&[(-9.0, -8.0), (-1.0, 0.0), (-9.0, 8.0)], BLUE);
            g.fill(&[(-1.0, -8.0), (6.0, 0.0), (-1.0, 8.0)], BLUE);
            g.filled(6.0, -8.0, 9.0, 8.0, BLUE);
        }
        Icon::Rewind => {
            g.filled(-8.0, -8.0, 8.0, -5.0, BLUE);
            g.fill(&[(0.0, -3.0), (8.0, 7.0), (-8.0, 7.0)], BLUE);
        }
        // playback_icons is only called for its own icons: any other draws nothing.
        _ => {}
    }
}
