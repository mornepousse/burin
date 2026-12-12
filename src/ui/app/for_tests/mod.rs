//! What tests call on `App` itself. A test reaches `App` through its harness, one part at a time, so
//! it can't hand one part to another: each of these does it, in one line, and nothing more. The
//! program calls the parts.

use super::App;
use crate::ui::form_types::Persona;

mod cutting;
mod drawing;
mod files;
mod model;

impl App {
    /// The program as every test starts it: the same as the person's, but with all its work done
    /// in turn rather than beside the window, the first post processor of the list (one in inches),
    /// a new job in the inches of the old saved jobs, every menu shown, and the 3D view at its
    /// largest quick size, so that each run of a test does exactly the same.
    pub(in crate::ui) fn for_tests() -> App {
        let mut app = App::default();
        app.machining.background_recalc = false;
        app.files.metric_by_default = false;
        app.layout.persona = Persona::Both;
        app.machining.machine_files.posts.index = 0;
        app.machining.machine_files.posts.never_chosen = false;
        app.model3d.view.surface.as_in_tests();
        app
    }
}
