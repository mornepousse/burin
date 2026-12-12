//! The parts the toolpaths cut out, written as files: each as STEP and STL, and all as one assembly.

use crate::i18n::tr;
use crate::project::carved_parts::{carved_assembly_step, carved_piece_files_as};
use crate::ui::app::*;
use std::path::Path as FilePath;

/// Asks for a name, then makes a new folder of that name beside it holding every part, each as
/// a STEP solid and an STL. A name already taken gets a number (-2, -3...): nothing is written
/// over. In a browser, where there are no folders, the files are downloaded one by one.
pub(in crate::ui) fn export_carved_pieces(work: &mut Work) {
    let Some(path) = crate::platform::FileDialog::new()
        .add_filter(tr("STEP solid"), &["step", "stp"])
        .add_filter(tr("3D model"), &["stl"])
        .set_file_name("pieces")
        .save_file()
    else {
        return;
    };
    let stem = path.file_stem().map_or("pieces".to_string(), |s| s.to_string_lossy().to_string());
    let parent = path.parent().map(FilePath::to_path_buf).unwrap_or_default();
    let steps = carved_piece_files_as(&work.doc, &stem, true);
    if steps.is_empty() {
        work.notices.message = Some(tr("No part to export: a part is a shape cut right through by a profile.").into());
        return;
    }
    let meshes = carved_piece_files_as(&work.doc, &stem, false);
    // A web page has no folders: there the files are downloaded one by one.
    let folder = if crate::platform::WEB { parent } else { crate::ui::pieces::unused_path(parent.join(&stem)) };
    if let Err(e) = crate::platform::create_folder(&folder) {
        work.notices.message = Some(tf!("Could not write {}: {e}", folder.display()));
        return;
    }
    for (files, extension) in [(&steps, "step"), (&meshes, "stl")] {
        for (file, bytes) in files {
            let target = crate::ui::pieces::unused_path(folder.join(format!("{file}.{extension}")));
            if let Err(e) = crate::platform::write(&target, bytes) {
                work.notices.message = Some(tf!("Could not write {}: {e}", target.display()));
                return;
            }
        }
    }
    // And all of them in one assembly, to open at once in a CAD program.
    if let Some(bytes) = carved_assembly_step(&work.doc, &stem) {
        let target = crate::ui::pieces::unused_path(folder.join(format!("{stem}-{}.step", tr("assembly"))));
        if let Err(e) = crate::platform::write(&target, &bytes) {
            work.notices.message = Some(tf!("Could not write {}: {e}", target.display()));
            return;
        }
    }
    work.notices.status = tn!(
        steps.len(),
        "Exported {} part as STEP and STL, in millimetres, into {}, and as an assembly",
        "Exported {} parts as STEP and STL, in millimetres, into {}, and all of them as one assembly",
        steps.len(),
        folder.display()
    );
}
