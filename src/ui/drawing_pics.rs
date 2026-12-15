//! The illustration pictures for the drawing tools: move, align, copy, fillet, nest, text and join.

use crate::ui::illustrations::pic_pen;
use crate::ui::theme::MUTED;
use crate::ui::*;
use egui::{pos2, Color32, Rect, Shape, Stroke, StrokeKind};

/// The pictures of the drawing tools: moving, lining up, copies, fillets, nesting, envelopes, text, joins. False for a picture of another family.
pub(super) fn drawing_pic(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    move_and_offset_pics(p, r, pic, c)
        || align_and_space_pics(p, r, pic, c)
        || grid_angle_flip_pics(p, r, pic, c)
        || copy_along_pics(p, r, pic, c)
        || fillet_and_nest_pics(p, r, pic, c)
        || envelope_text_join_pics(p, r, pic, c)
}

/// Moving, corners and offsets.
fn move_and_offset_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::MoveTo => {
            line(&[(0.1, 0.1), (0.1, 0.9), (0.9, 0.9)], faint);
            rect(0.55, 0.15, 0.85, 0.45, s);
            p.circle_filled(at(0.55, 0.45), 2.0, c);
            line(&[(0.1, 0.9), (0.55, 0.45)], Stroke::new(1.0, c));
        }
        Pic::MoveBy => {
            rect(0.05, 0.55, 0.35, 0.85, faint);
            rect(0.6, 0.15, 0.9, 0.45, s);
            line(&[(0.3, 0.6), (0.6, 0.4)], s);
            line(&[(0.5, 0.4), (0.6, 0.4), (0.57, 0.5)], s);
        }
        Pic::CornersRound | Pic::CornersSharp => {
            // A corner, and the outline around it.
            line(&[(0.0, 0.5), (0.5, 0.5), (0.5, 1.0)], faint);
            if pic == Pic::CornersSharp {
                line(&[(0.0, 0.12), (0.88, 0.12), (0.88, 1.0)], s);
            } else {
                let round: Vec<(f32, f32)> = (0..=10)
                    .map(|k| {
                        let a = std::f32::consts::FRAC_PI_2 * k as f32 / 10.0;
                        (0.5 + 0.38 * a.sin(), 0.5 - 0.38 * a.cos())
                    })
                    .collect();
                line(&[&[(0.0, 0.12)][..], &round, &[(0.88, 1.0)]].concat(), s);
            }
        }
        Pic::OffsetBoth => {
            rect(0.06, 0.06, 0.94, 0.94, s);
            rect(0.25, 0.25, 0.75, 0.75, faint);
            rect(0.42, 0.42, 0.58, 0.58, s);
        }
        Pic::OffsetOut | Pic::OffsetIn => {
            let (inner, outer) = if pic == Pic::OffsetOut { (faint, s) } else { (s, faint) };
            rect(0.3, 0.3, 0.7, 0.7, if pic == Pic::OffsetOut { faint } else { s });
            rect(0.08, 0.08, 0.92, 0.92, outer);
            if pic == Pic::OffsetIn {
                rect(0.08, 0.08, 0.92, 0.92, faint);
                rect(0.3, 0.3, 0.7, 0.7, inner);
            }
        }
        _ => return false,
    }
    true
}

/// Lining up and spacing out.
fn align_and_space_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::AlignLeft | Pic::AlignCentreX | Pic::AlignRight => {
            let x = match pic {
                Pic::AlignLeft => 0.1,
                Pic::AlignCentreX => 0.5,
                _ => 0.9,
            };
            line(&[(x, 0.0), (x, 1.0)], faint);
            let (a, b) = match pic {
                Pic::AlignLeft => ((0.1, 0.7), (0.1, 0.5)),
                Pic::AlignCentreX => ((0.15, 0.85), (0.3, 0.7)),
                _ => ((0.2, 0.9), (0.4, 0.9)),
            };
            rect(a.0, 0.12, a.1, 0.42, s);
            rect(b.0, 0.58, b.1, 0.88, s);
        }
        Pic::AlignTop | Pic::AlignCentreY | Pic::AlignBottom => {
            let y = match pic {
                Pic::AlignTop => 0.1,
                Pic::AlignCentreY => 0.5,
                _ => 0.9,
            };
            line(&[(0.0, y), (1.0, y)], faint);
            let (a, b) = match pic {
                Pic::AlignTop => ((0.1, 0.7), (0.1, 0.5)),
                Pic::AlignCentreY => ((0.15, 0.85), (0.3, 0.7)),
                _ => ((0.2, 0.9), (0.4, 0.9)),
            };
            rect(0.12, a.0, 0.42, a.1, s);
            rect(0.58, b.0, 0.88, b.1, s);
        }
        Pic::AlignCentre => {
            line(&[(0.5, 0.0), (0.5, 1.0)], faint);
            line(&[(0.0, 0.5), (1.0, 0.5)], faint);
            rect(0.25, 0.25, 0.75, 0.75, s);
        }
        Pic::SpaceAcross => {
            for x in [0.05, 0.4, 0.75] {
                rect(x, 0.3, x + 0.2, 0.7, s);
            }
        }
        Pic::SpaceUpDown => {
            for y in [0.05, 0.4, 0.75] {
                rect(0.3, y, 0.7, y + 0.2, s);
            }
        }
        _ => return false,
    }
    true
}

/// Grid copies, angles and the edge a copy is flipped on.
fn grid_angle_flip_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::GridGap | Pic::GridOffset => {
            for (x, y) in [(0.05, 0.05), (0.55, 0.05), (0.05, 0.55), (0.55, 0.55)] {
                rect(x, y, x + 0.4, y + 0.4, faint);
            }
            if pic == Pic::GridGap {
                line(&[(0.45, 0.25), (0.55, 0.25)], Stroke::new(2.0, c));
            } else {
                line(&[(0.05, 0.25), (0.55, 0.25)], Stroke::new(2.0, c));
            }
        }
        Pic::TotalAngle | Pic::StepAngle => {
            p.circle_filled(at(0.5, 0.5), 1.6, c);
            if pic == Pic::TotalAngle {
                arc(0.5, 0.5, 0.4, 0.0, 270.0, s);
            } else {
                arc(0.5, 0.5, 0.4, 0.0, 60.0, s);
                arc(0.5, 0.5, 0.4, 60.0, 360.0, faint);
            }
        }
        Pic::FlipEdgeLeft | Pic::FlipEdgeRight | Pic::FlipEdgeTop | Pic::FlipEdgeBottom => {
            rect(0.3, 0.3, 0.7, 0.7, s);
            match pic {
                Pic::FlipEdgeLeft => line(&[(0.3, 0.0), (0.3, 1.0)], Stroke::new(2.0, c)),
                Pic::FlipEdgeRight => line(&[(0.7, 0.0), (0.7, 1.0)], Stroke::new(2.0, c)),
                Pic::FlipEdgeTop => line(&[(0.0, 0.3), (1.0, 0.3)], Stroke::new(2.0, c)),
                _ => line(&[(0.0, 0.7), (1.0, 0.7)], Stroke::new(2.0, c)),
            }
        }
        _ => return false,
    }
    true
}

/// Copies along a line, by distance or by count.
fn copy_along_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::AlongObjects | Pic::AlongCircles => {
            arc(0.5, 1.2, 0.85, 145.0, 35.0, faint);
            for (x, y) in [(0.18, 0.62), (0.5, 0.38), (0.82, 0.62)] {
                if pic == Pic::AlongObjects {
                    rect(x - 0.1, y - 0.1, x + 0.1, y + 0.1, s);
                } else {
                    p.circle_stroke(at(x, y), w * 0.1, s);
                }
            }
        }
        Pic::ByDistance => {
            p.circle_filled(at(0.15, 0.5), 2.2, c);
            p.circle_filled(at(0.85, 0.5), 2.2, c);
            line(&[(0.28, 0.5), (0.72, 0.5)], s);
            line(&[(0.28, 0.35), (0.28, 0.65)], s);
            line(&[(0.72, 0.35), (0.72, 0.65)], s);
        }
        Pic::ByCount => {
            for x in [0.12, 0.37, 0.63, 0.88] {
                p.circle_filled(at(x, 0.5), 2.2, c);
            }
        }
        _ => return false,
    }
    true
}

/// Fillet kinds and nesting.
fn fillet_and_nest_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::FilletNormal | Pic::FilletDogBone | Pic::FilletTBone | Pic::FilletLoop => {
            match pic {
                Pic::FilletNormal => {
                    line(&[(0.1, 0.9), (0.1, 0.45)], s);
                    arc(0.55, 0.45, 0.45, 180.0, 90.0, s);
                    line(&[(0.55, 0.0), (0.95, 0.0)], s);
                }
                Pic::FilletDogBone => {
                    // The outline follows a circle through the corner.
                    line(&[(0.15, 0.95), (0.15, 0.43)], s);
                    arc(0.29, 0.29, 0.2, 225.0, 45.0, s);
                    line(&[(0.43, 0.15), (0.95, 0.15)], s);
                }
                Pic::FilletTBone => {
                    line(&[(0.15, 0.95), (0.15, 0.15)], s);
                    arc(0.35, 0.15, 0.2, 180.0, 0.0, s);
                    line(&[(0.55, 0.15), (0.95, 0.15)], s);
                }
                _ => {
                    line(&[(0.45, 0.95), (0.45, 0.25)], s);
                    arc(0.25, 0.25, 0.2, 0.0, 270.0, s);
                    line(&[(0.25, 0.45), (0.95, 0.45)], s);
                }
            }
        }
        Pic::NestAlongX | Pic::NestAlongY => {
            rect(0.02, 0.02, 0.98, 0.98, faint);
            let cells: [(f32, f32); 3] =
                if pic == Pic::NestAlongX { [(0.1, 0.62), (0.4, 0.62), (0.7, 0.62)] } else { [(0.1, 0.62), (0.1, 0.32), (0.1, 0.02)] };
            for (x, y) in cells {
                rect(x + 0.02, y + 0.06, x + 0.24, y + 0.3, s);
            }
            if pic == Pic::NestAlongX {
                line(&[(0.15, 0.4), (0.85, 0.4)], Stroke::new(1.0, c));
            } else {
                line(&[(0.6, 0.85), (0.6, 0.15)], Stroke::new(1.0, c));
            }
        }
        _ => return false,
    }
    true
}

/// Envelopes, text along a curve and joins.
fn envelope_text_join_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::EnvelopeBox => {
            rect(0.1, 0.25, 0.9, 0.75, s);
            line(&[(0.25, 0.6), (0.4, 0.4), (0.55, 0.6), (0.7, 0.4)], faint);
        }
        Pic::EnvelopeOneCurve => {
            arc(0.5, 1.4, 0.95, 120.0, 60.0, s);
            line(&[(0.25, 0.45), (0.4, 0.25), (0.55, 0.45), (0.7, 0.25)], faint);
        }
        Pic::EnvelopeTwoCurves => {
            arc(0.5, 1.4, 0.95, 120.0, 60.0, s);
            arc(0.5, 1.0, 0.95, 120.0, 60.0, s);
            line(&[(0.3, 0.5), (0.45, 0.35), (0.6, 0.5)], faint);
        }
        Pic::TextFollows | Pic::TextUpright => {
            arc(0.5, 1.3, 0.9, 150.0, 30.0, faint);
            for (x, y, a) in [(0.2, 0.62, 0.5f32), (0.5, 0.42, 0.0), (0.8, 0.62, -0.5)] {
                let t = if pic == Pic::TextFollows { a } else { 0.0 };
                let (ox, oy) = (t.sin() * 0.14, t.cos() * 0.14);
                p.line_segment([at(x, y), at(x + ox, y - oy)], Stroke::new(2.4, c));
            }
        }
        Pic::JoinEnds => {
            line(&[(0.05, 0.75), (0.45, 0.3)], s);
            line(&[(0.55, 0.3), (0.95, 0.75)], s);
            p.circle_stroke(at(0.5, 0.3), w * 0.1, faint);
        }
        _ => return false,
    }
    true
}
