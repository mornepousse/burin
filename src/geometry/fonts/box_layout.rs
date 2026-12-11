//! A text fitted to a box: its margin, how much of the room it fills, and whether its letters spread.

use super::{text_paths, TextAlign, TextStyle};
use crate::geometry::geom::P;

/// How much of a box text fills when fitted to it, at first, in percent: it starts at
/// 100.
pub const FILL_PERCENT: f64 = 100.0;

/// The normal margin of a text box, as a share of the box's width, on each side.
const MARGIN_NORMAL: f64 = 0.1;
/// The wide margin of a text box, as a share of the box's width, on each side.
const MARGIN_WIDE: f64 = 0.2;

/// The Auto Layout Text margin: none, a tenth or a fifth of the
/// box's width on each side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Margin {
    #[default]
    None,
    Normal,
    Wide,
}

impl Margin {
    fn share(self) -> f64 {
        match self {
            Margin::None => 0.0,
            Margin::Normal => MARGIN_NORMAL,
            Margin::Wide => MARGIN_WIDE,
        }
    }
}

/// How a text is laid out in a box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxLayout {
    /// Burin's share of the room left inside the margins.
    pub percent: f64,
    pub margin: Margin,
    /// Horizontal choice 2: the letters spread until the widest line fills the width.
    pub spread_letters: bool,
    /// Centred across whatever the alignment, as Fit to Selected Shape always did.
    pub centre_across: bool,
}

/// The height and point that make `text` fill `percent` of the box from `lo` to `hi`, keeping its proportions
/// and centred in it. None for an empty text or box.
pub fn fit_in_box(text: &str, style: &TextStyle, lo: P, hi: P, percent: f64) -> Option<(P, f64)> {
    let layout = BoxLayout { percent, margin: Margin::None, spread_letters: false, centre_across: true };
    lay_out_in_box(text, style, lo, hi, &layout).map(|(at, height, _)| (at, height))
}

/// Lays a text out in the box from `lo` to `hi` as Auto Layout Text does: inside
/// the margin (a share of the box's width each side, the room `1 - 2 × share` of it each way), as big as fits
/// both ways keeping its proportions, centred top to bottom, and starting at the margin (left aligned), ending at
/// it (right) or centred. Gives the place, the capital height and the letter spacing.
pub fn lay_out_in_box(text: &str, style: &TextStyle, lo: P, hi: P, layout: &BoxLayout) -> Option<(P, f64, f64)> {
    let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
    let m = layout.margin.share();
    let (room_w, room_h) = (w * (1.0 - 2.0 * m), h * (1.0 - 2.0 * m));
    let share = (layout.percent / 100.0).clamp(0.01, 10.0);
    let size_of = |style: &TextStyle, height: f64| crate::geometry::geom::bbox(text_paths(text, height, [0.0, 0.0], style).iter());
    let (a, b) = size_of(style, 1.0)?;
    let (tw, th) = (b[0] - a[0], b[1] - a[1]);
    if tw <= crate::geometry::geom::SAME || th <= crate::geometry::geom::SAME || room_w <= 0.0 || room_h <= 0.0 {
        return None;
    }
    let height = (room_w * share / tw).min(room_h * share / th);
    let mut spaced = style.clone();
    if layout.spread_letters && text.chars().filter(|c| !c.is_whitespace()).count() > 1 {
        // Wider letter spacing until the widest line reaches the width.
        let wanted = room_w * share;
        let width_at = |s: f64| size_of(&TextStyle { spacing: s, ..style.clone() }, height).map_or(0.0, |(p, q)| q[0] - p[0]);
        if width_at(style.spacing) < wanted - crate::geometry::geom::SAME {
            let (mut lo_s, mut hi_s) = (style.spacing, style.spacing.max(1.0) * 2.0);
            while width_at(hi_s) < wanted && hi_s < 50.0 {
                hi_s *= 2.0;
            }
            for _ in 0..40 {
                let mid = (lo_s + hi_s) / 2.0;
                if width_at(mid) < wanted {
                    lo_s = mid;
                } else {
                    hi_s = mid;
                }
            }
            spaced.spacing = lo_s;
        }
    }
    let (a, b) = size_of(&spaced, height)?;
    let middle_y = (lo[1] + hi[1]) / 2.0 - (a[1] + b[1]) / 2.0;
    let x = if layout.centre_across {
        (lo[0] + hi[0]) / 2.0 - (a[0] + b[0]) / 2.0
    } else {
        match style.align {
            TextAlign::Left => lo[0] + w * m - a[0],
            TextAlign::Centre => (lo[0] + hi[0]) / 2.0 - (a[0] + b[0]) / 2.0,
            TextAlign::Right => hi[0] - w * m - b[0],
        }
    };
    Some(([x, middle_y], height, spaced.spacing))
}
