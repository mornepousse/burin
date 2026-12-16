//! The drawing under "Cut in the order the shapes were picked": a few shapes numbered as they would
//! be cut, in the order picked or from the nearest.

use super::profile_diagrams::{diagram_box, unit_square, ORDER_SPOTS};
use crate::cam::toolpath::{self, Op, Order};
use crate::ui::theme::{ACCENT, MUTED, TEXT};
use egui::{Align2, FontId, Shape, Stroke, Ui};

/// Five little shapes with their cutting order and the travel between them.
pub(super) fn picked_order_diagram(ui: &mut Ui, op: &Op) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let half = 0.07;
    let shapes: Vec<(Vec<[f64; 2]>, bool)> = ORDER_SPOTS
        .iter()
        .map(|c| {
            (vec![[c[0] - half, c[1] - half], [c[0] + half, c[1] - half], [c[0] + half, c[1] + half], [c[0] - half, c[1] + half]], true)
        })
        .collect();
    // Picked: the order they were clicked in, here the order they sit in the list.
    let order: Vec<usize> = if op.order == Order::AsDrawn {
        (0..shapes.len()).collect()
    } else {
        toolpath::order_of_shapes(&shapes, Default::default(), [0.0, 0.0, 0.0])
    };
    let at = unit_square(r);
    for (pts, _) in &shapes {
        let mut ring: Vec<egui::Pos2> = pts.iter().map(|p| at(*p)).collect();
        ring.push(ring[0]);
        painter.add(Shape::line(ring, Stroke::new(1.2, MUTED())));
    }
    let mut travel = vec![at([0.0, 0.0])];
    travel.extend(order.iter().map(|i| at(ORDER_SPOTS[*i])));
    painter.add(Shape::dashed_line(&travel, Stroke::new(1.2, ACCENT), 4.0, 3.0));
    painter.circle_filled(at([0.0, 0.0]), 3.0, ACCENT);
    for (n, i) in order.iter().enumerate() {
        painter.text(at(ORDER_SPOTS[*i]), Align2::CENTER_CENTER, (n + 1).to_string(), FontId::proportional(11.0), TEXT());
    }
}
