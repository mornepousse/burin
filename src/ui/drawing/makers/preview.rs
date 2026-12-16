//! The pieces a model makes, drawn: in the tab as the values change, and small on the model's tile.

use crate::geom::{self, circle, Path, P};
use crate::makers::Piece;
use crate::ui::theme::{ACCENT, CARD};
use egui::{vec2, Painter, Rect, Sense, Stroke, Ui};

/// The room between two pieces drawn side by side, as a share of the tallest.
const GAP_IN_HEIGHTS: f64 = 0.12;
/// The height of the tab's drawing of the pieces, in points.
const PREVIEW_HEIGHT: f32 = 170.0;
/// The room round the drawing inside its card, in points.
const MARGIN: f32 = 8.0;

/// Each piece once, side by side from the left, its outline, cuts, pockets, holes and engraved
/// lines as lines, in mm.
pub(super) fn drawn(pieces: &[Piece]) -> Vec<Path> {
    let tallest = pieces.iter().map(|p| p.size()[1]).fold(0.0, f64::max);
    let gap = tallest * GAP_IN_HEIGHTS;
    let mut x = 0.0;
    let mut lines = Vec::new();
    for piece in pieces {
        let lo = piece.outline().iter().fold([f64::INFINITY; 2], |lo, p| [lo[0].min(p[0]), lo[1].min(p[1])]);
        let lo = if lo[0].is_finite() { lo } else { [0.0; 2] };
        let to = |p: &P| [p[0] - lo[0] + x, p[1] - lo[1]];
        let moved = |pts: &[P]| pts.iter().map(to).collect::<Vec<P>>();
        lines.push(Path::closed(moved(piece.outline())));
        lines.extend(piece.cuts().iter().map(|c| Path::closed(moved(c))));
        lines.extend(piece.pockets().iter().map(|(o, _)| Path::closed(moved(o))));
        lines.extend(piece.drills().iter().map(|(c, dia)| Path::closed(circle(to(c), dia / 2.0))));
        lines.extend(piece.engraved().iter().map(|l| Path::open(moved(l))));
        x += piece.size()[0] + gap;
    }
    lines
}

/// The pieces drawn as wide as the tab, on a card.
pub(super) fn show(ui: &mut Ui, lines: &[Path]) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), PREVIEW_HEIGHT), Sense::hover());
    ui.painter().rect_filled(rect, 8.0, CARD());
    paint(ui.painter(), rect.shrink(MARGIN), lines, Stroke::new(1.2, ACCENT));
}

/// The lines scaled to fit `rect`, in its middle, the y axis upwards.
pub(super) fn paint(painter: &Painter, rect: Rect, lines: &[Path], stroke: Stroke) {
    let Some((lo, hi)) = geom::bbox(lines) else { return };
    let size = [(hi[0] - lo[0]).max(geom::SAME), (hi[1] - lo[1]).max(geom::SAME)];
    let k = (rect.width() as f64 / size[0]).min(rect.height() as f64 / size[1]) as f32;
    let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    for line in lines {
        let mut pts: Vec<egui::Pos2> =
            line.pts.iter().map(|q| rect.center() + vec2((q[0] - middle[0]) as f32, -(q[1] - middle[1]) as f32) * k).collect();
        if line.closed && !pts.is_empty() {
            pts.push(pts[0]);
        }
        painter.add(egui::Shape::line(pts, stroke));
    }
}
