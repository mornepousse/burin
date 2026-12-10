//! The small illustration pictures on the forms: the `Pic` list and the toolpath families that paint them.

use crate::ui::drawing_pics::drawing_pic;
use crate::ui::icons::{self, Icon};
use crate::ui::model_pics::model_pic;
use crate::ui::theme::{self, MUTED};
use crate::ui::toolpaths::allowance::allowance_pic;
use crate::ui::*;
use egui::{pos2, Color32, Rect, Shape, Stroke, StrokeKind};

/// The helpers every picture is drawn with, made in the function that draws it: `at` places a
/// point given as shares of the square, `line`, `rect` and `arc` draw with a stroke such as `s`
/// (the picture's own colour) or `faint`, and `w` is the square's width.
macro_rules! pic_pen {
    ($p:ident, $r:ident, $c:ident, $at:ident, $s:ident, $faint:ident, $line:ident, $rect:ident, $arc:ident, $w:ident) => {
        let $at = |x: f32, y: f32| pos2($r.left() + x * $r.width(), $r.top() + y * $r.height());
        let $s = Stroke::new(1.3, $c);
        let $faint = Stroke::new(1.0, MUTED());
        let $line = |pts: &[(f32, f32)], st: Stroke| {
            $p.add(Shape::line(pts.iter().map(|(x, y)| $at(*x, *y)).collect(), st));
        };
        let $rect = |x0: f32, y0: f32, x1: f32, y1: f32, st: Stroke| {
            $p.rect_stroke(Rect::from_two_pos($at(x0, y0), $at(x1, y1)), 1.0, st, StrokeKind::Inside);
        };
        let $arc = |cx: f32, cy: f32, rad: f32, from: f32, to: f32, st: Stroke| {
            let n = 16;
            let pts: Vec<egui::Pos2> = (0..=n)
                .map(|i| {
                    let t = (from + (to - from) * i as f32 / n as f32).to_radians();
                    $at(cx + rad * t.cos(), cy - rad * t.sin())
                })
                .collect();
            $p.add(Shape::line(pts, st));
        };
        let $w = $r.width();
        // Not every family of pictures uses every helper.
        let _ = (&$at, &$s, &$faint, &$line, &$rect, &$arc, &$w, &$p);
    };
}
pub(super) use pic_pen;

/// A small picture that shows what a choice does, drawn in a pill beside its words.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Pic {
    Icon(Icon),
    /// What an allowance does where it is left: on a part, a hole, a pocket, beside a line or over
    /// a model; `more` when material is left, otherwise cut past the line.
    Allowance {
        on: AllowanceOn,
        more: bool,
    },
    /// Photo V-carve: a dark to light strip with grooves widest where dark (or light) is deep.
    PhotoDarkDeep,
    PhotoLightDeep,
    /// A photo V-carve of a picture or of the 3D model, in lines or as a sketch.
    SourcePicture,
    SourceModel,
    PhotoLines,
    PhotoSketch,
    /// The direction of a photo V-carve's lines.
    LinesAcross,
    /// A board seen from the side: all one material, a painted top, or plies.
    BoardPlain,
    BoardPainted,
    BoardLaminated,
    BoardBacklit,
    /// Open lines: passes there and back; started from the nearer end.
    OpenThereAndBack,
    OpenEitherWay,
    LinesSlanted,
    LinesUp,
    SideOutside,
    SideInside,
    SideOn,
    Climb,
    Conventional,
    ClearOffset,
    ClearRaster,
    ClearAdaptive,
    RampSmooth,
    RampZigZag,
    RampSpiral,
    RampDistance,
    RampAngle,
    LeadStraight,
    LeadCircular,
    StartDrawn,
    StartNearest,
    StartPoint,
    OneFace,
    TwoFaces,
    FlipLeftRight,
    FlipTopBottom,
    Radius,
    Diameter,
    MarginNone,
    MarginNormal,
    MarginWide,
    Outline,
    Fill,
    Hatch,
    FluteBoth,
    FluteStart,
    FluteEnd,
    WallFirst,
    WallLast,
    WallNever,
    CutBoard,
    CutOneColour,
    CutByToolpath,
    MoveTo,
    MoveBy,
    OffsetOut,
    CornersRound,
    CornersSharp,
    OffsetIn,
    AlignLeft,
    AlignCentreX,
    AlignRight,
    AlignTop,
    AlignCentreY,
    AlignBottom,
    AlignCentre,
    SpaceAcross,
    SpaceUpDown,
    GridGap,
    GridOffset,
    TotalAngle,
    StepAngle,
    FlipEdgeLeft,
    FlipEdgeRight,
    FlipEdgeTop,
    FlipEdgeBottom,
    AlongObjects,
    AlongCircles,
    ByDistance,
    ByCount,
    FilletNormal,
    FilletDogBone,
    FilletTBone,
    FilletLoop,
    NestAlongX,
    NestAlongY,
    EnvelopeBox,
    EnvelopeOneCurve,
    EnvelopeTwoCurves,
    TextFollows,
    TextUpright,
    JoinEnds,
    ProfileRound,
    ProfileSmooth,
    ProfileConcave,
    ProfileOwn,
    ProfileAngular,
    ProfileFlat,
    CombineAdd,
    CombineSubtract,
    CombineHighest,
    CombineLowest,
    PointAt,
    PointPolar,
    PointStep,
    BrushSmooth,
    BrushSmudge,
    BrushDeposit,
    BrushRemove,
    BrushSwirl,
    BrushBoth,
    BrushOnlyUp,
    BrushOnlyDown,
    DimAlong,
    DimVertical,
    DimHorizontal,
    IssueZero,
    IssueOverlap,
    IssueCross,
    BitEndMill,
    BitBallNose,
    BitV,
    BitEngraving,
    BitDrill,
    ZOnTop,
    ZOnBed,
    ModelGapAbove,
    ModelGapBelow,
    LineSolid,
    LineDashed,
}

/// Draws a choice's picture into a square, in the given colour.
pub(super) fn draw_pic(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) {
    if let Pic::Icon(icon) = pic {
        icons::paint(p, r, icon, true);
        return;
    }
    let drawn = toolpath_pic(p, r, pic, c) || drawing_pic(p, r, pic, c) || model_pic(p, r, pic, c);
    debug_assert!(drawn, "no picture drawn for {pic:?}");
}

/// The pictures of the toolpath forms: allowances, sides, clearing, ramps, leads, starts, faces, walls, what is cut. False for a picture of another family.
fn toolpath_pic(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    allowance_pic(p, r, pic, c)
        || side_and_direction_pics(p, r, pic, c)
        || photo_pics(p, r, pic, c)
        || open_line_and_clearing_pics(p, r, pic, c)
        || ramp_lead_start_pics(p, r, pic, c)
        || face_flip_margin_pics(p, r, pic, c)
        || outline_flute_wall_pics(p, r, pic, c)
        || cut_colour_pics(p, r, pic, c)
}

/// Which side of the line the cutter runs, and which way it turns along the wall.
fn side_and_direction_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::SideOutside | Pic::SideInside | Pic::SideOn => {
            p.rect_filled(Rect::from_two_pos(at(0.5, 0.15), at(1.0, 0.85)), 1.0, theme::BUTTON());
            line(&[(0.5, 0.1), (0.5, 0.9)], s);
            let x = match pic {
                Pic::SideOutside => 0.27,
                Pic::SideInside => 0.73,
                _ => 0.5,
            };
            p.circle_stroke(at(x, 0.5), w * 0.2, s);
        }
        Pic::Climb | Pic::Conventional => {
            // The cutter turning, and the way it moves along the wall below it.
            line(&[(0.0, 0.95), (1.0, 0.95)], faint);
            p.circle_stroke(at(0.5, 0.45), w * 0.26, faint);
            let (from, to) = if pic == Pic::Climb { (200.0, -40.0) } else { (-20.0, 220.0) };
            arc(0.5, 0.45, 0.26, from, to, s);
            let end = to.to_radians();
            let tip = at(0.5 + 0.26 * end.cos(), 0.45 - 0.26 * end.sin());
            p.circle_filled(tip, 1.8, c);
            line(&[(0.15, 0.82), (0.85, 0.82)], s);
            line(&[(0.72, 0.74), (0.85, 0.82), (0.72, 0.9)], s);
        }
        _ => return false,
    }
    true
}

/// The photo V-carve pictures: the strip, the sources and the line styles.
fn photo_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::PhotoDarkDeep | Pic::PhotoLightDeep => {
            // Dark on the left fading to light on the right, and three grooves across it, each
            // widening toward the end that is carved deep.
            let steps = 8;
            for k in 0..steps {
                let t = k as f32 / steps as f32;
                let v = (40.0 + 190.0 * t) as u8;
                p.rect_filled(
                    Rect::from_two_pos(at(0.05 + 0.9 * t, 0.08), at(0.05 + 0.9 * (t + 1.0 / steps as f32) + 0.005, 0.92)),
                    0.0,
                    Color32::from_rgb(v, v.saturating_sub(8), v.saturating_sub(20)),
                );
            }
            for row in [0.25f32, 0.5, 0.75] {
                let wide_left = pic == Pic::PhotoDarkDeep;
                let half = |x: f32| 0.02 + 0.09 * if wide_left { 1.0 - x } else { x };
                let pts: Vec<egui::Pos2> = (0..=10)
                    .map(|i| at(0.08 + 0.84 * i as f32 / 10.0, row - half(i as f32 / 10.0)))
                    .chain((0..=10).rev().map(|i| at(0.08 + 0.84 * i as f32 / 10.0, row + half(i as f32 / 10.0))))
                    .collect();
                p.add(Shape::closed_line(pts, Stroke::new(1.2, c)));
            }
        }
        Pic::SourcePicture => {
            // A framed landscape.
            rect(0.08, 0.15, 0.92, 0.85, s);
            line(&[(0.1, 0.75), (0.35, 0.45), (0.52, 0.65), (0.68, 0.5), (0.9, 0.75)], s);
            p.circle_stroke(at(0.72, 0.32), 2.4, s);
        }
        Pic::SourceModel => {
            // A dome on a board.
            line(&[(0.05, 0.8), (0.95, 0.8)], s);
            arc(0.5, 0.8, 0.36, 0.0, 180.0, s);
            arc(0.42, 0.72, 0.22, 100.0, 175.0, faint);
        }
        Pic::PhotoLines => {
            // A ball drawn by grooves.
            for k in 0..5 {
                let y = 0.2 + 0.15 * k as f32;
                let half = (0.16f32 - (y - 0.5) * (y - 0.5)).max(0.0).sqrt();
                line(&[(0.08, y), (0.92, y)], faint);
                line(&[(0.5 - half, y), (0.5 + half, y)], Stroke::new(2.4, c));
            }
        }
        Pic::PhotoSketch => {
            // The same ball as a drawing: its outline, and hatching on its dark side.
            arc(0.5, 0.5, 0.38, 0.0, 360.0, s);
            for k in 0..4 {
                let o = 0.16 * k as f32;
                line(&[(0.42 + o * 0.6, 0.82 - o * 0.2), (0.82 - o * 0.1, 0.42 + o * 0.45)], faint);
            }
        }
        _ => return false,
    }
    true
}

/// Open lines, the direction of the lines, and the ways of clearing a pocket.
fn open_line_and_clearing_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::OpenThereAndBack => {
            // A line, and the tool's way along it and back, a little lower each time.
            line(&[(0.1, 0.2), (0.9, 0.2)], faint);
            line(&[(0.1, 0.35), (0.9, 0.35), (0.9, 0.55), (0.1, 0.55), (0.1, 0.75), (0.9, 0.75)], s);
            line(&[(0.78, 0.69), (0.9, 0.75), (0.78, 0.81)], s);
        }
        Pic::OpenEitherWay => {
            // The tool where the last line ended, and the next line entered from its nearer end.
            p.circle_filled(at(0.85, 0.2), 2.4, c);
            line(&[(0.85, 0.2), (0.85, 0.55)], faint);
            line(&[(0.85, 0.6), (0.12, 0.6)], s);
            line(&[(0.24, 0.53), (0.12, 0.6), (0.24, 0.67)], s);
        }
        Pic::LinesAcross | Pic::LinesSlanted | Pic::LinesUp => {
            rect(0.05, 0.05, 0.95, 0.95, faint);
            for k in 0..4 {
                let o = 0.2 + k as f32 * 0.2;
                match pic {
                    Pic::LinesAcross => line(&[(0.15, o), (0.85, o)], s),
                    Pic::LinesUp => line(&[(o, 0.15), (o, 0.85)], s),
                    _ => {
                        // Lines rising to the right, x + y = d, kept inside the square.
                        let d = 0.55 + k as f32 * 0.25;
                        let (x0, x1) = (0.15f32.max(d - 0.85), 0.85f32.min(d - 0.15));
                        line(&[(x0, 1.0 - (d - x0)), (x1, 1.0 - (d - x1))], s);
                    }
                }
            }
        }
        Pic::ClearOffset => {
            rect(0.05, 0.05, 0.95, 0.95, faint);
            rect(0.2, 0.2, 0.8, 0.8, s);
            rect(0.37, 0.37, 0.63, 0.63, s);
        }
        Pic::ClearRaster => {
            rect(0.05, 0.05, 0.95, 0.95, faint);
            line(&[(0.18, 0.22), (0.82, 0.22), (0.82, 0.4), (0.18, 0.4), (0.18, 0.58), (0.82, 0.58), (0.82, 0.76), (0.18, 0.76)], s);
        }
        Pic::ClearAdaptive => {
            rect(0.05, 0.05, 0.95, 0.95, faint);
            for k in 0..4 {
                let x = 0.25 + k as f32 * 0.17;
                arc(x, 0.5, 0.13, 0.0, 330.0, s);
            }
        }
        _ => return false,
    }
    true
}

/// Ramps down into the wood, leads in and out, and where a cut starts.
fn ramp_lead_start_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::RampSmooth => {
            line(&[(0.0, 0.25), (1.0, 0.25)], faint);
            line(&[(0.08, 0.25), (0.92, 0.85)], s);
        }
        Pic::RampZigZag => {
            line(&[(0.0, 0.2), (1.0, 0.2)], faint);
            line(&[(0.08, 0.2), (0.92, 0.42), (0.08, 0.64), (0.92, 0.86)], s);
        }
        Pic::RampSpiral => {
            arc(0.5, 0.32, 0.38, 0.0, 360.0, faint);
            arc(0.5, 0.5, 0.38, 180.0, 360.0, s);
            arc(0.5, 0.68, 0.38, 0.0, 180.0, s);
        }
        Pic::RampDistance => {
            line(&[(0.05, 0.5), (0.95, 0.5)], s);
            line(&[(0.05, 0.3), (0.05, 0.7)], s);
            line(&[(0.95, 0.3), (0.95, 0.7)], s);
        }
        Pic::RampAngle => {
            line(&[(0.05, 0.85), (0.95, 0.85)], faint);
            line(&[(0.05, 0.85), (0.9, 0.2)], s);
            arc(0.05, 0.85, 0.45, 0.0, 37.0, s);
        }
        Pic::LeadStraight | Pic::LeadCircular => {
            p.rect_filled(Rect::from_two_pos(at(0.68, 0.0), at(1.0, 1.0)), 1.0, theme::BUTTON());
            line(&[(0.68, 0.0), (0.68, 1.0)], faint);
            if pic == Pic::LeadStraight {
                line(&[(0.1, 0.9), (0.68, 0.45)], s);
            } else {
                arc(0.18, 0.45, 0.5, 0.0, -80.0, s);
            }
            p.circle_filled(at(0.68, 0.45), 2.0, c);
        }
        Pic::StartDrawn | Pic::StartNearest | Pic::StartPoint => {
            rect(0.25, 0.25, 0.95, 0.95, faint);
            match pic {
                Pic::StartDrawn => {
                    p.circle_filled(at(0.25, 0.25), 2.4, c);
                }
                Pic::StartNearest => {
                    p.circle_filled(at(0.25, 0.6), 2.4, c);
                    line(&[(0.0, 0.6), (0.2, 0.6)], s);
                }
                _ => {
                    line(&[(0.05, 0.05), (0.2, 0.2)], s);
                    line(&[(0.0, 0.12), (0.12, 0.0)], s);
                    p.circle_filled(at(0.25, 0.25), 2.4, c);
                }
            }
        }
        _ => return false,
    }
    true
}

/// Faces cut, how the stock is flipped, radius or diameter, and margins.
fn face_flip_margin_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::OneFace | Pic::TwoFaces => {
            rect(0.05, 0.35, 0.95, 0.65, faint);
            line(&[(0.05, 0.35), (0.95, 0.35)], Stroke::new(2.2, c));
            if pic == Pic::TwoFaces {
                line(&[(0.05, 0.65), (0.95, 0.65)], Stroke::new(2.2, c));
            }
        }
        Pic::FlipLeftRight => {
            rect(0.25, 0.4, 0.75, 0.6, faint);
            arc(0.5, 0.5, 0.42, 160.0, 20.0, s);
            p.circle_filled(at(0.89, 0.36), 1.8, c);
        }
        Pic::FlipTopBottom => {
            rect(0.4, 0.25, 0.6, 0.75, faint);
            arc(0.5, 0.5, 0.42, 110.0, -110.0, s);
            p.circle_filled(at(0.36, 0.89), 1.8, c);
        }
        Pic::Radius | Pic::Diameter => {
            p.circle_stroke(at(0.5, 0.5), w * 0.42, faint);
            if pic == Pic::Radius {
                line(&[(0.5, 0.5), (0.92, 0.5)], s);
                p.circle_filled(at(0.5, 0.5), 1.6, c);
            } else {
                line(&[(0.08, 0.5), (0.92, 0.5)], s);
            }
        }
        Pic::MarginNone | Pic::MarginNormal | Pic::MarginWide => {
            rect(0.02, 0.15, 0.98, 0.85, faint);
            let m = match pic {
                Pic::MarginNone => 0.06,
                Pic::MarginNormal => 0.18,
                _ => 0.3,
            };
            p.rect_filled(Rect::from_two_pos(at(m, 0.35), at(1.0 - m, 0.65)), 1.0, c);
        }
        _ => return false,
    }
    true
}

/// Outline, fill and hatch, the fluting ends and which wall is cut first.
fn outline_flute_wall_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::Outline => {
            rect(0.15, 0.15, 0.85, 0.85, s);
        }
        Pic::Fill => {
            rect(0.15, 0.15, 0.85, 0.85, s);
            for y in [0.32, 0.5, 0.68] {
                line(&[(0.2, y), (0.8, y)], s);
            }
        }
        Pic::Hatch => {
            rect(0.15, 0.15, 0.85, 0.85, faint);
            line(&[(0.15, 0.55), (0.55, 0.15)], s);
            line(&[(0.15, 0.85), (0.85, 0.15)], s);
            line(&[(0.45, 0.85), (0.85, 0.45)], s);
        }
        Pic::FluteBoth => line(&[(0.0, 0.3), (0.3, 0.75), (0.7, 0.75), (1.0, 0.3)], s),
        Pic::FluteStart => line(&[(0.0, 0.3), (0.3, 0.75), (1.0, 0.75)], s),
        Pic::FluteEnd => line(&[(0.0, 0.75), (0.7, 0.75), (1.0, 0.3)], s),
        Pic::WallFirst | Pic::WallLast | Pic::WallNever => {
            for y in [0.38, 0.62] {
                line(&[(0.22, y), (0.78, y)], faint);
            }
            if pic != Pic::WallNever {
                rect(0.05, 0.12, 0.95, 0.88, s);
                let x = if pic == Pic::WallFirst { 0.05 } else { 0.95 };
                p.circle_filled(at(x, 0.12), 2.2, c);
            } else {
                rect(0.05, 0.12, 0.95, 0.88, faint);
            }
        }
        _ => return false,
    }
    true
}

/// What the cut shows: the board, one colour or a colour per toolpath.
fn cut_colour_pics(p: &egui::Painter, r: Rect, pic: Pic, c: Color32) -> bool {
    pic_pen!(p, r, c, at, s, faint, line, rect, arc, w);
    match pic {
        Pic::CutBoard => {
            p.rect_filled(Rect::from_two_pos(at(0.1, 0.2), at(0.9, 0.8)), 2.0, Color32::from_rgb(214, 160, 104));
        }
        Pic::CutOneColour => {
            p.rect_filled(Rect::from_two_pos(at(0.1, 0.2), at(0.9, 0.8)), 2.0, Color32::from_rgb(230, 230, 230));
        }
        Pic::CutByToolpath => {
            for (k, col) in [Color32::from_rgb(240, 110, 90), Color32::from_rgb(110, 170, 250), Color32::from_rgb(130, 210, 110)]
                .into_iter()
                .enumerate()
            {
                let x = 0.1 + k as f32 * 0.27;
                p.rect_filled(Rect::from_two_pos(at(x, 0.2), at(x + 0.26, 0.8)), 1.0, col);
            }
        }
        _ => return false,
    }
    true
}
