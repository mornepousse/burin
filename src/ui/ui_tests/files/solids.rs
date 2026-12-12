//! The model and the machined parts going out as 3D files.

use super::*;

/// Export as 3D Clipart writes the whole model, every component in order; importing it or choosing it in the Clipart tab's folder brings them back together in the
/// middle of the job. With nothing in the model it refuses.
#[test]
fn the_model_goes_out_as_3d_clipart_and_comes_back() {
    let mut h = job_with_square([2.0, 2.0]);
    h.state_mut().export_3d_clipart();
    assert!(h.state_mut().work.notices.message.take().is_some(), "nothing in the model: refused");
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().open_shape_form(None);
    let LeftForm::Shape(f) = h.state().drawing.in_hand.form.clone() else { panic!("the shape form") };
    h.state_mut().add_component(f);
    h.state_mut().drawing.in_hand.form = LeftForm::None;
    h.state_mut().add_zero_plane();
    let cs = h.state().work.doc.components.clone();
    assert_eq!(cs.len(), 2);
    let text = crate::ui::model::modeltools::clip3d_text(&cs);
    let back = crate::ui::model::modeltools::read_clip3d(&text).unwrap();
    assert_eq!(back.len(), 2, "every component");
    assert_eq!(back[0].name, "Zero Plane", "in their order");
    let all: Vec<crate::geom::Path> = back.iter().flat_map(|c| c.paths.clone()).collect();
    let (lo, _) = crate::geom::bbox(&all).unwrap();
    assert!(lo[0].abs() < 1e-9 && lo[1].abs() < 1e-9, "kept from their corner");
    // A file of the first version, with one component, still reads.
    let old = serde_json::json!({ "burin_3dclip": 1, "component": cs[1] }).to_string();
    assert_eq!(crate::ui::model::modeltools::read_clip3d(&old).unwrap().len(), 1);
    assert!(crate::ui::model::modeltools::read_clip3d("{}").is_err());
    let dir = std::env::temp_dir().join(format!("burin-clip3d-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("dome.3dclip"), &text).unwrap();
    h.state_mut().import_3d_clipart(&dir.join("dome.3dclip")).unwrap();
    assert_eq!(h.state().work.doc.components.len(), 4);
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.components[2].paths).unwrap();
    let j = h.state().work.doc.job.clone();
    assert!(((lo[0] + hi[0]) / 2.0 - j.width() / 2.0).abs() < 1e-9, "together in the middle of the job");
    assert_eq!(h.state().work.selection.component, Some(3));
    // In a library folder of the Clipart tab, a click brings it in.
    h.state_mut().shape_windows.clipart.folders = vec![dir.clone()];
    h.state_mut().shape_windows.clipart.folder = 1;
    h.state_mut().shape_windows.clipart.tab = 0;
    h.state_mut().layout.left_tab = crate::ui::app::LeftTab::Clipart;
    h.run();
    h.run();
    click(&mut h, "dome");
    assert_eq!(h.state().work.doc.components.len(), 6);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The parts come out one file each, named after the drawing's piece, as closed solids: in the STL
/// every edge is met once each way, and the volume is the square less the pocket and the hole.
#[test]
fn a_machined_part_comes_out_as_a_closed_solid_named_after_its_piece() {
    let a = part_with_pocket_and_hole();
    let files = a.carved_piece_files_as("pieces", false);
    let names: Vec<&str> = files.iter().map(|(f, _)| f.as_str()).collect();
    assert_eq!(names, ["pieces-Couvercle"], "the part only, not the waste around it");
    let stl = &files[0].1;
    let n = u32::from_le_bytes(stl[80..84].try_into().unwrap()) as usize;
    assert_eq!(stl.len(), 84 + n * 50);
    let mut edges: std::collections::HashMap<([u32; 3], [u32; 3]), i32> = std::collections::HashMap::new();
    let mut volume = 0.0f64;
    for t in 0..n {
        let at = 84 + t * 50 + 12;
        let p: Vec<[f32; 3]> = (0..3)
            .map(|k| std::array::from_fn(|j| f32::from_le_bytes(stl[at + k * 12 + j * 4..at + k * 12 + j * 4 + 4].try_into().unwrap())))
            .collect();
        let (a, b, c) = (p[0].map(f64::from), p[1].map(f64::from), p[2].map(f64::from));
        volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
        for k in 0..3 {
            let (u, v) = (p[k].map(f32::to_bits), p[(k + 1) % 3].map(f32::to_bits));
            let key = if u < v { (u, v) } else { (v, u) };
            *edges.entry(key).or_default() += if u < v { 1 } else { -1 };
        }
    }
    assert!(edges.values().all(|v| *v == 0), "closed, its faces turned the same way");
    // The square, less the pocket and the drilled hole (the drill's size; its circle a polygon close to it).
    let r = a.work.doc.toolpaths[2].op.tool.dia / 2.0;
    let expected = 20.0 * 20.0 * 10.0 - 6.0 * 6.0 * 3.0 - std::f64::consts::PI * r * r * 10.0;
    assert!((volume - expected).abs() < 0.01 * expected, "volume {volume:.1} against {expected:.1}");
}

/// The same part as a SolidCraft design, when SolidCraft is on this computer: one closed body
/// named after its piece, its volume the square less the pocket and the hole, the hole a true
/// cylinder, the thickness and the pocket's depth parameters to change.
#[test]
fn a_machined_part_comes_out_as_a_solidcraft_design() {
    let a = part_with_pocket_and_hole();
    let script = a.solidcraft_script().unwrap();
    let Some(_) = crate::export::solidcraft::command_line() else { return };
    let folder = std::env::temp_dir().join(format!("burin-sc-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let design = folder.join("part.sc");
    crate::export::solidcraft::write_design(&script, &design).unwrap();
    let out = crate::export::solidcraft::command_line().unwrap().arg("eval").arg("--in").arg(&design).output().unwrap();
    let _ = std::fs::remove_dir_all(&folder);
    let text = String::from_utf8_lossy(&out.stdout);
    let measured: serde_json::Value = serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap();
    let bodies = measured["bodies"].as_array().unwrap();
    assert_eq!(bodies.len(), 1, "{measured}");
    let body = &bodies[0];
    assert_eq!(body["name"], "Couvercle");
    assert_eq!(body["closed"], true);
    assert_eq!(body["face_types"]["cylinder"], 1, "the drilled hole is round");
    let r = a.work.doc.toolpaths[2].op.tool.dia / 2.0;
    let expected = 20.0 * 20.0 * 10.0 - 6.0 * 6.0 * 3.0 - std::f64::consts::PI * r * r * 10.0;
    let volume = body["volume_mm3"].as_f64().unwrap();
    assert!((volume - expected).abs() < 0.001 * expected, "volume {volume:.1} against {expected:.1}");
    let names: Vec<&str> = measured["params"].as_array().unwrap().iter().filter_map(|p| p["name"].as_str()).collect();
    assert_eq!(names, ["thickness", "depth_1"]);
}

/// For trying a whole job by hand: `BURIN_SC_JOB=job.crv3d BURIN_SC_OUT=parts.json cargo test
/// --release a_job_as_a_solidcraft_script -- --ignored` writes its SolidCraft script.
#[test]
#[ignore = "probe: set BURIN_SC_JOB=<job file or starter> and BURIN_SC_OUT=<file to write> and run with --ignored"]
fn a_job_as_a_solidcraft_script() {
    let (Some(job), Some(out)) = (std::env::var_os("BURIN_SC_JOB"), std::env::var_os("BURIN_SC_OUT")) else { return };
    let mut app = App::for_tests();
    // `coaster`, `plaque` or `box`: one of the starters instead of a file.
    match job.to_str() {
        Some("coaster") => app.load_starter(crate::ui::starters::Starter::Coaster),
        Some("plaque") => app.load_starter(crate::ui::starters::Starter::Plaque),
        Some("box") => app.load_starter(crate::ui::starters::Starter::BoxPanels),
        _ => app.open_project(std::path::Path::new(&job)).unwrap(),
    }
    let script = app.solidcraft_script().unwrap();
    std::fs::write(out, serde_json::to_vec_pretty(&script).unwrap()).unwrap();
    for (name, stl) in app.carved_piece_files_as("parts", false) {
        let n = u32::from_le_bytes(stl[80..84].try_into().unwrap()) as usize;
        let mut volume = 0.0f64;
        for t in 0..n {
            let at = 84 + t * 50 + 12;
            let p: Vec<[f64; 3]> = (0..3)
                .map(|k| {
                    std::array::from_fn(|j| {
                        f32::from_le_bytes(stl[at + k * 12 + j * 4..at + k * 12 + j * 4 + 4].try_into().unwrap()) as f64
                    })
                })
                .collect();
            let (a, b, c) = (p[0], p[1], p[2]);
            volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
        }
        eprintln!("STL {name} volume {volume:.0}");
    }
}

/// The same part as a STEP solid: a closed shell of faces in millimetres, the drilled hole a
/// cylinder bounded by true circles, every edge met by two faces, once each way.
#[test]
fn a_machined_part_comes_out_as_a_step_solid() {
    let a = part_with_pocket_and_hole();
    let files = a.carved_piece_files_as("pieces", true);
    assert_eq!(files.len(), 1);
    let (name, bytes) = &files[0];
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(text.starts_with("ISO-10303-21;") && text.trim_end().ends_with("END-ISO-10303-21;"));
    assert!(text.contains("CLOSED_SHELL") && text.contains(&format!("MANIFOLD_SOLID_BREP('{name}'")));
    assert!(text.contains("SI_UNIT(.MILLI.,.METRE.)"));
    // Top, pocket floor, underside, four sides, four pocket walls, and the hole in two halves,
    // each wall from top to bottom though the pocket's floor is a level between.
    assert_eq!(text.matches("CYLINDRICAL_SURFACE(").count(), 2, "the hole a cylinder, in two halves");
    assert_eq!(text.matches("ADVANCED_FACE(").count(), 3 + 4 + 4 + 2);
    assert_eq!(text.matches("CIRCLE(").count(), 4, "two half circles at the top, two at the bottom");
    let mut uses: std::collections::HashMap<&str, i32> = std::collections::HashMap::new();
    let mut count: std::collections::HashMap<&str, i32> = std::collections::HashMap::new();
    for line in text.lines().filter(|l| l.contains("ORIENTED_EDGE")) {
        let inside = line.split("ORIENTED_EDGE('',*,*,").nth(1).unwrap();
        let (edge, way) = inside.split_once(',').unwrap();
        *uses.entry(edge).or_default() += if way.starts_with(".T.") { 1 } else { -1 };
        *count.entry(edge).or_default() += 1;
    }
    let curves = text.matches("EDGE_CURVE(").count();
    assert_eq!(count.len(), curves, "every edge in use");
    assert!(count.values().all(|v| *v == 2) && uses.values().all(|v| *v == 0), "every edge met by two faces, once each way");
}

/// All the parts in one STEP assembly, each a product of its own used once by the assembly, so a
/// CAD program opens them as separate components.
#[test]
fn the_parts_come_out_together_as_one_step_assembly() {
    let a = part_with_pocket_and_hole();
    let text = String::from_utf8(a.carved_assembly_step("pieces").unwrap()).unwrap();
    assert!(text.starts_with("ISO-10303-21;"));
    assert_eq!(text.matches("NEXT_ASSEMBLY_USAGE_OCCURRENCE(").count(), 1);
    assert_eq!(text.matches("MANIFOLD_SOLID_BREP(").count(), 1);
    assert!(text.contains("PRODUCT('pieces','pieces'") && text.contains("PRODUCT('pieces-Couvercle'"));
    assert!(text.contains("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION("));
}
