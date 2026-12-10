//! Turning, mirroring and stretching a shape without it forgetting what it was drawn as.

use super::Prim;
use crate::geom::{self, Linear, Path, P};

/// How near two drawings of a shape must be to count as the same, as a share of its size.
const SAME_DRAWING: f64 = 1e-6;

impl Prim {
    /// The point its place is told by: the middle, where a text starts, or a code's bottom left.
    pub(in crate::ui::doc) fn anchor(&self) -> P {
        match self {
            Prim::Free => [0.0, 0.0],
            Prim::Circle { c, .. }
            | Prim::Ellipse { c, .. }
            | Prim::Rect { c, .. }
            | Prim::Polygon { c, .. }
            | Prim::Star { c, .. }
            | Prim::Spiral { c, .. }
            | Prim::Arc { c, .. } => *c,
            Prim::Text { at, .. } | Prim::Code { at, .. } => *at,
            Prim::Bezier { anchors, .. } => anchors.first().map_or([0.0, 0.0], |a| a.at),
            Prim::Placed { made, .. } => made.anchor(),
        }
    }

    /// The same kind of shape once every point of it is moved by `f`: a move, a turn, a mirror or
    /// a stretch. Plain lines when `f` bends it.
    #[must_use]
    pub(in crate::ui) fn carried(&self, f: &impl Fn(P) -> P) -> Prim {
        let (made, by) = match self {
            Prim::Free => return Prim::Free,
            Prim::Bezier { anchors, closed } => {
                return Prim::Bezier { anchors: anchors.iter().map(|a| a.moved(f)).collect(), closed: *closed };
            }
            Prim::Placed { made, by } => (made.as_ref(), *by),
            made => (made, Linear::NONE),
        };
        let at = made.anchor();
        let Some(change) = Linear::of(f, at) else { return Prim::Free };
        let to = f(at);
        let moved = |shape: &Prim| {
            let mut shape = shape.clone();
            shape.translate(to[0] - at[0], to[1] - at[1]);
            shape
        };
        if change.is_none() {
            return moved(self);
        }
        moved(made).placed(change.after(by))
    }

    /// This shape, turned or stretched by `by` about its anchor: bigger or smaller numbers when
    /// that says it all, point for point.
    #[must_use]
    pub(in crate::ui) fn placed(self, by: Linear) -> Prim {
        if by.is_none() {
            return self;
        }
        if !by.keeps_shapes() {
            return Prim::Free;
        }
        let resized = by.only_stretches().and_then(|k| self.resized(k));
        let placed = Prim::Placed { made: Box::new(self), by };
        match resized {
            Some(r) if same_drawing(&r.paths(), &placed.paths()) => r,
            _ => placed,
        }
    }

    /// What it is now, as the kind of shape a form would draw, in its size on the sheet, and
    /// what is left of how it was turned or stretched. Drawn again it comes out the same, its
    /// points perhaps in another order (and a stretched rectangle's rounded corners round again).
    pub(in crate::ui::doc) fn simplified(&self) -> (Prim, Linear) {
        let Prim::Placed { made, by } = self else { return (self.clone(), Linear::NONE) };
        let by = *by;
        let [x, y] = by.stretch();
        let rest = by.of_stretched(1.0 / x, 1.0 / y);
        match made.as_ref() {
            Prim::Circle { c, r } if by.keeps_proportions() => (Prim::Circle { c: *c, r: r * x }, Linear::NONE),
            Prim::Circle { c, r } => upright(|w, h| Prim::Ellipse { c: *c, rx: w, ry: h }, [r * x, r * y], rest),
            Prim::Ellipse { c, rx, ry } => upright(|w, h| Prim::Ellipse { c: *c, rx: w, ry: h }, [rx * x, ry * y], rest),
            Prim::Rect { c, w, h, corner } => {
                let corner = corner * x.min(y);
                upright(|w, h| Prim::Rect { c: *c, w, h, corner }, [w * x, h * y], rest)
            }
            Prim::Arc { c, r, start, sweep } if by.keeps_proportions() => {
                let (start, sweep) = if by.mirrors() { (by.angle() - start, -sweep) } else { (by.angle() + start, *sweep) };
                (Prim::Arc { c: *c, r: r * x, start: start.rem_euclid(360.0), sweep }, Linear::NONE)
            }
            other => (other.grown(y), by.of_stretched(1.0 / y, 1.0 / y)),
        }
    }

    /// The same shape `x` times as wide and `y` times as tall, if the same numbers can say it.
    fn resized(&self, [x, y]: [f64; 2]) -> Option<Prim> {
        match self {
            Prim::Rect { c, w, h, corner } if *corner <= 0.0 => Some(Prim::Rect { c: *c, w: w * x, h: h * y, corner: *corner }),
            Prim::Ellipse { c, rx, ry } => Some(Prim::Ellipse { c: *c, rx: rx * x, ry: ry * y }),
            Prim::Code { at, code } if code.kind.is_bars() => Some(Prim::Code { at: *at, code: code.resized([x, y]) }),
            _ if (x - y).abs() <= SAME_DRAWING * x.max(y) => Some(self.grown(x)),
            _ => None,
        }
    }

    /// The same shape, `k` times as big about its anchor.
    fn grown(&self, k: f64) -> Prim {
        match self.clone() {
            Prim::Circle { c, r } => Prim::Circle { c, r: r * k },
            Prim::Ellipse { c, rx, ry } => Prim::Ellipse { c, rx: rx * k, ry: ry * k },
            Prim::Rect { c, w, h, corner } => Prim::Rect { c, w: w * k, h: h * k, corner: corner * k },
            Prim::Polygon { c, r, sides } => Prim::Polygon { c, r: r * k, sides },
            Prim::Star { c, outer, inner, points } => Prim::Star { c, outer: outer * k, inner: inner * k, points },
            Prim::Spiral { c, r, turns } => Prim::Spiral { c, r: r * k, turns },
            Prim::Arc { c, r, start, sweep } => Prim::Arc { c, r: r * k, start, sweep },
            Prim::Text { at, height, text, style } => Prim::Text { at, height: height * k, text, style },
            Prim::Code { at, code } => Prim::Code { at, code: code.resized([k, k]) },
            same @ (Prim::Free | Prim::Bezier { .. } | Prim::Placed { .. }) => same,
        }
    }
}

/// A shape as wide and tall as `size`, the same from its left and right, top and bottom, turned
/// by `rest`: standing up, or lying on its side, it needs no turn.
fn upright(make: impl Fn(f64, f64) -> Prim, size: [f64; 2], rest: Linear) -> (Prim, Linear) {
    match rest.lies_on_its_side() {
        Some(false) => (make(size[0], size[1]), Linear::NONE),
        Some(true) => (make(size[1], size[0]), Linear::NONE),
        None => (make(size[0], size[1]), rest),
    }
}

/// Whether two drawings are the same, point for point.
fn same_drawing(a: &[Path], b: &[Path]) -> bool {
    let Some((lo, hi)) = geom::bbox(b) else { return a.is_empty() };
    geom::same_points(a, b, (hi[0] - lo[0]).max(hi[1] - lo[1]) * SAME_DRAWING)
}
