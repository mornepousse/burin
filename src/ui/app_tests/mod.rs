//! The tests of the program's state: what a project keeps and how the commands move it, and the saved-project format.

use crate::cam::toolpath::{self, blank_op, default_tools, Move, OpKind};
use crate::geom::{self, BoolOp, Path, P};
use crate::model3d::relief::{Combine, Profile};
use crate::ui::app::*;
use std::path::PathBuf;
use std::sync::Arc;

use crate::project::{Datum, Doc, DrawKind, Job, Layer, Prim, Units};

mod file_format;
mod projects;
mod samples;
mod shapes;
mod tabs;
mod toolpaths;

fn working() -> App {
    let mut a = App::for_tests();
    a.new_file();
    a.drawing.in_hand.form = LeftForm::None;
    a
}

fn add_circle(a: &mut App, c: P, r: f64) -> u64 {
    let id = a.work.doc.add_vector(vec![Path::closed(geom::circle(c, r))], Prim::Circle { c, r });
    a.work.selection.shapes = vec![id];
    id
}
