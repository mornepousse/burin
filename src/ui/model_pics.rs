//! The illustration pictures for the model, board, profile, brush and line tools.

use crate::ui::illustrations::pic_pen;
use crate::ui::theme::{self, MUTED};
use crate::ui::*;
use egui::{pos2, Color32, Rect, Shape, Stroke, StrokeKind};

/// The pictures of the 3D tools and the rest: profiles, combining, points, brushes, bits, the model's place. False for a picture of another family.
pub(crate) fn model_pic(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    board_pic(p, r, pic, c)
        || profile_pics(p, r, pic, c)
        || combine_and_point_pics(p, r, pic, c)
        || brush_pics(p, r, pic, c)
        || line_and_dimension_pics(p, r, pic, c)
        || issue_bit_z_pics(p, r, pic, c)
}

/// A board seen from the side, with a V cut down into it.
fn board_pic(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::BoardPlain | Pic::BoardPainted | Pic::BoardLaminated | Pic::BoardBacklit => {
            // The board's edge, with a V cut down into it showing what lies below the top.
            let wood = Color32::from_rgb(200, 160, 110);
            let bands: Vec<(f32, f32, Color32)> = match pic {
                Pic::BoardPainted => vec![(0.3, 0.4, Color32::from_rgb(60, 90, 170)), (0.4, 0.9, wood)],
                Pic::BoardLaminated => (0..6)
                    .map(|k| {
                        (
                            0.3 + k as f32 * 0.1,
                            0.4 + k as f32 * 0.1,
                            if k % 2 == 0 { Color32::from_rgb(230, 200, 150) } else { Color32::from_rgb(130, 85, 50) },
                        )
                    })
                    .collect(),
                _ => vec![(0.3, 0.9, wood)],
            };
            for (top, bottom, colour) in bands {
                p.rect_filled(Rect::from_two_pos(at(0.05, top), at(0.95, bottom)), 0.0, colour);
            }
            if pic == Pic::BoardBacklit {
                // A lamp below; its light comes up through the thin bottom of the cut.
                p.circle_filled(at(0.5, 0.97), 0.06 * r.width(), Color32::from_rgb(255, 225, 140));
                p.rect_filled(Rect::from_two_pos(at(0.44, 0.7), at(0.56, 0.9)), 0.0, Color32::from_rgba_unmultiplied(255, 240, 190, 200));
            }
            let notch = vec![at(0.35, 0.3), at(0.5, 0.7), at(0.65, 0.3)];
            p.add(Shape::convex_polygon(notch, theme::PANEL(), Stroke::NONE));
            rect(0.05, 0.3, 0.95, 0.9, s);
        }
        _ => return false,
    }
    true
}

/// The shapes a profile can have.
fn profile_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::ProfileRound => {
            line(&[(0.0, 0.85), (1.0, 0.85)], faint);
            arc(0.5, 0.85, 0.42, 180.0, 0.0, s);
        }
        Pic::ProfileAngular => {
            line(&[(0.0, 0.85), (1.0, 0.85)], faint);
            line(&[(0.08, 0.85), (0.5, 0.2), (0.92, 0.85)], s);
        }
        Pic::ProfileSmooth => {
            line(&[(0.0, 0.85), (1.0, 0.85)], faint);
            let pts: Vec<(f32, f32)> = (0..=24)
                .map(|k| {
                    let u = k as f32 / 24.0;
                    let t = 1.0 - (2.0 * u - 1.0).abs();
                    (0.08 + 0.84 * u, 0.85 - 0.62 * t * t * (3.0 - 2.0 * t))
                })
                .collect();
            line(&pts, s);
        }
        Pic::ProfileConcave => {
            line(&[(0.0, 0.85), (1.0, 0.85)], faint);
            let pts: Vec<(f32, f32)> = (0..=24)
                .map(|k| {
                    let u = k as f32 / 24.0;
                    let t = 1.0 - (2.0 * u - 1.0).abs();
                    (0.08 + 0.84 * u, 0.85 - 0.65 * (1.0 - (1.0 - t * t).max(0.0).sqrt()))
                })
                .collect();
            line(&pts, s);
        }
        Pic::ProfileOwn => {
            line(&[(0.0, 0.85), (1.0, 0.85)], faint);
            line(&[(0.08, 0.85), (0.2, 0.45), (0.35, 0.55), (0.5, 0.2), (0.65, 0.55), (0.8, 0.45), (0.92, 0.85)], s);
        }
        Pic::ProfileFlat => {
            line(&[(0.0, 0.85), (1.0, 0.85)], faint);
            line(&[(0.1, 0.85), (0.1, 0.4), (0.9, 0.4), (0.9, 0.85)], s);
        }
        _ => return false,
    }
    true
}

/// How shapes combine with the model, and how a point is given.
fn combine_and_point_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::CombineAdd | Pic::CombineSubtract | Pic::CombineHighest | Pic::CombineLowest => {
            // The model as a low hump, the new shape over it.
            line(&[(0.0, 0.7), (0.3, 0.55), (0.7, 0.55), (1.0, 0.7)], faint);
            match pic {
                Pic::CombineAdd => arc(0.5, 0.55, 0.3, 180.0, 0.0, s),
                Pic::CombineSubtract => arc(0.5, 0.55, 0.3, 180.0, 360.0, s),
                Pic::CombineHighest => line(&[(0.2, 0.55), (0.5, 0.15), (0.8, 0.55)], s),
                _ => line(&[(0.2, 0.55), (0.5, 0.85), (0.8, 0.55)], s),
            }
        }
        Pic::PointAt => {
            line(&[(0.1, 0.1), (0.1, 0.9), (0.9, 0.9)], faint);
            p.circle_filled(at(0.7, 0.3), 2.4, c);
            line(&[(0.1, 0.3), (0.62, 0.3)], Stroke::new(1.0, c));
            line(&[(0.7, 0.9), (0.7, 0.38)], Stroke::new(1.0, c));
        }
        Pic::PointPolar => {
            p.circle_filled(at(0.15, 0.8), 2.0, MUTED());
            line(&[(0.15, 0.8), (0.85, 0.25)], s);
            arc(0.15, 0.8, 0.35, 0.0, 38.0, faint);
        }
        Pic::PointStep => {
            p.circle_filled(at(0.15, 0.8), 2.0, MUTED());
            line(&[(0.15, 0.8), (0.85, 0.8), (0.85, 0.25)], s);
        }
        _ => return false,
    }
    true
}

/// The sculpting brushes.
fn brush_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::BrushSmooth => {
            line(&[(0.0, 0.5), (0.2, 0.3), (0.35, 0.7), (0.5, 0.5)], faint);
            line(&[(0.5, 0.55), (1.0, 0.55)], s);
        }
        Pic::BrushSmudge => {
            line(&[(0.05, 0.7), (0.4, 0.7)], faint);
            line(&[(0.3, 0.45), (0.9, 0.45)], s);
            line(&[(0.75, 0.32), (0.9, 0.45), (0.75, 0.58)], s);
        }
        Pic::BrushDeposit | Pic::BrushRemove => {
            line(&[(0.0, 0.8), (1.0, 0.8)], faint);
            if pic == Pic::BrushDeposit {
                arc(0.5, 0.8, 0.3, 180.0, 0.0, s);
                line(&[(0.5, 0.35), (0.5, 0.05)], s);
                line(&[(0.38, 0.17), (0.5, 0.05), (0.62, 0.17)], s);
            } else {
                arc(0.5, 0.45, 0.3, 180.0, 360.0, s);
                line(&[(0.5, 0.05), (0.5, 0.35)], s);
                line(&[(0.38, 0.23), (0.5, 0.35), (0.62, 0.23)], s);
            }
        }
        Pic::BrushSwirl => {
            arc(0.5, 0.5, 0.4, 0.0, 300.0, s);
            arc(0.5, 0.5, 0.2, 60.0, 330.0, s);
        }
        Pic::BrushBoth | Pic::BrushOnlyUp | Pic::BrushOnlyDown => {
            line(&[(0.0, 0.5), (1.0, 0.5)], faint);
            if pic != Pic::BrushOnlyDown {
                line(&[(0.3, 0.42), (0.3, 0.1)], s);
                line(&[(0.18, 0.22), (0.3, 0.1), (0.42, 0.22)], s);
            }
            if pic != Pic::BrushOnlyUp {
                line(&[(0.7, 0.58), (0.7, 0.9)], s);
                line(&[(0.58, 0.78), (0.7, 0.9), (0.82, 0.78)], s);
            }
        }
        _ => return false,
    }
    true
}

/// Line styles and dimensions.
fn line_and_dimension_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::LineSolid => {
            line(&[(0.05, 0.8), (0.95, 0.2)], Stroke::new(1.8, c));
            p.circle_filled(at(0.05, 0.8), 2.0, c);
            p.circle_filled(at(0.95, 0.2), 2.0, c);
        }
        Pic::LineDashed => {
            p.extend(Shape::dashed_line(&[at(0.05, 0.8), at(0.95, 0.2)], Stroke::new(1.5, c), 3.0, 2.5));
            p.circle_stroke(at(0.05, 0.8), 2.0, Stroke::new(1.0, c));
            p.circle_stroke(at(0.95, 0.2), 2.0, Stroke::new(1.0, c));
        }
        Pic::DimAlong => {
            p.circle_filled(at(0.1, 0.85), 1.8, MUTED());
            p.circle_filled(at(0.9, 0.35), 1.8, MUTED());
            line(&[(0.05, 0.62), (0.85, 0.12)], s);
            line(&[(0.1, 0.85), (0.04, 0.7)], faint);
            line(&[(0.9, 0.35), (0.84, 0.2)], faint);
        }
        Pic::DimVertical => {
            p.circle_filled(at(0.3, 0.1), 1.8, MUTED());
            p.circle_filled(at(0.3, 0.9), 1.8, MUTED());
            line(&[(0.75, 0.1), (0.75, 0.9)], s);
            line(&[(0.6, 0.1), (0.9, 0.1)], s);
            line(&[(0.6, 0.9), (0.9, 0.9)], s);
        }
        Pic::DimHorizontal => {
            p.circle_filled(at(0.1, 0.7), 1.8, MUTED());
            p.circle_filled(at(0.9, 0.7), 1.8, MUTED());
            line(&[(0.1, 0.3), (0.9, 0.3)], s);
            line(&[(0.1, 0.15), (0.1, 0.45)], s);
            line(&[(0.9, 0.15), (0.9, 0.45)], s);
        }
        _ => return false,
    }
    true
}

/// Problems found, bit kinds, and where Z is measured from.
fn issue_bit_z_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::IssueZero => {
            line(&[(0.05, 0.5), (0.45, 0.5)], faint);
            line(&[(0.55, 0.5), (0.95, 0.5)], faint);
            p.circle_filled(at(0.5, 0.5), 3.0, c);
        }
        Pic::IssueOverlap => {
            line(&[(0.05, 0.4), (0.7, 0.4)], faint);
            line(&[(0.3, 0.6), (0.95, 0.6)], faint);
            line(&[(0.3, 0.5), (0.7, 0.5)], Stroke::new(3.0, c));
        }
        Pic::IssueCross => {
            line(&[(0.1, 0.1), (0.9, 0.9)], faint);
            line(&[(0.1, 0.9), (0.9, 0.1)], faint);
            p.circle_stroke(at(0.5, 0.5), w * 0.16, Stroke::new(1.6, c));
        }
        Pic::BitEndMill | Pic::BitBallNose | Pic::BitV | Pic::BitEngraving | Pic::BitDrill => {
            // The shank, then the cutting end as the bit's kind has it.
            rect(0.38, 0.0, 0.62, 0.35, faint);
            match pic {
                Pic::BitEndMill => line(&[(0.25, 0.35), (0.25, 0.95), (0.75, 0.95), (0.75, 0.35)], s),
                Pic::BitBallNose => {
                    line(&[(0.25, 0.35), (0.25, 0.7)], s);
                    line(&[(0.75, 0.35), (0.75, 0.7)], s);
                    arc(0.5, 0.7, 0.25, 180.0, 360.0, s);
                }
                Pic::BitV => line(&[(0.2, 0.35), (0.5, 0.95), (0.8, 0.35)], s),
                Pic::BitEngraving => line(&[(0.3, 0.35), (0.3, 0.6), (0.48, 0.95), (0.52, 0.95), (0.7, 0.6), (0.7, 0.35)], s),
                _ => line(&[(0.32, 0.35), (0.32, 0.8), (0.5, 0.97), (0.68, 0.8), (0.68, 0.35)], s),
            }
        }
        Pic::ZOnTop | Pic::ZOnBed => {
            rect(0.1, 0.4, 0.9, 0.75, faint);
            line(&[(0.0, 0.9), (1.0, 0.9)], faint);
            let y = if pic == Pic::ZOnTop { 0.4 } else { 0.9 };
            line(&[(0.02, y), (0.98, y)], Stroke::new(2.0, c));
            p.circle_filled(at(0.1, y), 2.4, c);
        }
        Pic::ModelGapAbove | Pic::ModelGapBelow => {
            rect(0.05, 0.15, 0.95, 0.9, faint);
            let (base, top) = if pic == Pic::ModelGapAbove { (0.9, 0.45) } else { (0.6, 0.15) };
            line(&[(0.15, base), (0.3, top), (0.7, top), (0.85, base)], s);
        }
        _ => return false,
    }
    true
}
