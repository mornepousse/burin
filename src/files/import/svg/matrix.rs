//! The transform in force at a place of an SVG drawing, and the `transform` attribute read into one.

use super::scan::numbers;
use crate::geometry::geom::P;

/// x' = a x + c y + e, y' = b x + d y + f.
#[derive(Clone, Copy, Debug)]
pub(super) struct Matrix(pub(super) [f64; 6]);

impl Matrix {
    /// The matrix that moves nothing.
    const IDENTITY: Matrix = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    pub(super) fn apply(&self, p: P) -> P {
        let [a, b, c, d, e, f] = self.0;
        [a * p[0] + c * p[1] + e, b * p[0] + d * p[1] + f]
    }

    /// `inner` happens first, then this one.
    pub(super) fn then_inner(&self, inner: Matrix) -> Matrix {
        let [a, b, c, d, e, f] = self.0;
        let [g, h, i, j, k, l] = inner.0;
        Matrix([a * g + c * h, b * g + d * h, a * i + c * j, b * i + d * j, a * k + c * l + e, b * k + d * l + f])
    }

    /// Roughly how much it enlarges.
    pub(super) fn size(&self) -> f64 {
        let [a, b, c, d, ..] = self.0;
        (a * d - b * c).abs().sqrt().max(crate::geometry::geom::SAME)
    }
}

pub(super) fn transform_of(text: &str) -> Matrix {
    let mut m = Matrix::IDENTITY;
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        let Some(close) = rest[open..].find(')') else { break };
        let name = rest[..open].trim_matches(|c: char| c.is_whitespace() || c == ',');
        let v = numbers(&rest[open + 1..open + close]);
        let get = |i: usize, or: f64| v.get(i).copied().unwrap_or(or);
        let step = match name {
            "matrix" if v.len() == 6 => Matrix([v[0], v[1], v[2], v[3], v[4], v[5]]),
            "translate" => Matrix([1.0, 0.0, 0.0, 1.0, get(0, 0.0), get(1, 0.0)]),
            "scale" => Matrix([get(0, 1.0), 0.0, 0.0, get(1, get(0, 1.0)), 0.0, 0.0]),
            "rotate" => {
                let (s, c) = get(0, 0.0).to_radians().sin_cos();
                let (cx, cy) = (get(1, 0.0), get(2, 0.0));
                Matrix([1.0, 0.0, 0.0, 1.0, cx, cy])
                    .then_inner(Matrix([c, s, -s, c, 0.0, 0.0]))
                    .then_inner(Matrix([1.0, 0.0, 0.0, 1.0, -cx, -cy]))
            }
            "skewX" => Matrix([1.0, 0.0, get(0, 0.0).to_radians().tan(), 1.0, 0.0, 0.0]),
            "skewY" => Matrix([1.0, get(0, 0.0).to_radians().tan(), 0.0, 1.0, 0.0, 0.0]),
            _ => Matrix::IDENTITY,
        };
        m = m.then_inner(step);
        rest = &rest[open + close + 1..];
    }
    m
}
