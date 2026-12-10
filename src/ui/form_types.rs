//! The interface's choices and forms: the screens, tools, tabs and the drawing, transform and shape forms.

use crate::cam::toolpath::Op;
use crate::geom::{self, P};
use crate::model3d::relief::{Combine, Profile};
use crate::ui::app::*;
use serde::{Deserialize, Serialize};

/// The Tile Windows Horizontal command.
pub(super) const TILE_HORIZONTAL_COMMAND: u32 = 57651;
/// The Tile Windows Vertical command.
pub(super) const TILE_VERTICAL_COMMAND: u32 = 57652;
/// The Cascade Windows command.
pub(super) const CASCADE_COMMAND: u32 = 57650;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Screen {
    Start,
    Work,
}

/// What would drop the project on screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Leave {
    Close,
    New,
    Open,
    /// Back to the first screen, with the window still open.
    ToStart,
    /// To the project in `recent_wanted`.
    Recent,
    /// To a new project from the template in `project_templates`.
    Template,
}

/// Both views at once, laid out by the Tile Windows commands.
/// The view in use goes first: on the left side by side, at the top one above the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Tiling {
    /// Tile Windows Vertical (`Page Up`).
    SideBySide,
    /// Tile Windows Horizontal (`Page Down`).
    Stacked,
}

/// Which workspace shows, as Affinity's personas: drawing and modelling, or machining. Each has
/// its own panels; the other's are put away until it's chosen. `Both` shows the two side by side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Persona {
    Both,
    Design,
    Machining,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum LeftTab {
    Drawing,
    Modeling,
    Clipart,
    Layers,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum DrawKind {
    Circle,
    Ellipse,
    Rect,
    Polygon,
    Star,
    Polyline,
    Arc,
    Curve,
    Spiral,
    Text,
}

/// The sums one shape was typed with: by field ("w", "h", "r", "d", "x", "y"...), and the point of
/// its box X and Y place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct ShapeFormulas {
    pub values: std::collections::BTreeMap<String, String>,
    pub anchor: Datum,
}

/// The values of the open "Draw ..." form.
#[derive(Clone, Debug)]
pub(super) struct DrawForm {
    pub kind: DrawKind,
    pub c: P,
    pub r: f64,
    pub use_dia: bool,
    pub rx: f64,
    pub ry: f64,
    pub w: f64,
    pub h: f64,
    pub corner: f64,
    pub sides: usize,
    pub inner: f64,
    pub start: f64,
    pub sweep: f64,
    pub turns: f64,
    pub text: String,
    pub text_height: f64,
    pub text_style: crate::fonts::TextStyle,
    /// How much of a shape the text fills when fitted to it, in percent.
    pub fill_percent: f64,
    /// Auto layout in the selected shape: the margin, and whether the letters spread to the width.
    pub text_margin: crate::fonts::Margin,
    pub spread_letters: bool,
    pub editing: Option<u64>,
    pub points: Vec<P>,
    /// The Next Point fields of the line tool, relative to the last point where it applies.
    pub next: P,
    pub delta: P,
    pub step: [f64; 2],
    /// The point of the shape X and Y place: a corner, the middle of a side, or the middle.
    pub anchor: Datum,
    /// X and Y counted from the same point of the other selected shapes' box, rather than from
    /// the job's zero.
    pub relative: bool,
    /// The box of the shapes chosen when the form opened, which X and Y can count from.
    pub reference: Option<(P, P)>,
    /// The sums typed in its boxes, kept with the shape so variables can change it later.
    pub formulas: std::collections::BTreeMap<String, String>,
}

impl DrawForm {
    pub(super) fn new(kind: DrawKind, job: &Job) -> Self {
        let size = job.width.min(job.height);
        DrawForm {
            kind,
            c: [job.width / 2.0, job.height / 2.0],
            r: size * 0.12,
            use_dia: false,
            rx: size * 0.2,
            ry: size * 0.12,
            w: size * 0.4,
            h: size * 0.25,
            corner: 0.0,
            sides: 6,
            inner: size * 0.05,
            start: 0.0,
            sweep: 180.0,
            turns: 3.0,
            text: crate::i18n::tr("Text").into(),
            text_height: size * 0.1,
            text_style: Default::default(),
            fill_percent: crate::fonts::FILL_PERCENT,
            text_margin: crate::fonts::Margin::None,
            spread_letters: false,
            editing: None,
            points: Vec::new(),
            next: [0.0, 0.0],
            delta: [0.0, 0.0],
            step: [0.0, 0.0],
            anchor: Datum::Centre,
            relative: false,
            reference: None,
            formulas: Default::default(),
        }
    }

    /// The sizes and choices of `last`, the same kind's form as last left: not where it was, what it
    /// was changing, or the points of a line.
    pub(super) fn take_settings(&mut self, last: &DrawForm) {
        if last.kind != self.kind {
            return;
        }
        (self.r, self.use_dia, self.rx, self.ry, self.w, self.h, self.corner) =
            (last.r, last.use_dia, last.rx, last.ry, last.w, last.h, last.corner);
        (self.sides, self.inner, self.start, self.sweep, self.turns) = (last.sides, last.inner, last.start, last.sweep, last.turns);
        (self.text_height, self.text_style, self.fill_percent, self.text_margin, self.spread_letters) =
            (last.text_height, last.text_style.clone(), last.fill_percent, last.text_margin, last.spread_letters);
        (self.anchor, self.relative) = (last.anchor, last.relative);
    }

    pub(super) fn prim(&self) -> Option<Prim> {
        let c = self.c;
        Some(match self.kind {
            DrawKind::Circle => Prim::Circle { c, r: self.r },
            DrawKind::Ellipse => Prim::Ellipse { c, rx: self.rx, ry: self.ry },
            DrawKind::Rect => Prim::Rect { c, w: self.w, h: self.h, corner: self.corner },
            DrawKind::Polygon => Prim::Polygon { c, r: self.r, sides: self.sides },
            DrawKind::Star => Prim::Star { c, outer: self.r, inner: self.inner, points: self.sides },
            DrawKind::Spiral => Prim::Spiral { c, r: self.r, turns: self.turns },
            DrawKind::Arc => Prim::Arc { c, r: self.r, start: self.start, sweep: self.sweep },
            DrawKind::Text => Prim::Text { at: c, height: self.text_height, text: self.text.clone(), style: self.text_style.clone() },
            DrawKind::Polyline | DrawKind::Curve => return None,
        })
    }

    /// Fills the form from a shape as it is now, including one that no longer remembers what
    /// it was drawn as (imported, say) but still has the form. False when it is another kind.
    pub(super) fn load_shape(&mut self, v: &Vector) -> bool {
        // What it was drawn as only counts if it still looks like that.
        let still_true = v.prim.paths().len() == v.paths.len()
            && v.prim.paths().iter().zip(&v.paths).all(|(p, q)| {
                p.closed == q.closed
                    && p.pts.len() == q.pts.len()
                    && p.pts.iter().zip(&q.pts).all(|(a, b)| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() < geom::NEAR)
            });
        if still_true && self.load(v.id, &v.prim) {
            return true;
        }
        let [only] = v.paths.as_slice() else { return false };
        match self.kind {
            DrawKind::Circle => {
                let Some((c, r)) = geom::as_circle(only) else { return false };
                self.c = c;
                self.r = r;
            }
            DrawKind::Ellipse => {
                let Some((c, rx, ry)) = geom::as_ellipse(only) else { return false };
                self.c = c;
                self.rx = rx;
                self.ry = ry;
            }
            DrawKind::Rect => {
                if !geom::is_rectangle(only) {
                    return false;
                }
                let Some((lo, hi)) = geom::bbox(&v.paths) else { return false };
                self.c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
                self.w = hi[0] - lo[0];
                self.h = hi[1] - lo[1];
                self.corner = 0.0;
            }
            _ => return false,
        }
        self.editing = Some(v.id);
        true
    }

    /// Sets the field a formula is kept for ("x" and "y" aside, which depend on the shape's box).
    pub(super) fn set_field(&mut self, key: &str, v: f64) {
        match key {
            "r" => self.r = v,
            "d" => self.r = v / 2.0,
            "rx" => self.rx = v,
            "ry" => self.ry = v,
            "w" => self.w = v,
            "h" => self.h = v,
            "corner" => self.corner = v,
            "inner" => self.inner = v,
            "turns" => self.turns = v,
            "start" => self.start = v,
            "sweep" => self.sweep = v,
            "text_height" => self.text_height = v,
            _ => {}
        }
    }

    /// The length of one side of a polygon of `sides` sides whose corners lie `r` from its middle.
    pub(super) fn side_of(r: f64, sides: usize) -> f64 {
        2.0 * r * (std::f64::consts::PI / sides.clamp(3, 1000) as f64).sin()
    }

    /// The radius (middle to a corner) of a polygon of `sides` sides each `side` long.
    pub(super) fn radius_for_side(side: f64, sides: usize) -> f64 {
        side / (2.0 * (std::f64::consts::PI / sides.clamp(3, 1000) as f64).sin())
    }

    /// The kind of form that draws this shape.
    pub(super) fn kind_of(prim: &Prim) -> Option<DrawKind> {
        Some(match prim {
            Prim::Circle { .. } => DrawKind::Circle,
            Prim::Ellipse { .. } => DrawKind::Ellipse,
            Prim::Rect { .. } => DrawKind::Rect,
            Prim::Polygon { .. } => DrawKind::Polygon,
            Prim::Star { .. } => DrawKind::Star,
            Prim::Spiral { .. } => DrawKind::Spiral,
            Prim::Arc { .. } => DrawKind::Arc,
            Prim::Text { .. } => DrawKind::Text,
            _ => return None,
        })
    }

    /// Fills the form from what a shape was drawn as; false when that is another kind.
    pub(super) fn load(&mut self, id: u64, prim: &Prim) -> bool {
        match (self.kind, prim) {
            (DrawKind::Circle, Prim::Circle { c, r }) => {
                self.c = *c;
                self.r = *r;
            }
            (DrawKind::Ellipse, Prim::Ellipse { c, rx, ry }) => {
                self.c = *c;
                self.rx = *rx;
                self.ry = *ry;
            }
            (DrawKind::Rect, Prim::Rect { c, w, h, corner }) => {
                self.c = *c;
                self.w = *w;
                self.h = *h;
                self.corner = *corner;
            }
            (DrawKind::Polygon, Prim::Polygon { c, r, sides }) => {
                self.c = *c;
                self.r = *r;
                self.sides = *sides;
            }
            (DrawKind::Star, Prim::Star { c, outer, inner, points }) => {
                self.c = *c;
                self.r = *outer;
                self.inner = *inner;
                self.sides = *points;
            }
            (DrawKind::Spiral, Prim::Spiral { c, r, turns }) => {
                self.c = *c;
                self.r = *r;
                self.turns = *turns;
            }
            (DrawKind::Arc, Prim::Arc { c, r, start, sweep }) => {
                self.c = *c;
                self.r = *r;
                self.start = *start;
                self.sweep = *sweep;
            }
            (DrawKind::Text, Prim::Text { at, height, text, style }) => {
                self.c = *at;
                self.text_height = *height;
                self.text = text.clone();
                self.text_style = style.clone();
            }
            _ => return false,
        }
        self.editing = Some(id);
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Xform {
    Move,
    Scale,
    Rotate,
    Mirror,
    Align,
    Offset,
    BlockCopy,
    CircularCopy,
    CopyAlong,
    Join,
    Fillet,
    Trim,
    Validate,
    Dimension,
    Nest,
    TextOnCurve,
    Bulk,
    Constraints,
    Distort,
    /// Create Vector Texture: wavy lines across the chosen shapes or the material.
    WaveTexture,
}

#[derive(Clone, Debug)]
pub(super) struct XformForm {
    pub kind: Xform,
    pub anchor: Datum,
    pub dx: f64,
    pub dy: f64,
    pub absolute: bool,
    pub sx: f64,
    pub sy: f64,
    pub keep_ratio: bool,
    /// Sizing, mirroring and distorting follow the box of a turned shape.
    pub own_box: bool,
    pub angle: f64,
    pub pivot: P,
    pub distance: f64,
    pub outward: bool,
    /// An offset's outline has sharp corners, rather than round ones.
    pub sharp_corners: bool,
    pub cols: usize,
    pub rows: usize,
    pub count: usize,
    pub use_offset: bool,
    /// The copies go left of the first rather than right, and down rather than up (the person asked for both ways).
    pub copy_left: bool,
    pub copy_down: bool,
    /// The machine's X/Y zero only, from Edit > Move X/Y Zero (the Move form itself moves shapes).
    pub zero_only: bool,
    pub shift: P,
    pub group: bool,
    pub rotate_copies: bool,
    pub total_angle: bool,
    pub copy: bool,
    pub about_job: bool,
    pub copy_circles: bool,
    pub by_number: bool,
    pub even: bool,
    pub align: bool,
    pub new_layer: bool,
    pub reverse: bool,
    pub size: f64,
    pub spacing: f64,
    pub fillet: crate::ui::drawing::edit::FilletKind,
    pub dim: crate::ui::drawing::types::DimKind,
    pub decimals: usize,
    pub text: String,
    pub rejoin: bool,
    pub tool_dia: f64,
    pub clearance: f64,
    pub border: f64,
    pub along_x: bool,
    /// Nesting may turn parts, in steps of this many degrees.
    pub nest_turn: bool,
    pub nest_step: f64,
    /// Small parts may go in the holes of bigger ones.
    pub part_in_part: bool,
    /// The last shape chosen is the outline to nest in, instead of the sheet ("Last vector is
    /// nest boundary").
    pub into_boundary: bool,
    /// Nest by each part's true shape rather than its box, and let parts be mirrored to fit
    /// ("Mirror parts to find best fit").
    pub by_shape: bool,
    pub nest_mirror: bool,
    /// Text on a curve: where along it, as a share of its length, when it was slid there.
    pub curve_share: Option<f64>,
    /// Which sheet nesting fills, and what it does with what's there.
    pub nest: crate::ui::drawing::types::Where,
    /// Set Size and Rotate: treat each selected shape on its own.
    pub each: bool,
    pub constraint: Option<crate::ui::drawing::constraints::Kind>,
    pub smart: bool,
    pub dim_mode: crate::ui::drawing::types::DimMode,
    pub envelope_kind: crate::ui::drawing::types::EnvelopeKind,
    /// Bulk edit: the new sizes, and which ones to apply.
    pub bulk_d: f64,
    pub bulk_w: f64,
    pub bulk_h: f64,
    /// With one of the two set: the other follows, each shape keeping its proportions.
    pub bulk_ratio: bool,
    pub set_d: bool,
    pub set_w: bool,
    pub set_h: bool,
    pub tolerance: f64,
    pub layer_only: bool,
    /// Create Vector Texture: the waves (spacing and angle are the form's own).
    pub wave_variation: f64,
    pub wave_amplitude: f64,
    pub wave_length: f64,
    pub wave_noise: f64,
    /// The lines go on a layer of this name, made if it isn't there.
    pub wave_layer: bool,
    pub wave_layer_name: String,
}

impl XformForm {
    pub(super) fn new(kind: Xform, job: &Job) -> Self {
        let unit = if job.units == Units::Mm { 25.4 } else { 1.0 };
        XformForm {
            kind,
            anchor: if kind == Xform::Nest { Datum::BottomLeft } else { Datum::Centre },
            dx: 0.0,
            dy: 0.0,
            absolute: true,
            sx: 100.0,
            sy: 100.0,
            keep_ratio: true,
            own_box: true,
            angle: if kind == Xform::CircularCopy { 360.0 } else { 0.0 },
            pivot: [job.width / 2.0, job.height / 2.0],
            distance: match kind {
                Xform::Join => 0.0004 * unit,
                Xform::Fillet => 0.2 * unit,
                Xform::Dimension => 0.1 * unit,
                Xform::CopyAlong => 1.0 * unit,
                Xform::TextOnCurve => 0.0,
                _ => job.width.min(job.height) * 0.025,
            },
            outward: true,
            sharp_corners: false,
            cols: 2,
            rows: 2,
            count: if kind == Xform::CopyAlong { 6 } else { 12 },
            use_offset: false,
            copy_left: false,
            copy_down: false,
            zero_only: false,
            shift: [0.0, 0.0],
            group: false,
            rotate_copies: true,
            total_angle: true,
            copy: false,
            about_job: false,
            copy_circles: false,
            by_number: false,
            even: true,
            align: true,
            new_layer: kind == Xform::CopyAlong,
            reverse: false,
            size: if kind == Xform::CopyAlong { 0.1 * unit } else { 0.2 * unit },
            spacing: if kind == Xform::WaveTexture { 3.0 / 25.4 * unit } else { 1.0 },
            fillet: crate::ui::drawing::edit::FilletKind::Normal,
            dim: crate::ui::drawing::types::DimKind::Length,
            decimals: 4,
            text: String::new(),
            rejoin: true,
            tool_dia: 0.25 * unit,
            clearance: 0.0,
            border: 0.25 * unit,
            along_x: true,
            nest_turn: true,
            part_in_part: true,
            into_boundary: false,
            by_shape: false,
            nest_mirror: false,
            curve_share: None,
            nest: Default::default(),
            nest_step: crate::ui::drawing::nesting::NEST_FORM_STEP,
            each: false,
            constraint: None,
            smart: false,
            dim_mode: crate::ui::drawing::types::DimMode::Smart,
            envelope_kind: crate::ui::drawing::types::EnvelopeKind::BoundingBox,
            bulk_d: 0.0,
            bulk_w: 0.0,
            bulk_h: 0.0,
            bulk_ratio: false,
            set_d: true,
            set_w: true,
            set_h: true,
            tolerance: job.width.max(job.height) * 1e-3,
            layer_only: false,
            wave_variation: 0.0,
            wave_amplitude: 40.0 / 25.4 * unit,
            wave_length: 100.0 / 25.4 * unit,
            wave_noise: 0.0,
            wave_layer: false,
            wave_layer_name: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct ShapeForm {
    pub profile: Profile,
    pub height: f64,
    pub base: f64,
    pub combine: Combine,
    pub shaping: crate::model3d::shaping::Shaping,
    pub editing: Option<usize>,
}

#[derive(Clone, Debug)]
pub(super) enum LeftForm {
    None,
    Job { backup: Option<Box<Doc>>, first: bool },
    Draw(DrawForm),
    Xform(XformForm),
    Shape(ShapeForm),
    Trace(Box<crate::ui::drawing::bitmap::TraceForm>),
    Relief(Box<crate::ui::model::relief_import::ReliefForm>),
}

#[derive(Clone, Debug)]
pub(super) enum RightMode {
    List,
    Op { op: Box<Op>, editing: Option<usize>, tab: usize, error: Option<String> },
    Preview,
    Material(Box<Doc>),
    Save,
    Machines,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Tool2 {
    Select,
    Nodes,
    Measure,
    /// Drawing by hand (`pencil.rs`).
    Pencil,
    ZoomBox,
    Pan,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Machined {
    Material,
    Global,
    Toolpath,
}

/// The animated carve preview.
#[derive(Clone, Debug, Default)]
pub(super) struct Anim {
    pub queue: Vec<usize>,
    pub at: usize,
    pub step: usize,
    pub playing: bool,
    pub tool_at: Option<([f64; 3], usize)>,
    /// Straight to the end, as fast as can be without holding up the window.
    pub rush: bool,
    /// When optimised toolpath groups are carved: the toolpaths as the machine file will cut
    /// them, each with the list place of the toolpath it comes from; `queue` then counts in here.
    pub staged: Vec<(usize, Toolpath)>,
}
