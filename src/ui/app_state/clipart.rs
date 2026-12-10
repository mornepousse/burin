//! The clipart tab: its state and the shapes it comes with.

use super::*;
use crate::geom::{Path, P};
use std::path::PathBuf;

/// The names of the built-in clipart shapes, in the order they are shown.
pub(in crate::ui) const CLIPART: [&str; 9] = ["Heart", "Arrow", "Leaf", "Flower", "Cross", "Moon", "Shield", "Gear", "Drop"];

/// The clipart tab: its folders, and what is in the one chosen.
pub(in crate::ui) struct ClipartState {
    pub tab: usize,
    pub folders: Vec<PathBuf>,
    pub folder: usize,
    pub files: Vec<(String, Vec<Path>)>,
    /// The 3D clipart in the chosen library folder, by name.
    pub models: Vec<(String, Vec<crate::model3d::relief::Component>)>,
    pub loaded: Option<PathBuf>,
}

impl Default for ClipartState {
    fn default() -> Self {
        ClipartState { tab: 0, folders: load_clip_folders(), folder: 0, files: Vec::new(), models: Vec::new(), loaded: None }
    }
}

/// Sample shapes for the Clipart tab, in a unit box around the origin.
pub(in crate::ui) fn clipart_shape(name: &str) -> Vec<Path> {
    let pts: Vec<P> = match name {
        "Heart" => heart_points(),
        "Arrow" => vec![[-1.0, -0.3], [0.2, -0.3], [0.2, -0.7], [1.0, 0.0], [0.2, 0.7], [0.2, 0.3], [-1.0, 0.3]],
        "Leaf" => leaf_points(),
        "Flower" => points_around(&|a| 0.65 + 0.35 * (5.0 * a).cos(), 180),
        "Cross" => cross_points(),
        "Moon" => moon_points(),
        "Shield" => shield_points(),
        "Gear" => points_around(&|a| if (a * 12.0 / std::f64::consts::TAU).fract() < 0.5 { 1.0 } else { 0.78 }, 240),
        _ => drop_points(),
    };
    vec![Path::closed(pts)]
}

/// `n` points all the way round the origin, each as far from it as `f` says for its angle.
fn points_around(f: &dyn Fn(f64) -> f64, n: usize) -> Vec<P> {
    (0..n)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / n as f64;
            let r = f(a);
            [r * a.cos(), r * a.sin()]
        })
        .collect()
}

/// A heart.
fn heart_points() -> Vec<P> {
    (0..120)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / 120.0;
            let s = t.sin();
            [s * s * s, 0.0625 * (13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos())]
        })
        .collect()
}

/// A leaf lying on its side: its upper edge, then its flatter lower edge back.
fn leaf_points() -> Vec<P> {
    let upper = (0..=40).map(|i| {
        let t = i as f64 / 40.0;
        [-1.0 + 2.0 * t, 0.6 * (std::f64::consts::PI * t).sin()]
    });
    let lower = (1..40).rev().map(|i| {
        let t = i as f64 / 40.0;
        [-1.0 + 2.0 * t, -0.6 * (std::f64::consts::PI * t).sin() * (1.0 - 0.3 * t)]
    });
    upper.chain(lower).collect()
}

/// A cross with four equal arms.
fn cross_points() -> Vec<P> {
    vec![
        [-0.3, -1.0],
        [0.3, -1.0],
        [0.3, -0.3],
        [1.0, -0.3],
        [1.0, 0.3],
        [0.3, 0.3],
        [0.3, 1.0],
        [-0.3, 1.0],
        [-0.3, 0.3],
        [-1.0, 0.3],
        [-1.0, -0.3],
        [-0.3, -0.3],
    ]
}

/// A crescent moon: the outer arc, then the inner one back.
fn moon_points() -> Vec<P> {
    let outer = (0..=60).map(|i| {
        let a = -2.0 + 4.0 * i as f64 / 60.0;
        [a.cos(), a.sin()]
    });
    let inner = (1..60).rev().map(|i| {
        let a = -2.0 + 4.0 * i as f64 / 60.0;
        let x0 = (2.0f64).cos();
        [x0 + (a.cos() - x0) * 0.45, a.sin()]
    });
    outer.chain(inner).collect()
}

/// A shield: a flat top, and two curved sides meeting in a point below.
fn shield_points() -> Vec<P> {
    let mut p = vec![[-0.8, 0.9], [0.8, 0.9]];
    p.extend((0..=40).map(|i| {
        let t = i as f64 / 40.0;
        [0.8 * (1.0 - t * t), 0.9 - 1.9 * t]
    }));
    p.extend((1..40).rev().map(|i| {
        let t = i as f64 / 40.0;
        [-0.8 * (1.0 - t * t), 0.9 - 1.9 * t]
    }));
    p
}

/// A drop, for any other name.
fn drop_points() -> Vec<P> {
    (0..80)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / 80.0;
            [t.sin() * (0.5 * t).sin().powi(2), t.cos()]
        })
        .collect()
}
