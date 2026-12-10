//! Tests of sculpting.

use super::brush_preset::own_presets;
use super::sculpt_tool::SculptMode;
use super::session::falloff;
use super::shaped_brush::ShapedBrush;
use super::*;
use crate::model3d::relief::Grid;

fn dome() -> Grid {
    let mut g = Grid::new(10.0, 10.0, 40_000, 0.0);
    for iy in 0..g.ny {
        for ix in 0..g.nx {
            let (x, y) = (ix as f64 * g.cell - 5.0, iy as f64 * g.cell - 5.0);
            let d = x.hypot(y);
            if d < 3.0 {
                g.data[iy * g.nx + ix] = (1.0 - (d / 3.0).powi(2)) as f32;
            }
        }
    }
    g
}

#[test]
fn each_tool_changes_the_heights_its_own_way() {
    let mut s = Sculpt::new(0, dome(), 10.0);
    let middle = |s: &Sculpt| s.grid.sample(5.0, 5.0);
    let h = middle(&s);
    s.tool = SculptTool::Deposit;
    assert!(s.dab([5.0, 5.0], false));
    assert!(middle(&s) > h, "deposit raises");
    s.tool = SculptTool::Remove;
    s.dab([5.0, 5.0], false);
    s.dab([5.0, 5.0], false);
    assert!(middle(&s) < h, "remove lowers");
    s.tool = SculptTool::Undo;
    s.strength = 1.0;
    s.dab([5.0, 5.0], false);
    assert!((middle(&s) - h).abs() < 1e-4, "the undo brush puts it back");
    // Smoothing brings the top down towards the average; Raise keeps it.
    s.tool = SculptTool::Smooth;
    s.diameter = 4.0;
    s.mode = SculptMode::Raise;
    s.dab([5.0, 5.0], false);
    assert!((middle(&s) - h).abs() < 1e-4, "raise only adds");
    s.mode = SculptMode::Normal;
    s.dab([5.0, 5.0], false);
    assert!(middle(&s) < h, "smooth lowers the peak");
    // Preserve Transparency leaves the background alone; off, the brush reaches it.
    s.tool = SculptTool::Deposit;
    let outside = |s: &Sculpt| s.grid.sample(1.0, 1.0);
    s.dab([1.0, 1.0], false);
    assert_eq!(outside(&s), 0.0);
    s.preserve = false;
    s.dab([1.0, 1.0], false);
    assert!(outside(&s) > 0.0);
    // Shift with the undo brush erases.
    s.tool = SculptTool::Undo;
    s.dab([5.0, 5.0], true);
    assert_eq!(middle(&s), 0.0);
}

#[test]
fn a_component_prints_its_shape_once_at_each_place() {
    let mut flat = dome();
    flat.data.fill(1.0);
    let mut s = Sculpt::new(0, flat, 10.0);
    s.stamp = ShapedBrush::of("Dome", &dome());
    (s.tool, s.diameter, s.strength) = (SculptTool::Deposit, 3.0, 1.0);
    assert!(s.dab([5.0, 5.0], false));
    // Half as wide as the component: half as high.
    let top = s.grid.sample(5.0, 5.0);
    assert!((top - 1.5).abs() < 0.01, "{top}");
    assert!((s.grid.sample(7.0, 5.0) - 1.0).abs() < 1e-6, "nothing past its edge");
    // Dragged a little, nothing more; further, another one.
    assert!(!s.dab([5.5, 5.0], false));
    assert!(s.dab([8.0, 5.0], false));
    // Presets bring their settings back.
    let kept = s.preset("Mine", 10.0);
    s.take(&own_presets()[0].1, 20.0);
    assert!((s.diameter - 4.0).abs() < 1e-9 && s.tool == SculptTool::Smooth);
    s.take(&kept, 10.0);
    assert!((s.diameter - 3.0).abs() < 1e-9 && s.tool == SculptTool::Deposit);
}

#[test]
fn smudging_drags_the_heights_along() {
    let mut s = Sculpt::new(0, dome(), 10.0);
    s.tool = SculptTool::Smudge;
    s.strength = 1.0;
    s.diameter = 3.0;
    let before = s.grid.sample(7.5, 5.0);
    s.dab([5.0, 5.0], false);
    s.dab([7.0, 5.0], false);
    assert!(s.grid.sample(7.5, 5.0) > before, "the high middle is pulled outwards");
}

#[test]
fn the_brush_eases_off_by_its_smoothness() {
    assert_eq!(falloff(0.3, 0.5), 1.0);
    assert!(falloff(0.75, 0.5) > 0.0 && falloff(0.75, 0.5) < 1.0);
    assert_eq!(falloff(1.0, 0.5), 0.0);
    assert_eq!(falloff(0.99, 0.0), 1.0, "no smoothness: a hard edge");
}
