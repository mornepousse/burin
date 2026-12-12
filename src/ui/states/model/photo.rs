//! The screens of the photo V-carve: its form, and its carving on a plain, painted or plied board.

use crate::ui::states::samples::invented_picture;
use crate::ui::*;
use crate::{cam, model3d};
use app::RightMode;

/// The board a photo V-carve screen shows its carving on.
#[derive(PartialEq)]
enum PhotoBoard {
    Plain,
    Painted,
    Plies,
    Backlit,
}

/// How one photo V-carve screen differs from the others.
struct PhotoScreen {
    /// Engraved as a sketch, shallow and at 45 degrees.
    sketch: bool,
    board: PhotoBoard,
    /// Carved in the 3D preview, rather than its form open.
    carved: bool,
}

pub(in crate::ui::states) fn photo(app: &mut App) {
    photo_carving(app, &PhotoScreen { sketch: false, board: PhotoBoard::Plain, carved: false });
}

pub(in crate::ui::states) fn photo3d(app: &mut App) {
    photo_carving(app, &PhotoScreen { sketch: false, board: PhotoBoard::Plain, carved: true });
}

pub(in crate::ui::states) fn painted3d(app: &mut App) {
    photo_carving(app, &PhotoScreen { sketch: false, board: PhotoBoard::Painted, carved: true });
}

pub(in crate::ui::states) fn plies3d(app: &mut App) {
    photo_carving(app, &PhotoScreen { sketch: false, board: PhotoBoard::Plies, carved: true });
}

pub(in crate::ui::states) fn lithophane3d(app: &mut App) {
    photo_carving(app, &PhotoScreen { sketch: false, board: PhotoBoard::Backlit, carved: true });
}

pub(in crate::ui::states) fn engraving(app: &mut App) {
    photo_carving(app, &PhotoScreen { sketch: true, board: PhotoBoard::Plain, carved: false });
}

pub(in crate::ui::states) fn engraving3d(app: &mut App) {
    photo_carving(app, &PhotoScreen { sketch: true, board: PhotoBoard::Plain, carved: true });
}

/// A photo V-carve of an invented picture (a shaded ball on a fading ground), calculated,
/// with its form open or carved in the preview.
fn photo_carving(app: &mut App, screen: &PhotoScreen) {
    app.new_file();
    app.confirm_job();
    if screen.board == PhotoBoard::Backlit {
        // A lithophane's thin board: the carving goes most of the way through.
        app.work.doc.job.set_thickness(if app.work.doc.job.unit() == "mm" { 3.0 } else { 0.12 });
    }
    let file = super::super::samples::sample_folder("photo").join("sample.png");
    let _ = invented_picture().save(&file);
    if app.drawing.pictures.import_bitmap(&mut app.work, &mut app.layout, &file).is_ok() {
        // A third of the job's width, in its middle.
        let (w, h) = (app.work.doc.job.width() / 3.0, app.work.doc.job.width() / 3.0 * 0.75);
        app.work.doc.bitmaps[0].width = w;
        app.work.doc.bitmaps[0].at = [(app.work.doc.job.width() - w) / 2.0, (app.work.doc.job.height() - h) / 2.0];
        app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Photo);
        photo_settings(app, screen);
        app.calculate_op();
        photo_board(app, screen);
        if screen.carved {
            app.machining.right_open = true;
            app.machining.right = RightMode::Preview;
            app.layout.view3d = true;
            app.preview(vec![0]);
            app.model3d.view.finish_preview(&app.work.doc);
            app.work.doc.toolpaths[0].visible = false;
            app.work.doc.bitmaps[0].visible = false;
        } else {
            app.work.selection.toolpath = Some(0);
            app.machining.edit_toolpath(&mut app.work);
        }
    }
}

/// What the open photo form is set to for this screen, before it is calculated.
fn photo_settings(app: &mut App, screen: &PhotoScreen) {
    if screen.sketch {
        if let RightMode::Op { op, .. } = &mut app.machining.right {
            if let Some(photo) = op.photo.as_mut() {
                photo.sketch = true;
            }
            op.cut_depth = 0.03;
            op.raster_angle = 45.0;
        }
    }
    if screen.board == PhotoBoard::Backlit {
        // Light parts thin, so they glow.
        if let RightMode::Op { op, .. } = &mut app.machining.right {
            if let Some(photo) = op.photo.as_mut() {
                photo.light_deep = true;
            }
        }
    }
}

/// The same carving on a painted board, or on plies.
fn photo_board(app: &mut App, screen: &PhotoScreen) {
    match screen.board {
        PhotoBoard::Plain => {}
        PhotoBoard::Painted => app.work.doc.job.layers = model3d::layers::BoardLayers::painted(app.work.doc.job.thickness()),
        PhotoBoard::Plies => app.work.doc.job.layers = model3d::layers::BoardLayers::laminated(app.work.doc.job.thickness() / 2.0),
        PhotoBoard::Backlit => app.work.doc.job.layers = model3d::layers::BoardLayers::backlit(app.work.doc.job.thickness()),
    }
}
