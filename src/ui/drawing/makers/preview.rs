//! The pieces a model makes, drawn: in the tab as the values change, and small on the model's row.

use super::pack;
use crate::geom::{self, circle, Path, P};
use crate::makers::Piece;
use crate::ui::theme::{ACCENT, CARD};
use egui::{vec2, Painter, Rect, Sense, Stroke, Ui};

/// The width over the height the pieces of the tab's preview are packed to: the card's own shape,
/// unless the tab is so wide that its minimum height decides.
pub(super) const PREVIEW_ASPECT: f64 = 1.25;
/// The width over the height of a model's picture on its row.
pub(super) const PICTURE_ASPECT: f64 = 1.0;
/// The least height of the tab's drawing of the pieces, in points.
const PREVIEW_HEIGHT: f32 = 170.0;
/// The room round the drawing inside its card, in points.
const MARGIN: f32 = 8.0;

/// Each piece once, packed on shelves into a block as near `aspect` (width over height) as they
/// allow, its outline, cuts, pockets, holes and engraved lines as lines, in mm.
pub(super) fn drawn(pieces: &[Piece], aspect: f64) -> Vec<Path> {
    let sizes: Vec<[f64; 2]> = pieces.iter().map(|p| p.size()).collect();
    let spots = pack::shelves(&sizes, aspect);
    let mut lines = Vec::new();
    for (piece, spot) in pieces.iter().zip(&spots) {
        let lo = piece.outline().iter().fold([f64::INFINITY; 2], |lo, p| [lo[0].min(p[0]), lo[1].min(p[1])]);
        let lo = if lo[0].is_finite() { lo } else { [0.0; 2] };
        let to = |p: &P| [p[0] - lo[0] + spot.at[0], p[1] - lo[1] + spot.at[1]];
        let moved = |pts: &[P]| pts.iter().map(to).collect::<Vec<P>>();
        lines.push(Path::closed(moved(piece.outline())));
        lines.extend(piece.cuts().iter().map(|c| Path::closed(moved(c))));
        lines.extend(piece.pockets().iter().map(|(o, _)| Path::closed(moved(o))));
        lines.extend(piece.drills().iter().map(|(c, dia)| Path::closed(circle(to(c), dia / 2.0))));
        lines.extend(piece.engraved().iter().map(|l| Path::open(moved(l))));
    }
    lines
}

/// The pieces drawn on a card as wide as the tab, tall enough that the block stays readable when
/// the tab is narrow.
pub(super) fn show(ui: &mut Ui, lines: &[Path]) {
    let width = ui.available_width();
    let height = PREVIEW_HEIGHT.max((width - 2.0 * MARGIN) / PREVIEW_ASPECT as f32 + 2.0 * MARGIN);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::makers::{catalogue, Common, Family, Values};

    /// The width over the height of the lines.
    fn aspect_of(lines: &[Path]) -> f64 {
        let Some((lo, hi)) = geom::bbox(lines) else { return 1.0 };
        (hi[0] - lo[0]) / (hi[1] - lo[1])
    }

    /// The pieces side by side in one row, as the width over the height of the row.
    fn row_aspect(pieces: &[Piece]) -> f64 {
        let tallest = pieces.iter().map(|p| p.size()[1]).fold(0.0, f64::max);
        let width: f64 = pieces.iter().map(|p| p.size()[0]).sum::<f64>() + tallest * 0.12 * (pieces.len() - 1) as f64;
        width / tallest
    }

    #[test]
    fn the_storage_models_are_nearer_square_than_one_row() {
        let common = Common::new(18.0, 6.0, 0.1);
        let mut seen = 0;
        for maker in catalogue().iter().filter(|m| m.family == Family::Storage) {
            let pieces = (maker.build)(&Values::starting(maker.settings), &common).expect("the start values make pieces");
            let distance = |aspect: f64| aspect.ln().abs();
            let packed = aspect_of(&drawn(&pieces, PICTURE_ASPECT));
            assert!(distance(packed) < distance(row_aspect(&pieces)), "{}: {packed} against a row of {}", maker.key, row_aspect(&pieces));
            seen += 1;
        }
        assert_eq!(seen, 12);
    }

    #[test]
    fn a_wider_target_gives_a_wider_picture() {
        let common = Common::new(18.0, 6.0, 0.1);
        let Some(maker) = catalogue().iter().find(|m| m.key == "compartment_tray") else { panic!("no compartment tray") };
        let pieces = (maker.build)(&Values::starting(maker.settings), &common).expect("pieces");
        assert!(aspect_of(&drawn(&pieces, 3.0)) > aspect_of(&drawn(&pieces, 0.6)));
    }
}
