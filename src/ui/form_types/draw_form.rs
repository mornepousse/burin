//! `DrawForm`: the form a shape is drawn or edited with, and the kinds of shape it draws.

use super::*;
use crate::codes::{Code, CodeKind, CodeOptions, CodeSize};
use crate::geom;
use crate::geom::{Linear, P};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) enum DrawKind {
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
    /// A QR code, a bar code...
    Code,
}

/// The sums one shape was typed with: by field ("w", "h", "r", "d", "x", "y"...), and the point of
/// its box X and Y place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::ui) struct ShapeFormulas {
    pub values: std::collections::BTreeMap<String, String>,
    pub anchor: Datum,
}

/// The values of the open "Draw ..." form.
#[derive(Clone, Debug)]
pub(in crate::ui) struct DrawForm {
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
    pub code: Code,
    /// How wide the tool that is to cut the code is, once chosen.
    pub code_tool: Option<f64>,
    /// How much of a shape the text fills when fitted to it, in percent.
    pub fill_percent: f64,
    /// Auto layout in the selected shape: the margin, and whether the letters spread to the width.
    pub text_margin: crate::fonts::Margin,
    pub spread_letters: bool,
    pub editing: Option<u64>,
    /// How the shape being changed is turned or stretched; a new one isn't.
    pub by: Linear,
    /// What the shape being changed was when its numbers came in the form.
    pub loaded: Box<Prim>,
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
    pub(in crate::ui) fn new(kind: DrawKind, job: &Job) -> Self {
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
            text_style: crate::fonts::TextStyle { kerning: true, ..Default::default() },
            code_tool: None,
            code: Code::new(CodeKind::Qr, CodeKind::Qr.sample(), size * 0.25),
            fill_percent: crate::fonts::FILL_PERCENT,
            text_margin: crate::fonts::Margin::None,
            spread_letters: false,
            editing: None,
            by: Linear::NONE,
            loaded: Box::new(Prim::Free),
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
    pub(in crate::ui) fn take_settings(&mut self, last: &DrawForm) {
        if last.kind != self.kind {
            return;
        }
        (self.r, self.use_dia, self.rx, self.ry, self.w, self.h, self.corner) =
            (last.r, last.use_dia, last.rx, last.ry, last.w, last.h, last.corner);
        (self.sides, self.inner, self.start, self.sweep, self.turns) = (last.sides, last.inner, last.start, last.sweep, last.turns);
        (self.text_height, self.text_style, self.fill_percent, self.text_margin, self.spread_letters) =
            (last.text_height, last.text_style.clone(), last.fill_percent, last.text_margin, last.spread_letters);
        self.code_tool = last.code_tool;
        // What the code of one series needed isn't what the next one does.
        let options = CodeOptions { smallest_columns: 0, ..last.code.options };
        self.code = Code { options, ..last.code.with_text(last.code.kind.sample().into()) };
        (self.anchor, self.relative) = (last.anchor, last.relative);
    }

    pub(in crate::ui) fn prim(&self) -> Option<Prim> {
        let c = self.c;
        let straight = match self.kind {
            DrawKind::Circle => Prim::Circle { c, r: self.r },
            DrawKind::Ellipse => Prim::Ellipse { c, rx: self.rx, ry: self.ry },
            DrawKind::Rect => Prim::Rect { c, w: self.w, h: self.h, corner: self.corner },
            DrawKind::Polygon => Prim::Polygon { c, r: self.r, sides: self.sides },
            DrawKind::Star => Prim::Star { c, outer: self.r, inner: self.inner, points: self.sides },
            DrawKind::Spiral => Prim::Spiral { c, r: self.r, turns: self.turns },
            DrawKind::Arc => Prim::Arc { c, r: self.r, start: self.start, sweep: self.sweep },
            DrawKind::Text => Prim::Text { at: c, height: self.text_height, text: self.text.clone(), style: self.text_style.clone() },
            DrawKind::Code => Prim::Code { at: c, code: self.code.clone() },
            DrawKind::Polyline | DrawKind::Curve => return None,
        };
        Some(if self.editing.is_some() { straight.placed(self.by) } else { straight })
    }

    /// Fills the form from a shape as it is now, including one that no longer remembers what
    /// it was drawn as (imported, say) but still has the form. False when it is another kind.
    pub(in crate::ui) fn load_shape(&mut self, v: &Vector) -> bool {
        self.by = Linear::NONE;
        *self.loaded = v.prim.clone();
        if let Some((drawn, by)) = v.drawn_as() {
            if self.load(v.id, &drawn) {
                self.by = by;
                return true;
            }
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
    pub(in crate::ui) fn set_field(&mut self, key: &str, v: f64) {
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
            "code_width" => self.code.look.size = CodeSize::Width(v),
            "code_module" => self.code.look.size = CodeSize::Module(v),
            "bar_height" => self.code.look.bar_height = v,
            _ => {}
        }
    }

    /// The length of one side of a polygon of `sides` sides whose corners lie `r` from its middle.
    pub(in crate::ui) fn side_of(r: f64, sides: usize) -> f64 {
        2.0 * r * (std::f64::consts::PI / sides.clamp(3, 1000) as f64).sin()
    }

    /// The radius (middle to a corner) of a polygon of `sides` sides each `side` long.
    pub(in crate::ui) fn radius_for_side(side: f64, sides: usize) -> f64 {
        side / (2.0 * (std::f64::consts::PI / sides.clamp(3, 1000) as f64).sin())
    }

    /// The kind of form that draws this shape.
    pub(in crate::ui) fn kind_of(v: &Vector) -> Option<DrawKind> {
        Some(match v.drawn_as()?.0 {
            Prim::Circle { .. } => DrawKind::Circle,
            Prim::Ellipse { .. } => DrawKind::Ellipse,
            Prim::Rect { .. } => DrawKind::Rect,
            Prim::Polygon { .. } => DrawKind::Polygon,
            Prim::Star { .. } => DrawKind::Star,
            Prim::Spiral { .. } => DrawKind::Spiral,
            Prim::Arc { .. } => DrawKind::Arc,
            Prim::Text { .. } => DrawKind::Text,
            Prim::Code { .. } => DrawKind::Code,
            _ => return None,
        })
    }

    /// Fills the form from what a shape was drawn as; false when that is another kind.
    pub(in crate::ui) fn load(&mut self, id: u64, prim: &Prim) -> bool {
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
            (DrawKind::Code, Prim::Code { at, code }) => {
                self.c = *at;
                self.code = code.clone();
            }
            _ => return false,
        }
        self.editing = Some(id);
        true
    }
}
