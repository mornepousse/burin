//! The sample project.

use super::*;

#[test]
fn the_sample_project_is_complete() {
    let mut a = App::for_tests();
    a.load_sample();
    assert_eq!(a.work.doc.vectors.len(), 3);
    assert_eq!(a.work.doc.components.len(), 2);
    assert_eq!(a.work.doc.toolpaths.len(), 3);
    assert!(a.gcode_text(None).unwrap().contains("Toolpath: Profile 1"));
}

/// Opened in millimetres, the sample's model is made again in millimetres: a grid left in inches
/// would be a model a tenth of an inch wide in a corner, and its 3D finish both wrong and very slow.
#[test]
fn the_sample_opened_in_millimetres_has_its_model_in_millimetres() {
    let mut a = App::for_tests();
    a.files.metric_by_default = true;
    a.load_sample();
    let job = &a.work.doc.job;
    assert_eq!(job.units, crate::project::Units::Mm);
    let grid = a.work.model.as_ref().unwrap();
    assert!(grid.covers(job.width(), job.height()), "a grid {} cells of {} for a job {} wide", grid.nx, grid.cell, job.width());
    a.recalculate_all();
    let finish = &a.work.doc.toolpaths[0];
    assert!(finish.moves().len() < 2_000_000, "the 3D finish over the whole model: {} moves", finish.moves().len());
}
