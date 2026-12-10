//! The page of a drawing and the frames inside it: how a frame's own units fit its place.

use super::length::length;
use super::matrix::Matrix;
use super::scan::numbers;
use roxmltree::Node;

/// The frame's own box, as its `viewBox` gives it: x, y, width, height.
pub(super) fn view_box(node: Node) -> Option<[f64; 4]> {
    let v: [f64; 4] = numbers(node.attribute("viewBox")?).try_into().ok()?;
    (v[2] > 0.0 && v[3] > 0.0).then_some(v)
}

/// The width and height of the drawing's page, in dots. A width or a height that is left out
/// (or a share of a window, which isn't known) follows from the other by the box's shape; with
/// neither, the box's units are dots. None for what can't be told.
pub(super) fn page_size(root: Node, per_inch: f64) -> (Option<f64>, Option<f64>) {
    let size = |name: &str| {
        let text = root.attribute(name).filter(|t| !t.trim().ends_with('%'))?;
        length(text, 0.0, per_inch).filter(|v| *v > 0.0)
    };
    let (width, height) = (size("width"), size("height"));
    match (view_box(root), width, height) {
        (None, w, h) => (w, h),
        (Some(v), Some(w), None) => (Some(w), Some(w * v[3] / v[2])),
        (Some(v), None, Some(h)) => (Some(h * v[2] / v[3]), Some(h)),
        (Some(v), None, None) => (Some(v[2]), Some(v[3])),
        (Some(_), w, h) => (w, h),
    }
}

/// How the frame's own units land in its place, `size` wide and high from the origin, the way
/// its `preserveAspectRatio` says: stretched, or kept in shape, inside it or covering it.
pub(super) fn fitted(node: Node, view: [f64; 4], size: [f64; 2]) -> Matrix {
    let [x, y, w, h] = view;
    let (mut sx, mut sy) = (size[0] / w, size[1] / h);
    let says = node.attribute("preserveAspectRatio").unwrap_or("").trim_start_matches("defer").trim();
    let mut gap = [0.0, 0.0];
    if !says.starts_with("none") {
        let s = if says.ends_with("slice") { sx.max(sy) } else { sx.min(sy) };
        (sx, sy) = (s, s);
        let share = |low: &str, high: &str| match says {
            t if t.contains(low) => 0.0,
            t if t.contains(high) => 1.0,
            _ => 0.5,
        };
        gap = [(size[0] - s * w) * share("xMin", "xMax"), (size[1] - s * h) * share("YMin", "YMax")];
    }
    Matrix([sx, 0.0, 0.0, sy, gap[0] - x * sx, gap[1] - y * sy])
}
