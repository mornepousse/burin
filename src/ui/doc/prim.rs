//! `Prim`: how a shape was made, so it can still be edited as that shape.

use crate::geom::{self, Path, P};

use serde::{Deserialize, Serialize};

/// How a shape was made, so it can still be edited as that shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::ui) enum Prim {
    Free,
    Circle {
        c: P,
        r: f64,
    },
    Ellipse {
        c: P,
        rx: f64,
        ry: f64,
    },
    Rect {
        c: P,
        w: f64,
        h: f64,
        corner: f64,
    },
    Polygon {
        c: P,
        r: f64,
        sides: usize,
    },
    Star {
        c: P,
        outer: f64,
        inner: f64,
        points: usize,
    },
    Spiral {
        c: P,
        r: f64,
        turns: f64,
    },
    Arc {
        c: P,
        r: f64,
        start: f64,
        sweep: f64,
    },
    Text {
        at: P,
        height: f64,
        text: String,
        /// The font, bold, italic and alignment; Burin's own font, left aligned, when left out.
        #[serde(default, skip_serializing_if = "crate::fonts::TextStyle::is_default")]
        style: crate::fonts::TextStyle,
    },
    /// A curve of anchors with handles (the pencil, the curve tool).
    Bezier {
        anchors: Vec<crate::bezier::Anchor>,
        closed: bool,
    },
}

impl Prim {
    /// The same kind of shape, for lines these have become. Only if it really fits them: a shape
    /// that was turned or stretched out of its kind is just lines now.
    pub(in crate::ui) fn following(&self, old: &[Path], new: &[Path]) -> Prim {
        let (Some((lo, hi)), Some((to_lo, to_hi))) = (geom::bbox(old), geom::bbox(new)) else { return Prim::Free };
        let ratio = |a: f64, b: f64| if a.abs() > geom::NIL { b / a } else { 1.0 };
        let (sx, sy) = (ratio(hi[0] - lo[0], to_hi[0] - to_lo[0]), ratio(hi[1] - lo[1], to_hi[1] - to_lo[1]));
        let place = |p: &P| [to_lo[0] + (p[0] - lo[0]) * sx, to_lo[1] + (p[1] - lo[1]) * sy];
        let fitted = match self {
            Prim::Free => return Prim::Free,
            Prim::Circle { c, r } => Prim::Circle { c: place(c), r: r * sx },
            Prim::Ellipse { c, rx, ry } => Prim::Ellipse { c: place(c), rx: rx * sx, ry: ry * sy },
            Prim::Rect { c, w, h, corner } => Prim::Rect { c: place(c), w: w * sx, h: h * sy, corner: corner * sx },
            Prim::Polygon { c, r, sides } => Prim::Polygon { c: place(c), r: r * sx, sides: *sides },
            Prim::Star { c, outer, inner, points } => Prim::Star { c: place(c), outer: outer * sx, inner: inner * sx, points: *points },
            Prim::Spiral { c, r, turns } => Prim::Spiral { c: place(c), r: r * sx, turns: *turns },
            Prim::Arc { c, r, start, sweep } => Prim::Arc { c: place(c), r: r * sx, start: *start, sweep: *sweep },
            Prim::Text { at, height, text, style } => {
                Prim::Text { at: place(at), height: height * sy, text: text.clone(), style: style.clone() }
            }
            Prim::Bezier { anchors, closed } => {
                Prim::Bezier { anchors: anchors.iter().map(|a| a.moved(&|p: P| place(&p))).collect(), closed: *closed }
            }
        };
        let tolerance = (to_hi[0] - to_lo[0]).max(to_hi[1] - to_lo[1]).max(geom::NEAR) * 1e-6;
        let made = fitted.paths();
        let fits = made.len() == new.len()
            && made.iter().zip(new).all(|(m, n)| {
                m.closed == n.closed
                    && m.pts.len() == n.pts.len()
                    && m.pts.iter().zip(&n.pts).all(|(p, q)| (p[0] - q[0]).abs() <= tolerance && (p[1] - q[1]).abs() <= tolerance)
            });
        if fits {
            fitted
        } else {
            Prim::Free
        }
    }

    pub(in crate::ui) fn paths(&self) -> Vec<Path> {
        match self {
            Prim::Free => Vec::new(),
            Prim::Circle { c, r } => vec![Path::closed(geom::circle(*c, *r))],
            Prim::Ellipse { c, rx, ry } => vec![Path::closed(geom::ellipse(*c, *rx, *ry))],
            Prim::Rect { c, w, h, corner } => vec![Path::closed(geom::rect(*c, *w, *h, *corner))],
            Prim::Polygon { c, r, sides } => vec![Path::closed(geom::polygon(*c, *r, *sides))],
            Prim::Star { c, outer, inner, points } => vec![Path::closed(geom::star(*c, *outer, *inner, *points))],
            Prim::Spiral { c, r, turns } => vec![Path::open(geom::spiral(*c, *r, *turns))],
            Prim::Arc { c, r, start, sweep } => vec![Path::open(geom::arc(*c, *r, *start, *sweep))],
            Prim::Text { at, height, text, style } => crate::fonts::text_paths(text, *height, *at, style),
            Prim::Bezier { anchors, closed } => {
                let pts = crate::bezier::sample(anchors, *closed);
                vec![if *closed { Path::closed(pts) } else { Path::open(pts) }]
            }
        }
    }

    /// The same shape with every point moved by `f`: a curve's anchors and handles move with it
    /// (exact for moves, turns, mirrors and stretches). Other shapes become plain lines.
    pub(in crate::ui) fn mapped(&self, f: &impl Fn(P) -> P) -> Prim {
        match self {
            Prim::Bezier { anchors, closed } => Prim::Bezier { anchors: anchors.iter().map(|a| a.moved(f)).collect(), closed: *closed },
            _ => Prim::Free,
        }
    }

    pub(in crate::ui) fn translate(&mut self, dx: f64, dy: f64) {
        match self {
            Prim::Free => {}
            Prim::Circle { c, .. }
            | Prim::Ellipse { c, .. }
            | Prim::Rect { c, .. }
            | Prim::Polygon { c, .. }
            | Prim::Star { c, .. }
            | Prim::Spiral { c, .. }
            | Prim::Arc { c, .. } => {
                c[0] += dx;
                c[1] += dy;
            }
            Prim::Text { at, .. } => {
                at[0] += dx;
                at[1] += dy;
            }
            Prim::Bezier { anchors, .. } => {
                for a in anchors {
                    *a = a.moved(&|p: P| [p[0] + dx, p[1] + dy]);
                }
            }
        }
    }
}
