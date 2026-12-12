//! How the program is set up in a web browser, which has no threads and no disk.

use crate::ui::app::App;

/// Nothing is kept on disk. Work stays "in the background": with no threads to send it to, the
/// browser's own ways do it a piece at each frame (a toolpath at a time, the 3D picture a slice at a
/// time, the carving a little at a time), so the page goes on answering instead of freezing until
/// all is done.
pub(crate) fn as_in_a_browser(app: &mut App) {
    app.files.data_dir = None;
    app.machining.background_recalc = true;
    app.machining.one_thread = true;
    app.model3d.view.surface.in_background = true;
    app.model3d.view.surface.sliced = true;
}
