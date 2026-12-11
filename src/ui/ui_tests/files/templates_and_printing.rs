//! Toolpath templates, the job sheet and print set-up.

use super::*;

#[test]
fn a_template_keeps_the_settings_and_finds_the_shapes_on_its_layer() {
    let mut h = job_with_square([3.0, 3.0]);
    a_layer_and_a_toolpath(&mut h);
    let file = h.state().template_of(true).unwrap();
    assert_eq!(file.toolpaths[0].layer.as_deref(), Some("Outlines"));
    assert!(file.toolpaths[0].op.paths.is_empty() && file.toolpaths[0].op.source.is_empty(), "no shapes go in the file");
    let text = serde_json::to_string(&file).unwrap();

    // Into a job with the layer: chosen by layer, and not calculated until asked.
    let mut other = job_with_square([6.0, 6.0]);
    other.state_mut().work.doc.layers.push(crate::project::Layer::named("Outlines"));
    let at = other.state().work.doc.layers.len() - 1;
    other.state_mut().work.doc.vectors[0].layer = at;
    let shape = other.state().work.doc.vectors[0].id;
    other.state_mut().load_template(&text).unwrap();
    other.run();
    let tp = &other.state().work.doc.toolpaths[0];
    assert_eq!(tp.op.name, "Around");
    assert_eq!(tp.op.source, [shape]);
    assert!(tp.moves.is_empty());
    assert!(tp.op.selector.as_ref().unwrap().layers == [at]);
    assert_eq!(other.state().work.selection.toolpath, Some(0));
    assert!(other.state().machining.tp_tools.template_waiting.is_none());
}

#[test]
fn a_template_asks_about_layers_this_job_does_not_have() {
    let mut h = job_with_square([3.0, 3.0]);
    a_layer_and_a_toolpath(&mut h);
    let text = serde_json::to_string(&h.state().template_of(false).unwrap()).unwrap();
    let start = || {
        let mut other = job_with_square([6.0, 6.0]);
        other.state_mut().load_template(&text).unwrap();
        other.run();
        other
    };
    // Asked first, with nothing added.
    let mut other = start();
    assert!(other.state().work.doc.toolpaths.is_empty());
    other.get_by_label("Outlines");
    click(&mut other, "Create these layers");
    assert!(other.state().work.doc.layers.iter().any(|l| l.name == "Outlines"));
    assert_eq!(other.state().work.doc.toolpaths.len(), 1);
    assert!(other.state().work.doc.toolpaths[0].op.source.is_empty(), "nothing is on the new layer yet");

    // Shapes moved onto the layer are picked up when recalculating.
    let at = other.state().work.doc.layers.iter().position(|l| l.name == "Outlines").unwrap();
    other.state_mut().work.doc.vectors[0].layer = at;
    other.state_mut().recalculate_all();
    for _ in 0..50 {
        other.run();
        if !other.state().work.doc.toolpaths[0].moves.is_empty() {
            break;
        }
    }
    assert!(!other.state().work.doc.toolpaths[0].moves.is_empty(), "{}", other.state().work.notices.status);

    // Taking away what lacks a layer can leave nothing, and says so.
    let mut other = start();
    click(&mut other, "Remove their toolpaths");
    assert!(other.state().work.doc.toolpaths.is_empty());
    assert!(other.state().work.notices.message.as_ref().unwrap().contains("No toolpaths were left"));

    // As they are: no shapes yet, to be chosen by editing.
    let mut other = start();
    let layers = other.state().work.doc.layers.len();
    click(&mut other, "Load them as they are");
    assert_eq!(other.state().work.doc.toolpaths.len(), 1);
    assert_eq!(other.state().work.doc.layers.len(), layers);
    other.state_mut().recalculate_all();
    other.run();
    assert!(other.state().work.doc.toolpaths[0].moves.is_empty());
    assert!(other.state().work.notices.status.contains("can't follow the drawing"), "{}", other.state().work.notices.status);
}

#[test]
fn a_template_changes_unit_with_the_job_and_refuses_what_it_cannot_keep() {
    let mut h = job_with_square([3.0, 3.0]);
    a_layer_and_a_toolpath(&mut h);
    let depth = h.state().work.doc.toolpaths[0].op.cut_depth;
    let dia = h.state().work.doc.toolpaths[0].op.tool.dia;
    let mut file = h.state().template_of(true).unwrap();
    file.metric = !file.metric;
    let text = serde_json::to_string(&file).unwrap();
    h.state_mut().load_template(&text).unwrap();
    h.run();
    let k = if h.state().work.doc.job.units == crate::project::Units::Mm { 25.4 } else { 1.0 / 25.4 };
    let new = &h.state().work.doc.toolpaths[1].op;
    assert!(
        (new.cut_depth - depth * k).abs() < 1e-9 && (new.tool.dia - dia).abs() < 1e-9 + dia * 26.0,
        "{} {}",
        new.cut_depth,
        new.tool.dia
    );

    let mut newer = h.state().template_of(false).unwrap();
    newer.version = 2;
    let refused = h.state_mut().load_template(&serde_json::to_string(&newer).unwrap());
    assert!(refused.unwrap_err().contains("newer"));
    assert!(h.state_mut().load_template("not a template").is_err());

    h.state_mut().work.doc.toolpaths[0].op.merged = true;
    h.state_mut().work.selection.toolpath = Some(0);
    assert!(h.state().template_of(true).unwrap_err().contains("merged"));
    assert_eq!(h.state().template_of(false).unwrap().toolpaths.len(), 1, "others go, the merged one is left out");
}

#[test]
fn the_job_sheet_lists_the_setup_and_each_toolpath() {
    let mut h = job_with_square([3.0, 3.0]);
    a_layer_and_a_toolpath(&mut h);
    h.state_mut().work.doc.toolpaths[0].op.name = "Around <the> \"edge\" & more".into();
    let page = h.state().job_sheet_html("Wheel & hub");
    for part in [
        "<title>Wheel &amp; hub</title>",
        "Job layout",
        "<polygon",
        "Material setup",
        "Toolpath summary",
        "Around &lt;the&gt; &quot;edge&quot; &amp; more",
        "Feed rate",
        "Tool number",
        "Clearance height",
        "Total time",
    ] {
        assert!(page.contains(part), "{part}");
    }
    assert!(!page.contains("<the>"), "names can't break the page");
    assert!(!page.contains("Not calculated"));
    h.state_mut().work.doc.toolpaths[0].moves = Default::default();
    assert!(h.state().job_sheet_html("x").contains("Not calculated"));
}

#[test]
fn print_setup_lays_the_drawing_on_the_paper_chosen() {
    let mut h = job_with_square([1.0, 1.0]);
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "File").next().unwrap().click();
    h.run();
    h.get_by_label("Print Setup...").click();
    h.run();
    assert!(h.state().files.print_setup_open);
    assert!(h.query_by_label_contains("One page the size of the job").is_some());
    h.state_mut().files.print_setup.paper = crate::ui::files::printing::Paper::A4;
    h.run();
    // The job is 10 x 10 inches: 254 mm, over 190 x 277 mm of A4 inside the margins.
    assert!(h.query_by_label_contains("2 pages, 2 across and 1 up").is_some());
    h.get_by_label("Shrink to one page").click();
    h.run();
    assert!(h.state().files.print_setup.fit);
    assert!(h.query_by_label_contains("One page, at 74.8% of the real size.").is_some());
}

/// A toolpath template on a job of several sheets: asked first, then on every sheet, each with
/// that sheet's shapes and named after it, undone in one step.
#[test]
fn a_template_goes_on_every_sheet() {
    let mut h = square_with_profile();
    let template = serde_json::to_string(&h.state().template_of(false).unwrap()).unwrap();
    h.state_mut().work.doc.toolpaths.clear();
    h.state_mut().add_sheet();
    h.state_mut().show_sheet(0);
    let steps = h.state().work.undo.len();
    h.state_mut().load_template(&template).unwrap();
    assert!(h.state().machining.tp_tools.template_sheets.is_some(), "asked first");
    h.run();
    click(&mut h, "Every sheet");
    let t = &h.state().work.doc.toolpaths;
    assert_eq!(t.len(), 2);
    assert_eq!((t[0].sheet, t[1].sheet), (0, 1));
    assert!(
        t[0].op.name.starts_with(&h.state().work.doc.sheets().name(0)) && t[1].op.name.starts_with(&h.state().work.doc.sheets().name(1)),
        "{} / {}",
        t[0].op.name,
        t[1].op.name
    );
    assert_eq!(h.state().work.doc.active_sheet, 0, "back on the sheet shown");
    assert_eq!(h.state().work.undo.len(), steps + 1, "one step of undo");
    h.state_mut().do_undo();
    assert!(h.state().work.doc.toolpaths.is_empty());
}
