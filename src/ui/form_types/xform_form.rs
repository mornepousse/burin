//! `XformForm`: the form of the tools that change shapes, and the list of those tools.

use crate::geom::{FilletKind, P};
use crate::project::constraints::{DimMode, Kind};
use crate::project::nesting::Where;
use crate::project::{Datum, Job, Units};
use crate::ui::drawing::nesting::NEST_FORM_STEP;
use crate::ui::drawing::types::{DimKind, EnvelopeKind};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) enum Xform {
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
pub(in crate::ui) struct XformForm {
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
    /// An offset drawn both outside and inside, whatever `outward` says.
    pub offset_both: bool,
    /// The shapes offset are removed, only their new outlines kept.
    pub drop_original: bool,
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
    pub fillet: FilletKind,
    pub dim: DimKind,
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
    pub nest: Where,
    /// Set Size and Rotate: treat each selected shape on its own.
    pub each: bool,
    pub constraint: Option<Kind>,
    pub smart: bool,
    pub dim_mode: DimMode,
    pub envelope_kind: EnvelopeKind,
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
    /// The values and choices of `last`, the same kind's form as last left, in the same unit: not
    /// what it was pointed at (its centre, the zero, the shapes it was nesting, a rule picked).
    pub(in crate::ui) fn take_settings(&mut self, last: &XformForm) {
        if last.kind != self.kind {
            return;
        }
        let kept = XformForm {
            kind: self.kind,
            // The size form opens at the size the shapes have: a percentage of other shapes means nothing here.
            sx: self.sx,
            sy: self.sy,
            dx: self.dx,
            dy: self.dy,
            pivot: self.pivot,
            zero_only: self.zero_only,
            shift: self.shift,
            text: std::mem::take(&mut self.text),
            curve_share: self.curve_share,
            nest: std::mem::take(&mut self.nest),
            constraint: self.constraint,
            bulk_d: self.bulk_d,
            bulk_w: self.bulk_w,
            bulk_h: self.bulk_h,
            ..last.clone()
        };
        *self = kept;
        // Copies in a block keep their spacing, and a move by so much its distance.
        if self.kind == Xform::BlockCopy || self.kind == Xform::Move && !last.absolute {
            (self.dx, self.dy) = (last.dx, last.dy);
        }
    }

    pub(in crate::ui) fn new(kind: Xform, job: &Job) -> Self {
        let unit = if job.units == Units::Mm { 25.4 } else { 1.0 };
        // A round 5 mm, or 0.2 inch.
        let small = if job.units == Units::Mm { 5.0 } else { 0.2 };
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
            pivot: [job.width() / 2.0, job.height() / 2.0],
            distance: match kind {
                Xform::Join => 0.0004 * unit,
                Xform::Fillet | Xform::Offset => small,
                Xform::Dimension => 0.1 * unit,
                Xform::CopyAlong => 1.0 * unit,
                Xform::TextOnCurve => 0.0,
                _ => job.width().min(job.height()) * 0.025,
            },
            outward: true,
            offset_both: false,
            drop_original: false,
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
            spacing: if kind == Xform::WaveTexture { job.units.default_length(3.0) } else { 1.0 },
            fillet: FilletKind::Normal,
            dim: DimKind::Length,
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
            nest_step: NEST_FORM_STEP,
            each: false,
            constraint: None,
            smart: false,
            dim_mode: DimMode::Smart,
            envelope_kind: EnvelopeKind::BoundingBox,
            bulk_d: 0.0,
            bulk_w: 0.0,
            bulk_h: 0.0,
            bulk_ratio: false,
            set_d: true,
            set_w: true,
            set_h: true,
            tolerance: job.width().max(job.height()) * 1e-3,
            layer_only: false,
            wave_variation: 0.0,
            wave_amplitude: job.units.default_length(40.0),
            wave_length: job.units.default_length(100.0),
            wave_noise: 0.0,
            wave_layer: false,
            wave_layer_name: String::new(),
        }
    }
}
