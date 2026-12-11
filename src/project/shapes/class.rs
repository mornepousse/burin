//! What a shape is, told from its geometry.

use crate::cam::toolpath;

/// What a shape is, judged from its geometry so imported or scaled shapes count too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Class {
    Circle { d: f64 },
    Rectangle { w: f64, h: f64 },
    Other { w: f64, h: f64 },
}

impl Class {
    pub fn same_as(&self, other: &Class, tol: f64) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() <= tol;
        match (self, other) {
            (Class::Circle { d: a }, Class::Circle { d: b }) => near(*a, *b),
            (Class::Rectangle { w: a, h: b }, Class::Rectangle { w: c, h: d })
            | (Class::Other { w: a, h: b }, Class::Other { w: c, h: d }) => near(*a, *c) && near(*b, *d),
            _ => false,
        }
    }

    pub fn describe(&self, unit: &str) -> String {
        let n = |v: f64| toolpath::trim((v * 10_000.0).round() / 10_000.0);
        match self {
            Class::Circle { d } => tf!("Circle, diameter {} {unit}", n(*d)),
            Class::Rectangle { w, h } => tf!("Rectangle {} x {} {unit}", n(*w), n(*h)),
            Class::Other { w, h } => tf!("Shape {} x {} {unit}", n(*w), n(*h)),
        }
    }
}
