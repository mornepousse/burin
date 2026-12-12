//! The drawing and the model written out for other programs, and the drawing sent to print.

use crate::export::{ai_text, eps_text, grey_picture, pdf_bytes, stl_bytes, svg_text};
use crate::i18n::tr;
use crate::model3d::relief::Grid;
use crate::ui::app::*;
use crate::ui::files::printing;

pub(in crate::ui) fn export_drawing_as(work: &mut Work, extension: &str) {
    let paths = printing::paths_to_export(work);
    if paths.is_empty() {
        work.notices.status = tr("There are no shapes to export.").into();
        return;
    }
    let Some(path) = crate::platform::FileDialog::new()
        .add_filter(tr("Drawing"), &[extension])
        .set_file_name(format!("{}.{extension}", tr("Drawing")))
        .save_file()
    else {
        return;
    };
    let (width, height) = (work.doc.job.width(), work.doc.job.height());
    let (unit, points) = printing::file_units(&work.doc);
    let bytes = match extension {
        "svg" => svg_text(&paths, width, height, unit).into_bytes(),
        "eps" => eps_text(&paths, width, height, points).into_bytes(),
        "ai" => ai_text(&paths, points).into_bytes(),
        "pdf" => pdf_bytes(&paths, width, height, points),
        _ => crate::export::dxf_text(&paths).into_bytes(),
    };
    match crate::platform::write(&path, bytes) {
        Ok(()) => work.notices.status = tf!("Exported {}", path.display()),
        Err(e) => work.notices.message = Some(tf!("Could not write {}: {e}", path.display())),
    }
}

fn model_for_export(work: &mut Work, model3d: &mut Model3d) -> Option<Grid> {
    if work.model_dirty {
        model3d.refresh_model(work);
    }
    work.model.clone()
}

pub(in crate::ui) fn export_stl(work: &mut Work, model3d: &mut Model3d) {
    let Some(model) = model_for_export(work, model3d) else { return };
    let Some(path) = crate::platform::FileDialog::new().add_filter(tr("3D model"), &["stl"]).set_file_name("model.stl").save_file() else {
        return;
    };
    match crate::platform::write(&path, stl_bytes(&model, 1_000_000)) {
        Ok(()) => work.notices.status = tf!("Exported {}", path.display()),
        Err(e) => work.notices.message = Some(tf!("Could not write {}: {e}", path.display())),
    }
}

pub(in crate::ui) fn export_grey(work: &mut Work, model3d: &mut Model3d) {
    let Some(model) = model_for_export(work, model3d) else { return };
    let Some(path) = crate::platform::FileDialog::new().add_filter(tr("Picture"), &["png"]).set_file_name("model.png").save_file() else {
        return;
    };
    match grey_picture(&model).save(&path) {
        Ok(()) => work.notices.status = tf!("Exported {}", path.display()),
        Err(e) => work.notices.message = Some(tf!("Could not write {}: {e}", path.display())),
    }
}
