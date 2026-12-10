//! Small tool icons drawn with lines, so no picture files are needed.

use egui::{vec2, Align2, Color32, FontId, Painter, Rect, Shape, Stroke, StrokeKind};

/// The icons' pale blue: most of the shapes they show.
const BLUE: Color32 = Color32::from_rgb(158, 186, 245);
/// A stronger blue, for a line that must stand out from the pale one.
const SKY: Color32 = Color32::from_rgb(112, 160, 236);
/// The icons' yellow: what an icon points out.
const YELLOW: Color32 = Color32::from_rgb(226, 170, 74);
/// The icons' red: marks and what is taken away.
const RED: Color32 = Color32::from_rgb(244, 118, 100);
/// The icons' plain lines: near white on the dark look, turned to ink on the light one.
const BLACK: Color32 = Color32::from_rgb(233, 235, 238);
/// Dark lines drawn on a light part of an icon.
const INK: Color32 = Color32::from_rgb(40, 34, 28);
/// The grey of a sheet or a box inside an icon.
const PAPER: Color32 = Color32::from_rgb(92, 100, 114);
/// The top of a board in an icon.
const WOOD: Color32 = Color32::from_rgb(214, 160, 104);
/// The sides and outline of a board in an icon.
const WOOD_DARK: Color32 = Color32::from_rgb(142, 92, 52);
/// The icons' main colour, the logo's orange (the name stays from when it was teal).
const TEAL: Color32 = Color32::from_rgb(255, 138, 40);
/// The plate behind some icons, and the inside of a page.
const SLATE: Color32 = Color32::from_rgb(58, 66, 80);
/// The edge of that plate, and outlines of pages and boxes.
const SLATE_EDGE: Color32 = Color32::from_rgb(96, 108, 128);

thread_local! {
    /// What the icons' teal is drawn in for now: the colour of the section they're in.
    static TINT: std::cell::Cell<Option<Color32>> = const { std::cell::Cell::new(None) };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Icon {
    New,
    Open,
    Save,
    Import,
    Export,
    SelectAll,
    Cut,
    Copy,
    Paste,
    Undo,
    Redo,
    Circle,
    Ellipse,
    Rect,
    Polygon,
    Star,
    Lines,
    Arc,
    Curve,
    Spiral,
    Text,
    Measure,
    Pencil,
    NodeSharp,
    NodeSmooth,
    NodeSmart,
    Variables,
    TpGroup,
    RAngle,
    Move,
    Scale,
    Rotate,
    Mirror,
    Align,
    Select,
    Nodes,
    Group,
    Ungroup,
    UngroupAll,
    MakePiece,
    SelectPiece,
    AdjustPiece,
    ReleasePiece,
    Join,
    Close,
    Weld,
    Subtract,
    Intersect,
    Delete,
    Offset,
    BlockCopy,
    CircularCopy,
    Dome,
    Layer,
    Up,
    Down,
    TpProfile,
    TpPocket,
    TpDrill,
    TpEngrave,
    TpVCarve,
    TpRough,
    TpFinish,
    Tools,
    Edit,
    Duplicate,
    Trash,
    Clock,
    Preview,
    Recalc,
    SaveTp,
    Snap,
    SnapObjects,
    Grid,
    Pan,
    ZoomBox,
    ZoomFit,
    ZoomSel,
    ShowVectors,
    ShowPaths,
    ShowModel,
    TileSide,
    TileStacked,
    FlipAroundX,
    FlipAroundY,
    SideTop,
    SideBottom,
    ViewFit,
    ViewIso,
    ViewFlat,
    ViewZ,
    ViewX,
    ViewY,
    Play,
    Pause,
    Step,
    End,
    Rewind,
    Pin,
    Collapse,
    Doc,
    Folder,
    Sample,
    TextCurve,
    Dimension,
    Trim,
    Fillet,
    Validate,
    CopyAlong,
    Nest,
    TpPrism,
    TpTexture,
    TpMoulding,
    Eye,
    EyeOff,
    Locked,
    Unlocked,
    Similar,
    Bulk,
    Constraint,
    Trace,
    Distort,
    JobSetup,
    ReliefPicture,
    ImportModel,
    ZeroPlane,
    TpFlute,
    TpChamfer,
    SnapShapes,
    Machine,
    TpThread,
    TpPhoto,
    RDimension,
    RCoincident,
    RHorizontal,
    RVertical,
    RParallel,
    RPerpendicular,
    REqual,
    RCollinear,
    RTangent,
    RConcentric,
    RMidpoint,
    RPointOn,
    RSymmetric,
    RFixed,
    RConstruction,
}

/// What every icon's drawing shares: the painter, where the icon's middle is, how big a unit is,
/// and how a colour is turned into the one actually used (section tint, light look, disabled).
struct Ctx<'a> {
    p: &'a Painter,
    c: egui::Pos2,
    s: f32,
    tint: Option<Color32>,
    enabled: bool,
}

impl Ctx<'_> {
    fn tone(&self, col: Color32) -> Color32 {
        let tint = self.tint;
        // The section's colour for the teal, and a pale version of it for the light lines.
        let pale = |t: Color32| {
            Color32::from_rgb(
                ((t.r() as u16 + 2 * 236) / 3) as u8,
                ((t.g() as u16 + 2 * 238) / 3) as u8,
                ((t.b() as u16 + 2 * 241) / 3) as u8,
            )
        };
        // On the light look, the light lines are ink.
        let col = if crate::ui::theme::light() && col == BLACK { Color32::from_rgb(52, 48, 44) } else { col };
        let col = if crate::ui::theme::light() && col == TEAL { Color32::from_rgb(214, 88, 0) } else { col };
        // And the slate plates are light paper.
        let col = if crate::ui::theme::light() && col == SLATE { Color32::from_rgb(228, 222, 211) } else { col };
        let col = match tint {
            Some(t) if col == TEAL || col == Color32::from_rgb(214, 88, 0) => t,
            Some(t) if col == BLACK => pale(t),
            Some(t) if col == Color32::from_rgb(52, 48, 44) => t,
            // The slate of boxes and outlines, leaning towards it.
            Some(t) if col == PAPER || col == SLATE_EDGE => Color32::from_rgb(
                ((t.r() as u16 + col.r() as u16) / 2) as u8,
                ((t.g() as u16 + col.g() as u16) / 2) as u8,
                ((t.b() as u16 + col.b() as u16) / 2) as u8,
            ),
            _ => col,
        };
        if self.enabled {
            col
        } else {
            faded(col)
        }
    }

    fn at(&self, x: f32, y: f32) -> egui::Pos2 {
        self.c + vec2(x, y) * self.s
    }

    fn stroke(&self, col: Color32, w: f32) -> Stroke {
        Stroke::new(w * self.s.max(0.8), self.tone(col))
    }

    fn line(&self, pts: &[(f32, f32)], col: Color32, w: f32) {
        self.p.add(Shape::line(pts.iter().map(|q| self.at(q.0, q.1)).collect(), self.stroke(col, w)));
    }

    fn closed(&self, pts: &[(f32, f32)], col: Color32, w: f32) {
        self.p.add(Shape::closed_line(pts.iter().map(|q| self.at(q.0, q.1)).collect(), self.stroke(col, w)));
    }

    fn fill(&self, pts: &[(f32, f32)], col: Color32) {
        self.p.add(Shape::convex_polygon(pts.iter().map(|q| self.at(q.0, q.1)).collect(), self.tone(col), Stroke::NONE));
    }

    fn rect_at(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(self.at(x0, y0), self.at(x1, y1))
    }

    fn boxed(&self, x0: f32, y0: f32, x1: f32, y1: f32, col: Color32, w: f32) {
        self.p.rect_stroke(self.rect_at(x0, y0, x1, y1), 1.0, self.stroke(col, w), StrokeKind::Inside);
    }

    fn filled(&self, x0: f32, y0: f32, x1: f32, y1: f32, col: Color32) {
        self.p.rect_filled(self.rect_at(x0, y0, x1, y1), 0.5, self.tone(col));
    }

    fn dot(&self, x: f32, y: f32, col: Color32) {
        self.p.circle_filled(self.at(x, y), 1.6 * self.s, self.tone(col));
    }

    // The drawing tools' own look: a soft filled shape with a light outline, and small square
    // handles where it can be grabbed.
    fn wash(&self, col: Color32) -> Color32 {
        let t = self.tone(col);
        Color32::from_rgba_unmultiplied(t.r(), t.g(), t.b(), 70)
    }

    fn soft(&self, pts: &[(f32, f32)], col: Color32) {
        // A plain mesh fanned from the middle: shapes that aren't convex fill too, and without
        // the smoothed edges a flat sliver of a triangle would stretch far out of the icon.
        let mid = pts.iter().fold((0.0, 0.0), |a, q| (a.0 + q.0 / pts.len() as f32, a.1 + q.1 / pts.len() as f32));
        let colour = self.wash(col);
        let mut mesh = egui::epaint::Mesh::default();
        mesh.colored_vertex(self.at(mid.0, mid.1), colour);
        for q in pts {
            mesh.colored_vertex(self.at(q.0, q.1), colour);
        }
        let n = pts.len() as u32;
        for i in 0..n {
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
        }
        self.p.add(Shape::mesh(std::sync::Arc::new(mesh)));
    }

    fn handle(&self, x: f32, y: f32) {
        let r = Rect::from_center_size(self.at(x, y), vec2(3.2 * self.s, 3.2 * self.s));
        self.p.rect_filled(r, 0.0, self.tone(BLACK));
        self.p.rect_stroke(r, 0.0, Stroke::new(0.8 * self.s.max(0.8), self.tone(INK)), StrokeKind::Inside);
    }

    // The toolpath icons' base: a slate plate, with the cut drawn on it in teal.
    fn plate(&self) {
        self.p.rect_filled(self.rect_at(-10.5, -9.5, 10.5, 9.5), 3.0 * self.s, self.tone(SLATE));
        self.p.rect_stroke(self.rect_at(-10.5, -9.5, 10.5, 9.5), 3.0 * self.s, self.stroke(SLATE_EDGE, 1.0), StrokeKind::Inside);
    }

    fn ring(&self, x: f32, y: f32, r: f32, col: Color32, w: f32) {
        self.p.circle_stroke(self.at(x, y), r * self.s, self.stroke(col, w));
    }

    fn word(&self, t: &str, size: f32, col: Color32) {
        self.p.text(self.c, Align2::CENTER_CENTER, t, FontId::proportional(size * self.s), self.tone(col));
    }

    // A wooden tile: the shared base of the toolpath icons.
    fn tile(&self) {
        self.fill(&[(-10.0, -4.0), (5.0, -8.0), (10.0, 4.0), (-5.0, 8.0)], WOOD);
        self.closed(&[(-10.0, -4.0), (5.0, -8.0), (10.0, 4.0), (-5.0, 8.0)], WOOD_DARK, 1.2);
    }
}

/// Icons drawn from here on take this colour where they'd be teal; None for teal again.
pub(super) fn set_tint(colour: Option<Color32>) {
    TINT.with(|t| t.set(colour));
}

pub(super) fn paint(p: &Painter, rect: Rect, icon: Icon, enabled: bool) {
    let g = Ctx { p, c: rect.center(), s: rect.width().min(rect.height()) / 24.0, tint: TINT.with(|t| t.get()), enabled };
    match icon {
        Icon::New
        | Icon::Doc
        | Icon::Open
        | Icon::Folder
        | Icon::Save
        | Icon::SaveTp
        | Icon::Import
        | Icon::Export
        | Icon::Machine
        | Icon::ReliefPicture
        | Icon::ImportModel
        | Icon::JobSetup
        | Icon::Sample => file_icons(&g, icon),
        Icon::SelectAll
        | Icon::Cut
        | Icon::Copy
        | Icon::Duplicate
        | Icon::Paste
        | Icon::Undo
        | Icon::Redo
        | Icon::Variables
        | Icon::Delete
        | Icon::Trash
        | Icon::Layer
        | Icon::Up
        | Icon::Down
        | Icon::Edit
        | Icon::Pin
        | Icon::Collapse
        | Icon::Validate
        | Icon::Eye
        | Icon::EyeOff
        | Icon::Locked
        | Icon::Unlocked
        | Icon::Similar
        | Icon::Bulk => edit_icons(&g, icon),
        Icon::Circle
        | Icon::Ellipse
        | Icon::Rect
        | Icon::Polygon
        | Icon::Star
        | Icon::Lines
        | Icon::Arc
        | Icon::Pencil
        | Icon::Curve
        | Icon::Spiral
        | Icon::Dome => shape_icons(&g, icon),
        Icon::Text | Icon::Measure | Icon::TextCurve | Icon::Dimension | Icon::Trace => text_icons(&g, icon),
        Icon::NodeSharp
        | Icon::NodeSmooth
        | Icon::NodeSmart
        | Icon::Select
        | Icon::Nodes
        | Icon::Join
        | Icon::Close
        | Icon::Weld
        | Icon::Subtract
        | Icon::Intersect
        | Icon::Offset
        | Icon::Trim
        | Icon::Fillet
        | Icon::Distort => node_icons(&g, icon),
        Icon::Move
        | Icon::Scale
        | Icon::Rotate
        | Icon::Mirror
        | Icon::Align
        | Icon::BlockCopy
        | Icon::CircularCopy
        | Icon::FlipAroundX
        | Icon::FlipAroundY
        | Icon::CopyAlong
        | Icon::Nest => arrange_icons(&g, icon),
        Icon::Group | Icon::Ungroup | Icon::UngroupAll | Icon::MakePiece | Icon::SelectPiece | Icon::AdjustPiece | Icon::ReleasePiece => {
            piece_icons(&g, icon)
        }
        Icon::TpGroup
        | Icon::TpProfile
        | Icon::TpPocket
        | Icon::TpDrill
        | Icon::TpEngrave
        | Icon::TpVCarve
        | Icon::TpRough
        | Icon::TpFinish
        | Icon::Tools
        | Icon::Clock
        | Icon::Preview
        | Icon::Recalc
        | Icon::ZeroPlane => toolpath_icons(&g, icon),
        Icon::TpPrism | Icon::TpTexture | Icon::TpMoulding | Icon::TpFlute | Icon::TpThread | Icon::TpPhoto | Icon::TpChamfer => {
            carving_icons(&g, icon)
        }
        Icon::Snap
        | Icon::SnapObjects
        | Icon::Grid
        | Icon::Pan
        | Icon::ZoomBox
        | Icon::ZoomFit
        | Icon::ZoomSel
        | Icon::ShowVectors
        | Icon::ShowPaths
        | Icon::ShowModel
        | Icon::SideTop
        | Icon::SideBottom
        | Icon::TileSide
        | Icon::TileStacked
        | Icon::ViewFit
        | Icon::ViewFlat
        | Icon::ViewIso
        | Icon::ViewZ
        | Icon::ViewX
        | Icon::ViewY
        | Icon::SnapShapes => view_icons(&g, icon),
        Icon::Play | Icon::Pause | Icon::Step | Icon::End | Icon::Rewind => playback_icons(&g, icon),
        Icon::RAngle
        | Icon::RDimension
        | Icon::RCoincident
        | Icon::RHorizontal
        | Icon::RVertical
        | Icon::RParallel
        | Icon::RPerpendicular
        | Icon::REqual
        | Icon::RCollinear
        | Icon::RTangent
        | Icon::RConcentric
        | Icon::RMidpoint
        | Icon::RPointOn
        | Icon::RSymmetric
        | Icon::RFixed
        | Icon::RConstruction
        | Icon::Constraint => constraint_icons(&g, icon),
    }
}

fn faded(c: Color32) -> Color32 {
    // Blended towards the panel grey, still tinted so it reads as a dimmed icon.
    let mix = |v: u8, panel: f32| (v as f32 * 0.3 + panel * 0.7) as u8;
    Color32::from_rgb(mix(c.r(), 54.0), mix(c.g(), 58.0), mix(c.b(), 66.0))
}

/// The file icons: new, open, save, import and export.
fn file_icons(g: &Ctx, icon: Icon) {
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
        _ => unreachable!("file_icons is only called for its own icons"),
    }
}

/// Selecting, clipboard and the list tools.
fn edit_icons(g: &Ctx, icon: Icon) {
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
        _ => unreachable!("edit_icons is only called for its own icons"),
    }
}

/// The drawing tools: shapes and curves.
fn shape_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::Circle => {
            g.p.circle_filled(g.at(0.0, 0.0), 8.5 * g.s, g.wash(TEAL));
            g.ring(0.0, 0.0, 8.5, TEAL, 1.6);
            // Its radius, from the middle out to a handle.
            g.line(&[(0.0, 0.0), (6.0, -6.0)], BLACK, 1.1);
            g.handle(6.0, -6.0);
        }
        Icon::Ellipse => {
            // Tilted, with its long axis drawn across.
            let (sa, ca) = (-0.45f32).sin_cos();
            let turn = |x: f32, y: f32| (x * ca - y * sa, x * sa + y * ca);
            let pts: Vec<(f32, f32)> = (0..32)
                .map(|i| {
                    let a = std::f32::consts::TAU * i as f32 / 32.0;
                    turn(10.0 * a.cos(), 5.0 * a.sin())
                })
                .collect();
            g.soft(&pts, TEAL);
            g.closed(&pts, TEAL, 1.6);
            let (e0, e1) = (turn(-10.0, 0.0), turn(10.0, 0.0));
            g.line(&[e0, e1], BLACK, 0.9);
            g.handle(e1.0, e1.1);
        }
        Icon::Rect => {
            g.p.rect_filled(g.rect_at(-9.0, -6.5, 9.0, 6.5), 3.0 * g.s, g.wash(TEAL));
            g.p.rect_stroke(g.rect_at(-9.0, -6.5, 9.0, 6.5), 3.0 * g.s, g.stroke(TEAL, 1.6), StrokeKind::Inside);
            g.handle(9.0, 6.5);
        }
        Icon::Polygon => {
            let pts: Vec<(f32, f32)> = (0..6)
                .map(|i| {
                    let a = std::f32::consts::TAU * i as f32 / 6.0;
                    (9.5 * a.cos(), 9.5 * a.sin())
                })
                .collect();
            g.soft(&pts, TEAL);
            g.closed(&pts, TEAL, 1.6);
            g.handle(9.5, 0.0);
        }
        Icon::Star => {
            let pts: Vec<(f32, f32)> = (0..12)
                .map(|i| {
                    let a = std::f32::consts::TAU * (i as f32 / 12.0 - 0.25);
                    let r = if i % 2 == 0 { 10.0 } else { 5.0 };
                    (r * a.cos(), r * a.sin())
                })
                .collect();
            g.soft(&pts, TEAL);
            g.closed(&pts, TEAL, 1.4);
        }
        Icon::Lines => {
            let pts = [(-10.0, -6.0), (-5.0, 7.0), (0.0, -2.0), (5.0, 7.0), (10.0, -6.0)];
            g.line(&pts, TEAL, 2.0);
            for q in pts {
                g.handle(q.0, q.1);
            }
        }
        Icon::Arc => {
            // An arch over a dotted chord.
            let pts: Vec<(f32, f32)> = (0..=16)
                .map(|i| {
                    let a = std::f32::consts::PI * (1.0 + i as f32 / 16.0);
                    (9.5 * a.cos(), 5.0 + 11.0 * a.sin())
                })
                .collect();
            g.line(&pts, TEAL, 2.0);
            for k in 0..5 {
                let x = -8.0 + k as f32 * 4.0;
                g.line(&[(x, 5.0), (x + 2.0, 5.0)], BLACK, 0.9);
            }
            g.handle(-9.5, 5.0);
            g.handle(9.5, 5.0);
        }
        Icon::Pencil => {
            // A pencil drawing a wavy line.
            let wave: Vec<(f32, f32)> = (0..=16)
                .map(|i| {
                    let t = i as f32 / 16.0;
                    (-10.0 + 10.0 * t, 8.0 + 2.0 * (std::f32::consts::TAU * t).sin())
                })
                .collect();
            g.line(&wave, TEAL, 1.8);
            let body = [(-1.0, 6.0), (8.5, -3.5), (11.0, -1.0), (1.5, 8.5)];
            g.closed(&body, WOOD, 1.4);
            g.line(&[(-1.0, 6.0), (0.0, 9.6), (1.5, 8.5)], WOOD_DARK, 1.4);
            g.line(&[(8.5, -3.5), (10.5, -5.5), (13.0, -3.0), (11.0, -1.0)], BLACK, 1.2);
        }
        Icon::Curve => {
            // A wave across, with the pull of one of its controls.
            let pts: Vec<(f32, f32)> = (0..=28)
                .map(|i| {
                    let t = i as f32 / 28.0;
                    (-10.0 + 20.0 * t, 5.0 * (std::f32::consts::TAU * t).sin())
                })
                .collect();
            g.line(&pts, TEAL, 2.2);
            g.line(&[(-5.0, -5.0), (-1.0, -9.0)], BLACK, 0.9);
            g.p.circle_filled(g.at(-1.0, -9.0), 1.5 * g.s, g.tone(BLACK));
            g.handle(-10.0, 0.0);
            g.handle(10.0, 0.0);
        }
        Icon::Spiral => {
            let pts: Vec<(f32, f32)> = (0..=60)
                .map(|i| {
                    let t = i as f32 / 60.0;
                    let a = std::f32::consts::TAU * 2.5 * t;
                    (9.5 * t * a.cos(), 9.5 * t * a.sin())
                })
                .collect();
            g.line(&pts, TEAL, 1.8);
            g.handle(pts[60].0, pts[60].1);
        }
        Icon::Dome => {
            g.tile();
            g.p.circle_filled(g.at(0.0, -1.0), 5.5 * g.s, g.tone(Color32::from_rgb(240, 200, 150)));
            g.p.circle_filled(g.at(-1.5, -2.5), 2.5 * g.s, g.tone(Color32::from_rgb(252, 234, 204)));
        }
        _ => unreachable!("shape_icons is only called for its own icons"),
    }
}

/// Text, dimensions and tracing.
fn text_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::Text => {
            g.p.text(g.at(-4.5, 1.0), Align2::CENTER_CENTER, "A", FontId::proportional(20.0 * g.s), g.tone(TEAL));
            g.p.text(g.at(5.0, 3.0), Align2::CENTER_CENTER, "a", FontId::proportional(14.0 * g.s), g.tone(BLACK));
        }
        Icon::Measure => {
            // A ruler laid across, with its marks.
            let r = [(-10.0, 1.0), (10.0, 1.0), (10.0, 7.0), (-10.0, 7.0)];
            g.fill(&r, WOOD);
            g.closed(&r, WOOD_DARK, 1.0);
            for k in 0..9 {
                let x = -8.0 + k as f32 * 2.0;
                let tall = if k % 2 == 0 { 3.0 } else { 1.8 };
                g.line(&[(x, 1.0), (x, 1.0 + tall)], INK, 0.8);
            }
            g.line(&[(-8.0, -6.0), (8.0, -6.0)], TEAL, 1.2);
            g.handle(-8.0, -6.0);
            g.handle(8.0, -6.0);
        }
        Icon::TextCurve => {
            // Letters riding a wave.
            let wave: Vec<(f32, f32)> = (0..=20)
                .map(|i| {
                    let t = i as f32 / 20.0;
                    (-10.0 + 20.0 * t, 6.0 + 2.5 * (std::f32::consts::TAU * t).sin())
                })
                .collect();
            g.line(&wave, TEAL, 1.4);
            for (k, ch) in ["a", "b", "c"].iter().enumerate() {
                let x = -6.0 + k as f32 * 6.0;
                let y = 6.0 + 2.5 * (std::f32::consts::TAU * ((x + 10.0) / 20.0)).sin() - 5.0;
                g.p.text(g.at(x, y), Align2::CENTER_CENTER, *ch, FontId::proportional(11.0 * g.s), g.tone(BLACK));
            }
        }
        Icon::Dimension => {
            // A part's width with its figure in a tag above.
            g.p.rect_filled(g.rect_at(-9.0, 3.0, 9.0, 9.0), 1.5 * g.s, g.wash(TEAL));
            g.p.rect_stroke(g.rect_at(-9.0, 3.0, 9.0, 9.0), 1.5 * g.s, g.stroke(TEAL, 1.2), StrokeKind::Inside);
            g.line(&[(-9.0, -1.0), (9.0, -1.0)], BLACK, 1.0);
            g.line(&[(-9.0, -3.0), (-9.0, 1.0)], BLACK, 1.0);
            g.line(&[(9.0, -3.0), (9.0, 1.0)], BLACK, 1.0);
            g.p.rect_filled(g.rect_at(-6.0, -10.5, 6.0, -3.0), 1.5 * g.s, g.tone(PAPER));
            g.p.text(g.at(0.0, -6.8), Align2::CENTER_CENTER, "12", FontId::proportional(9.0 * g.s), g.tone(BLACK));
        }
        Icon::Trace => {
            g.filled(-9.0, -8.0, 9.0, 8.0, Color32::from_rgb(70, 92, 110));
            g.fill(&[(-9.0, 8.0), (-3.0, -2.0), (2.0, 4.0), (5.0, 0.0), (9.0, 8.0)], Color32::from_rgb(130, 170, 120));
            g.p.circle_filled(g.at(4.0, -4.0), 2.0 * g.s, g.tone(YELLOW));
            g.boxed(-9.0, -8.0, 9.0, 8.0, BLUE, 1.2);
        }
        _ => unreachable!("text_icons is only called for its own icons"),
    }
}

/// Node editing and shape operations.
fn node_icons(g: &Ctx, icon: Icon) {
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
        _ => unreachable!("node_icons is only called for its own icons"),
    }
}

/// Moving, copying and turning shapes.
fn arrange_icons(g: &Ctx, icon: Icon) {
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
        _ => unreachable!("arrange_icons is only called for its own icons"),
    }
}

/// Groups and pieces.
fn piece_icons(g: &Ctx, icon: Icon) {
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
        _ => unreachable!("piece_icons is only called for its own icons"),
    }
}

/// The toolpath types and the job steps around them.
fn toolpath_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::TpGroup => {
            // A folder holding two toolpaths.
            g.closed(&[(-11.0, -7.0), (-4.0, -7.0), (-2.0, -5.0), (11.0, -5.0), (11.0, 8.0), (-11.0, 8.0)], SLATE_EDGE, 1.2);
            g.line(&[(-7.0, 0.0), (7.0, 0.0)], TEAL, 1.8);
            g.line(&[(-7.0, 4.0), (4.0, 4.0)], TEAL, 1.8);
        }
        Icon::TpProfile => {
            g.plate();
            g.p.rect_stroke(g.rect_at(-6.5, -5.5, 6.5, 5.5), 2.5 * g.s, g.stroke(TEAL, 1.8), StrokeKind::Middle);
            // Which way the cut goes round.
            g.line(&[(-1.5, -8.0), (1.5, -5.5), (-1.5, -3.0)], BLACK, 1.3);
        }
        Icon::TpPocket => {
            g.plate();
            g.p.rect_filled(g.rect_at(-7.0, -6.0, 7.0, 6.0), 2.5 * g.s, g.wash(TEAL));
            for (k, r) in [(0.0, 2.5), (2.6, 1.6), (5.0, 0.8)] {
                g.p.rect_stroke(g.rect_at(-7.0 + k, -6.0 + k, 7.0 - k, 6.0 - k), r * g.s, g.stroke(TEAL, 1.3), StrokeKind::Middle);
            }
        }
        Icon::TpDrill => {
            g.plate();
            for (x, y) in [(-5.0, 3.0), (0.0, -3.5), (5.0, 3.0)] {
                g.ring(x, y, 2.6, TEAL, 1.3);
                g.line(&[(x - 4.0, y), (x + 4.0, y)], BLACK, 0.7);
                g.line(&[(x, y - 4.0), (x, y + 4.0)], BLACK, 0.7);
            }
        }
        Icon::TpEngrave => {
            g.plate();
            // A single line, as an engraving tool follows it.
            let pts: Vec<(f32, f32)> = (0..=40)
                .map(|i| {
                    let t = i as f32 / 40.0;
                    let a = std::f32::consts::TAU * 1.5 * t;
                    (-8.0 + 16.0 * t + 2.5 * a.sin(), 3.0 - 5.0 * a.cos() * (1.0 - t * 0.4))
                })
                .collect();
            g.line(&pts, TEAL, 1.4);
        }
        Icon::TpVCarve => {
            g.plate();
            // The groove a V-bit leaves, seen end on.
            g.soft(&[(-4.0, -3.0), (4.0, -3.0), (0.0, 6.0)], TEAL);
            g.line(&[(-9.0, -3.0), (-4.0, -3.0), (0.0, 6.0), (4.0, -3.0), (9.0, -3.0)], TEAL, 1.6);
        }
        Icon::TpRough => {
            g.plate();
            // Terraces, level by level.
            g.line(
                &[
                    (-9.0, 6.5),
                    (-9.0, 3.0),
                    (-5.5, 3.0),
                    (-5.5, -0.5),
                    (-2.0, -0.5),
                    (-2.0, -4.0),
                    (2.0, -4.0),
                    (2.0, -0.5),
                    (5.5, -0.5),
                    (5.5, 3.0),
                    (9.0, 3.0),
                    (9.0, 6.5),
                ],
                TEAL,
                1.6,
            );
        }
        Icon::TpFinish => {
            g.plate();
            // A smooth hill, with the fine passes that leave it so.
            let hill: Vec<(f32, f32)> = (0..=20)
                .map(|i| {
                    let t = i as f32 / 20.0 * 2.0 - 1.0;
                    (t * 9.0, 6.0 - 10.0 * (1.0 - t * t))
                })
                .collect();
            for k in -3..=3 {
                let x = k as f32 * 2.4;
                let t = x / 9.0;
                g.line(&[(x, 6.5), (x, 6.0 - 10.0 * (1.0 - t * t) + 1.0)], SLATE_EDGE, 0.8);
            }
            g.line(&hill, TEAL, 1.8);
        }
        Icon::Tools => {
            // One bit: its shank and its flutes, upright.
            g.filled(-2.5, -10.0, 2.5, -1.0, SLATE_EDGE);
            g.fill(&[(-3.0, -1.0), (3.0, -1.0), (3.0, 7.0), (0.0, 10.0), (-3.0, 7.0)], TEAL);
            for y in [1.0, 4.0, 7.0] {
                g.line(&[(-3.0, y + 1.5), (3.0, y - 1.5)], INK, 1.0);
            }
        }
        Icon::Clock => {
            // A stopwatch.
            g.p.circle_filled(g.at(0.0, 2.0), 8.0 * g.s, g.tone(SLATE));
            g.ring(0.0, 2.0, 8.0, TEAL, 1.6);
            g.filled(-2.0, -10.0, 2.0, -7.0, TEAL);
            g.line(&[(0.0, 2.0), (3.5, -2.5)], BLACK, 1.4);
        }
        Icon::Preview => {
            g.plate();
            g.fill(&[(-4.0, -6.0), (6.5, 0.0), (-4.0, 6.0)], TEAL);
        }
        Icon::Recalc => {
            // Two arrows chasing each other round.
            for half in [0.0f32, 0.5] {
                let pts: Vec<(f32, f32)> = (0..=12)
                    .map(|i| {
                        let a = std::f32::consts::TAU * (half + 0.05 + 0.36 * i as f32 / 12.0);
                        (8.0 * a.cos(), 8.0 * a.sin())
                    })
                    .collect();
                g.line(&pts, TEAL, 2.0);
                let a = std::f32::consts::TAU * (half + 0.41);
                let (tx, ty) = (8.0 * a.cos(), 8.0 * a.sin());
                let (dx, dy) = (-a.sin(), a.cos());
                g.fill(&[(tx + dx * 3.5, ty + dy * 3.5), (tx - dy * 3.0, ty + dx * 3.0), (tx + dy * 3.0, ty - dx * 3.0)], TEAL);
            }
        }
        // A thin flat slab with a dish sunk in it.
        Icon::ZeroPlane => {
            g.fill(&[(-9.0, 0.0), (0.0, -5.0), (9.0, 0.0), (0.0, 5.0)], WOOD);
            g.fill(&[(-9.0, 0.0), (0.0, 5.0), (0.0, 8.0), (-9.0, 3.0)], WOOD_DARK);
            g.fill(&[(9.0, 0.0), (0.0, 5.0), (0.0, 8.0), (9.0, 3.0)], Color32::from_rgb(160, 118, 72));
            g.fill(&[(-4.0, 0.0), (0.0, -2.2), (4.0, 0.0), (0.0, 2.2)], WOOD_DARK);
            g.line(&[(-9.0, 0.0), (0.0, -5.0), (9.0, 0.0), (9.0, 3.0), (0.0, 8.0), (-9.0, 3.0), (-9.0, 0.0)], BLUE, 1.1);
        }
        _ => unreachable!("toolpath_icons is only called for its own icons"),
    }
}

/// The relief, texture and edge toolpath types.
fn carving_icons(g: &Ctx, icon: Icon) {
    match icon {
        Icon::TpPrism => {
            g.plate();
            g.soft(&[(-8.0, 6.0), (0.0, -6.0), (8.0, 6.0)], TEAL);
            g.closed(&[(-8.0, 6.0), (0.0, -6.0), (8.0, 6.0)], TEAL, 1.5);
            g.line(&[(0.0, -6.0), (0.0, 6.0)], BLACK, 0.8);
        }
        Icon::TpTexture => {
            g.plate();
            // Rows of little scoops.
            for (row, y) in [(0, -3.5), (1, 3.5)] {
                for k in 0..4 {
                    let x0 = -8.0 + k as f32 * 4.5 + if row == 1 { 2.2 } else { 0.0 };
                    let cup: Vec<(f32, f32)> = (0..=8)
                        .map(|i| {
                            let a = std::f32::consts::PI * i as f32 / 8.0;
                            (x0 + 1.8 - 1.8 * a.cos(), y + 1.8 * a.sin())
                        })
                        .collect();
                    g.line(&cup, TEAL, 1.2);
                }
            }
        }
        Icon::TpMoulding => {
            g.plate();
            // A moulding's profile: an S, standing on its back.
            let ogee: Vec<(f32, f32)> = (0..=20)
                .map(|i| {
                    let t = i as f32 / 20.0;
                    (
                        -7.0 + 14.0 * t,
                        -6.0 + 12.0 * (0.5 - 0.5 * (std::f32::consts::PI * t).cos()) + 2.0 * (std::f32::consts::TAU * t).sin(),
                    )
                })
                .collect();
            let mut shape = ogee.clone();
            shape.push((7.0, 7.0));
            shape.push((-7.0, 7.0));
            g.soft(&shape, TEAL);
            g.line(&ogee, TEAL, 1.6);
            g.line(&[(-7.0, -6.0), (-7.0, 7.0), (7.0, 7.0)], BLACK, 0.9);
        }
        Icon::TpFlute => {
            g.plate();
            // Slots that taper in and out, side by side.
            for y in [-5.0, 0.0, 5.0] {
                let lens: Vec<(f32, f32)> = (0..16)
                    .map(|i| {
                        let a = std::f32::consts::TAU * i as f32 / 16.0;
                        (8.0 * a.cos(), y + 1.6 * a.sin())
                    })
                    .collect();
                g.soft(&lens, TEAL);
                g.closed(&lens, TEAL, 1.1);
            }
        }
        Icon::TpThread => {
            // A bolt's shank with its thread: slanted ridges down a post.
            g.filled(-4.0, -9.0, 4.0, 9.0, SLATE_EDGE);
            for k in 0..6 {
                let y = -8.0 + k as f32 * 3.2;
                g.line(&[(-6.0, y + 1.2), (6.0, y - 1.2)], TEAL, 1.6);
            }
        }
        Icon::TpPhoto => {
            g.plate();
            // Grooves across, widest round a dark spot in the middle: a picture drawn by grooves.
            for y in [-6.0f32, -3.0, 0.0, 3.0, 6.0] {
                let half = |x: f32| 0.35 + 1.25 * (-(x * x + y * y * 1.4) / 26.0).exp();
                let xs: Vec<f32> = (0..=12).map(|i| -8.0 + 16.0 * i as f32 / 12.0).collect();
                let groove: Vec<(f32, f32)> =
                    xs.iter().map(|&x| (x, y - half(x))).chain(xs.iter().rev().map(|&x| (x, y + half(x)))).collect();
                g.soft(&groove, TEAL);
                g.closed(&groove, TEAL, 0.9);
            }
        }
        Icon::TpChamfer => {
            g.plate();
            // An edge with its corner cut at an angle.
            g.soft(&[(-8.0, -5.0), (2.0, -5.0), (8.0, 1.0), (8.0, 7.0), (-8.0, 7.0)], SLATE_EDGE);
            g.line(&[(-8.0, -5.0), (2.0, -5.0)], BLACK, 1.0);
            g.line(&[(2.0, -5.0), (8.0, 1.0)], TEAL, 2.2);
            g.line(&[(8.0, 1.0), (8.0, 7.0)], BLACK, 1.0);
        }
        _ => unreachable!("carving_icons is only called for its own icons"),
    }
}

/// Snapping, zooming, windows and the 3D views.
fn view_icons(g: &Ctx, icon: Icon) {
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
        _ => unreachable!("view_icons is only called for its own icons"),
    }
}

/// The simulation controls.
fn playback_icons(g: &Ctx, icon: Icon) {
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
        _ => unreachable!("playback_icons is only called for its own icons"),
    }
}

/// The sketch constraints.
fn constraint_icons(g: &Ctx, icon: Icon) {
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
        _ => unreachable!("constraint_icons is only called for its own icons"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every icon stays inside its own square, give or take a stroke's width: one that drew
    /// further would leave lines across the panel.
    #[test]
    fn every_icon_stays_in_its_square() {
        let ctx = egui::Context::default();
        let shown: Vec<Icon> = {
            use Icon::*;
            vec![
                New,
                Open,
                Save,
                Import,
                Export,
                SelectAll,
                Cut,
                Copy,
                Paste,
                Undo,
                Redo,
                Circle,
                Ellipse,
                Rect,
                Polygon,
                Star,
                Lines,
                Arc,
                Curve,
                Spiral,
                Text,
                Measure,
                Move,
                Scale,
                Rotate,
                Mirror,
                Align,
                Select,
                Nodes,
                Group,
                Ungroup,
                UngroupAll,
                MakePiece,
                SelectPiece,
                AdjustPiece,
                ReleasePiece,
                Join,
                Close,
                Weld,
                Subtract,
                Intersect,
                Delete,
                Offset,
                BlockCopy,
                CircularCopy,
                Dome,
                Layer,
                Up,
                Down,
                TpProfile,
                TpPocket,
                TpDrill,
                TpEngrave,
                TpVCarve,
                TpRough,
                TpFinish,
                Tools,
                Edit,
                Duplicate,
                Trash,
                Clock,
                Preview,
                Recalc,
                SaveTp,
                Snap,
                SnapObjects,
                Grid,
                Pan,
                ZoomBox,
                ZoomFit,
                ZoomSel,
                ShowVectors,
                ShowPaths,
                ShowModel,
                TileSide,
                TileStacked,
                FlipAroundX,
                FlipAroundY,
                SideTop,
                SideBottom,
                ViewFit,
                ViewIso,
                ViewFlat,
                ViewZ,
                ViewX,
                ViewY,
                Play,
                Pause,
                Step,
                End,
                Rewind,
                Pin,
                Collapse,
                Doc,
                Folder,
                Sample,
                TextCurve,
                Dimension,
                Trim,
                Fillet,
                Validate,
                CopyAlong,
                Nest,
                TpPrism,
                TpTexture,
                TpMoulding,
                Eye,
                EyeOff,
                Locked,
                Unlocked,
                Similar,
                Bulk,
                Constraint,
                Trace,
                Distort,
                JobSetup,
                ReliefPicture,
                ImportModel,
                ZeroPlane,
                TpFlute,
                TpChamfer,
                SnapShapes,
                Machine,
                TpThread,
                TpPhoto,
            ]
        };
        for icon in shown {
            let square = Rect::from_min_size(egui::pos2(100.0, 100.0), vec2(24.0, 24.0));
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let p = ui.painter().with_clip_rect(Rect::EVERYTHING);
                paint(&p, square, icon, true);
            });
            // No screen takes the font picture here: drop it on purpose, as the library asks.
            out.textures_delta.clear();
            // The points actually drawn, after the edges are smoothed.
            let reach = square.expand(4.0);
            let shapes: Vec<_> = out
                .shapes
                .into_iter()
                .filter(|c| {
                    let r = c.shape.visual_bounding_rect();
                    !r.is_positive() || r.min.x > 90.0
                })
                .collect();
            for prim in ctx.tessellate(shapes, 1.0) {
                if let egui::epaint::Primitive::Mesh(mesh) = prim.primitive {
                    for v in &mesh.vertices {
                        assert!(reach.contains(v.pos), "{icon:?} draws at {:?}, outside {square:?}", v.pos);
                    }
                }
            }
        }
    }
}
