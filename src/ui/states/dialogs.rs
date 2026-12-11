//! The screens of files, preferences, help and the other dialogs.

use crate::formula;
use crate::project::Units;
use crate::ui::*;

pub(super) fn unsaved(app: &mut App) {
    app.load_sample();
    app.work.dirty = true;
    app.leave_for(form_types::Leave::New);
}

/// A drawing imported from a file in inches into a job in millimetres, with words and hatchings in it.
pub(super) fn import(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.work.doc.set_units(Units::Mm);
    let dir = std::env::temp_dir().join("burin-sample-import");
    let _ = std::fs::create_dir_all(&dir);
    let header = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n1\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n";
    let circle = "0\nCIRCLE\n8\n0\n10\n2\n20\n2\n40\n1.5\n";
    let left_out = "0\nTEXT\n8\n0\n1\na\n0\nTEXT\n8\n0\n1\nb\n0\nHATCH\n8\n0\n";
    let file = dir.join("plate.dxf");
    std::fs::write(&file, format!("{header}{circle}{left_out}0\nENDSEC\n0\nEOF\n")).unwrap();
    app.import_files(&[file]);
}

/// A drill file that doesn't say how its numbers are written.
pub(super) fn importdrill(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.work.doc.set_units(Units::Mm);
    let dir = std::env::temp_dir().join("burin-sample-import");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("plate.drl");
    std::fs::write(&file, "M48\nMETRIC,TZ\nT1C3.0\n%\nT1\nX10000Y10000\nX90000Y10000\nX90000Y60000\nX10000Y60000\nM30\n").unwrap();
    app.import_files(&[file]);
}

/// The sample's shapes in a group, selected.
pub(super) fn preferences(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.help.prefs.open = true;
}

pub(super) fn backups(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    let dir = std::env::temp_dir().join("burin-sample-backups");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("exemple.burin");
    let now = crate::platform::SystemTime::now().duration_since(crate::platform::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    for (i, ago) in [180u64, 2400, 9000, 90000, 400000].iter().enumerate() {
        let text = serde_json::to_string(&app.work.doc).unwrap_or_default() + &" ".repeat(i);
        let _ = crate::platform::write(&file, text);
        let _ = files::backups::keep_before_saving(&file, b"", now - ago, files::backups::Settings::default());
    }
    app.work.path = Some(file);
    app.work.dirty = false;
    app.files.backups_open = true;
}

pub(super) fn feedback(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.help.report.issues_page = Some("https://example.org/issues/new".into());
    let ctx = egui::Context::default();
    app.help.report.open_feedback(&ctx, None);
    app.help.report.want_picture = None;
    if let Some(form) = &mut app.help.report.form {
        form.title = "Le perçage saute un trou".into();
        form.text = "Sur un cercle de 6 mm, le troisième trou est oublié.".into();
    }
}

pub(super) fn crashes(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    let dir = std::env::temp_dir().join("burin-sample-crashes");
    let _ = std::fs::remove_dir_all(&dir);
    let sample = crash::Report {
        format: "burin-crash/1".into(),
        kind: "panic".into(),
        message: "index out of bounds: the len is 3 but the index is 7".into(),
        location: "src/toolpath.rs:812:14".into(),
        thread: "main".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        system: "linux, 8 threads".into(),
        job: "3 shapes, 2 toolpaths, 1200 moves".into(),
        recent_actions: vec!["Recalculate All".into(), "Save Toolpaths...".into()],
        backtrace: vec!["burin::toolpath::generate (src/toolpath.rs:812:14)".into(), "burin::app::App::frame (src/app.rs:40:9)".into()],
        signature: "0".into(),
        ..Default::default()
    };
    crash::save_in(&dir.join("crashes"), sample, 1794041400);
    app.files.data_dir = Some(dir);
    app.help.crashes.checked = true;
    app.help.crashes.open = true;
}

pub(super) fn lasttime(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.work.dirty = false;
}

pub(super) fn support(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.help.support_open = true;
}

pub(super) fn variables(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.work.doc.variables =
        vec![formula::Variable { name: "thick".into(), value: 0.75 }, formula::Variable { name: "tab_len".into(), value: 0.5 }].into();
    app.shape_windows.open_variables(&app.work.doc);
}

pub(super) fn printsetup(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.files.print_setup.paper = files::printing::Paper::A4;
    app.files.print_setup_open = true;
}

pub(super) fn help(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.help.open = true;
    app.help.page = 4;
}
