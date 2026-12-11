//! The 3D side: the carve preview, components and the model tools.

use super::*;
use crate::cam::toolpath::{Move, OpKind};
use crate::ui::app::Quality3d;

mod carve_and_view;
mod changing_components;
mod making_components;
mod two_sided;

/// A job with two flat 3D shapes side by side, the modelling tab open.
fn two_components() -> Harness<'static, App> {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let a = h.state_mut();
    for (k, x) in [3.0, 7.0].into_iter().enumerate() {
        a.work.doc.components.push(crate::model3d::relief::Component {
            name: format!("Block {k}"),
            paths: vec![crate::geom::Path::closed(crate::geom::rect([x, 5.0], 3.0, 3.0, 0.0))],
            height: 0.2 + 0.1 * k as f64,
            ..Default::default()
        });
    }
    a.work.model_dirty = true;
    a.layout.left_tab = crate::ui::app::LeftTab::Modeling;
    h.run();
    h
}
