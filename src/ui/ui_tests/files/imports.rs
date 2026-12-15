//! Files brought in: drawings, boards, pictures, machine files, data, the clipboard.

use super::*;

#[test]
fn an_svg_file_comes_in_selected_and_at_its_real_size() {
    let dir = std::env::temp_dir().join(format!("burin-svg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("plate.svg");
    std::fs::write(
        &file,
        r#"<svg width="2in" height="2in" viewBox="0 0 2 2"><rect x="0.5" y="0.5" width="1" height="1"/><text>hi</text></svg>"#,
    )
    .unwrap();
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let steps = h.state().work.undo.len();
    h.state_mut().import_drawing(&file).unwrap();
    h.run();
    // The rectangle, and the text written as a text shape.
    assert_eq!(h.state().work.doc.vectors.len(), 2);
    assert_eq!(h.state().work.selection.shapes.len(), 2);
    assert!(h.state().work.doc.vectors[1].prim().is_text());
    assert_eq!(h.state().work.undo.len(), steps + 1);
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    assert!((hi[0] - lo[0] - 1.0).abs() < 1e-6 && (lo[1] - 0.5).abs() < 1e-6, "{lo:?} {hi:?}");
    assert!(!h.state().work.notices.status.contains("Left out"), "{}", h.state().work.notices.status);
    let bad = dir.join("empty.svg");
    std::fs::write(&bad, r#"<svg width="2in" height="2in" viewBox="0 0 2 2"/>"#).unwrap();
    assert!(h.state_mut().import_drawing(&bad).unwrap_err().contains("no lines"));
    assert!(h.state_mut().import_drawing(&dir.join("gone.svg")).unwrap_err().contains("Could not read"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_drawing_file_in_an_older_character_set_still_comes_in() {
    let dir = std::env::temp_dir().join(format!("burin-latin-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("plan.dxf");
    let mut bytes = b"999\nd\xE9coupe\n0\nSECTION\n2\nENTITIES\n0\nLINE\n10\n0\n20\n0\n11\n2\n21\n0\n0\nENDSEC\n0\nEOF\n".to_vec();
    bytes.extend_from_slice(b"\n");
    std::fs::write(&file, bytes).unwrap();
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().import_drawing(&file).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(h.state().work.doc.vectors.len(), 1);
}

#[test]
fn a_metafile_comes_in_through_the_import_button_at_its_size() {
    let dir = std::env::temp_dir().join(format!("burin-metafile-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // The header giving a box of two inches by one, 100 units to the inch, then the header.
    let mut bytes = vec![0xD7, 0xCD, 0xC6, 0x9A, 0, 0, 0, 0, 0, 0, 200, 0, 100, 0, 100, 0, 0, 0, 0, 0, 0, 0];
    bytes.extend([1, 0, 9, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    // A rectangle filling the box (bottom, right, top, left), an ellipse in it, and the end.
    for (kind, values) in [(0x041Bu16, [100i16, 200, 0, 0]), (0x0418, [80, 150, 20, 50])] {
        bytes.extend(7u32.to_le_bytes());
        bytes.extend(kind.to_le_bytes());
        values.iter().for_each(|v| bytes.extend(v.to_le_bytes()));
    }
    bytes.extend([3, 0, 0, 0, 0, 0]);
    let file = dir.join("badge.wmf");
    std::fs::write(&file, bytes).unwrap();
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().work.doc.set_units(crate::project::Units::Mm);
    h.state_mut().import_files(&[file]);
    std::fs::remove_dir_all(&dir).unwrap();
    let work = &h.state().work;
    assert_eq!(work.notices.message, None);
    assert_eq!(work.doc.vectors.len(), 2);
    let (lo, hi) = crate::geom::bbox(&work.doc.vectors[0].paths).unwrap();
    assert!((hi[0] - lo[0] - 50.8).abs() < 1e-6 && (hi[1] - lo[1] - 25.4).abs() < 1e-6, "{lo:?} {hi:?}");
}

#[test]
fn plotter_and_embroidery_files_come_in_through_the_import_button() {
    let dir = std::env::temp_dir().join(format!("burin-plotter-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plot = dir.join("sign.plt");
    std::fs::write(&plot, "IN;SP1;PU0,0;PD400,0,400,400,0,400,0,0;SP2;PU800,0;PD1200,0;PU;").unwrap();
    let mut stitches = b"LA:SIGN".to_vec();
    stitches.resize(512, b' ');
    // Two stitches of a millimetre to the right, then the end.
    stitches.extend([0x05, 0x00, 0x03, 0x05, 0x00, 0x03, 0x00, 0x00, 0xF3]);
    let sewn = dir.join("sign.dst");
    std::fs::write(&sewn, stitches).unwrap();
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().work.doc.set_units(crate::project::Units::Mm);
    h.state_mut().import_files(&[plot, sewn]);
    std::fs::remove_dir_all(&dir).unwrap();
    let work = &h.state().work;
    assert_eq!(work.notices.message, None);
    assert_eq!(work.doc.vectors.len(), 3);
    let layer = |k: usize| work.doc.layers[work.doc.vectors[k].layer].name.clone();
    assert_eq!((layer(0), layer(1)), ("Pen 1".to_string(), "Pen 2".to_string()));
    assert!(work.doc.vectors[0].paths[0].closed && !work.doc.vectors[2].paths[0].closed);
    let (lo, hi) = crate::geom::bbox(&work.doc.vectors[2].paths).unwrap();
    assert!((hi[0] - lo[0] - 2.0).abs() < 1e-9, "{lo:?} {hi:?}");
}

/// A laser project, a DXF with a text and a hatching, and a drawing with layers: each shape on its
/// layer, texts written as text shapes, turned as they were.
#[test]
fn laser_projects_drawing_layers_and_texts_come_in_through_the_import_button() {
    let dir = std::env::temp_dir().join(format!("burin-layers-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let laser = dir.join("tag.lbrn2");
    std::fs::write(
        &laser,
        r#"<LightBurnProject><CutSetting type="Cut"><index Value="0"/><name Value="Edge"/></CutSetting>
<CutSetting type="Scan"><index Value="1"/><name Value="Mark"/></CutSetting>
<Shape Type="Rect" CutIndex="0" W="40" H="20" Cr="2"><XForm>1 0 0 1 30 20</XForm></Shape>
<Shape Type="Text" CutIndex="1" Str="Tag" H="5"><XForm>0 1 -1 0 20 15</XForm></Shape></LightBurnProject>"#,
    )
    .unwrap();
    let drawing = dir.join("plan.svg");
    std::fs::write(
        &drawing,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" width="100mm" height="100mm" viewBox="0 0 100 100">
<g inkscape:groupmode="layer" inkscape:label="Holes"><circle cx="10" cy="10" r="3"/></g>
<g inkscape:groupmode="layer" inkscape:label="Outline"><rect x="0" y="0" width="50" height="50"/></g>
<g inkscape:groupmode="layer" inkscape:label="Draft" style="display:none"><rect width="5" height="5"/></g></svg>"#,
    )
    .unwrap();
    let dxf = dir.join("label.dxf");
    let hatch = "0\nHATCH\n8\nFILL\n91\n1\n92\n2\n72\n0\n73\n1\n93\n3\n10\n0\n20\n0\n10\n10\n20\n0\n10\n0\n20\n10\n97\n0\n";
    let text = "0\nTEXT\n8\nWORDS\n1\nNo 1\n10\n5\n20\n5\n40\n3\n";
    std::fs::write(&dxf, format!("0\nSECTION\n2\nENTITIES\n{hatch}{text}0\nENDSEC\n0\nEOF\n")).unwrap();
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().work.doc.set_units(crate::project::Units::Mm);
    h.state_mut().import_files(&[laser, dxf, drawing]);
    std::fs::remove_dir_all(&dir).unwrap();
    let work = &h.state().work;
    assert_eq!(work.notices.message, None);
    let layer = |k: usize| work.doc.layers[work.doc.vectors[k].layer].name.as_str();
    let found: Vec<(&str, bool)> = (0..work.doc.vectors.len()).map(|k| (layer(k), work.doc.vectors[k].prim().is_text())).collect();
    assert_eq!(found, [("Edge", false), ("Mark", true), ("FILL", false), ("WORDS", true), ("Holes", false), ("Outline", false)]);
    // The laser text was turned a quarter: it is taller than it is wide.
    let (lo, hi) = crate::geom::bbox(&work.doc.vectors[1].paths).unwrap();
    assert!(hi[1] - lo[1] > hi[0] - lo[0], "{lo:?} {hi:?}");
    assert!(work.doc.vectors[2].paths[0].closed);
    assert!(work.notices.status.contains("hidden shapes (1)"), "{}", work.notices.status);
}

#[test]
fn a_boards_drill_and_outline_files_come_in_on_layers_of_their_own() {
    let dir = std::env::temp_dir().join(format!("burin-board-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let drill = dir.join("plate.drl");
    std::fs::write(&drill, "M48\nMETRIC\nT1C0.8\nT2C3.0\n%\nT1\nX10.0Y10.0\nX20.0Y10.0\nT2\nX40.0Y20.0\nM30\n").unwrap();
    let edge = dir.join("plate.gko");
    std::fs::write(
        &edge,
        "%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.1*%\nD10*\nX0Y0D02*\nX50000000Y0D01*\nX50000000Y30000000D01*\nX0Y30000000D01*\nX0Y0D01*\nM02*\n",
    )
    .unwrap();
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().work.doc.job.units = crate::project::Units::Mm;
    h.state_mut().import_drawing(&drill).unwrap();
    h.state_mut().import_drawing(&edge).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let a = h.state();
    let names: Vec<&str> = a.work.doc.layers.iter().map(|l| l.name.as_str()).collect();
    assert!(names.contains(&"plate Ø0.80 mm") && names.contains(&"plate Ø3.00 mm") && names.contains(&"plate"), "{names:?}");
    assert_eq!(a.work.doc.vectors.len(), 4);
    // The outline is one closed shape, lined up with the holes.
    let outline = a.work.doc.vectors.last().unwrap();
    assert!(outline.paths[0].closed);
    assert_eq!(crate::geom::bbox(&outline.paths), Some(([0.0, 0.0], [50.0, 30.0])));
}

/// The import button takes any file Burin reads, several at once, and says which it can't.
#[test]
fn any_files_are_imported_at_once() {
    let dir = scratch_folder("import-any");
    let mut h = job_with_square([3.0, 3.0]);
    let drawing = dir.join("a.svg");
    std::fs::write(&drawing, r#"<svg width="1in" height="1in" viewBox="0 0 96 96"><rect width="48" height="48"/></svg>"#).unwrap();
    let picture = dir.join("photo.webp");
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(20, 10, image::Rgba([200, 40, 10, 255])).write_to(&mut bytes, image::ImageFormat::WebP).unwrap();
    std::fs::write(&picture, bytes.into_inner()).unwrap();
    let odd = dir.join("notes.odt");
    std::fs::write(&odd, "x").unwrap();
    h.state_mut().import_files(&[drawing, picture.clone(), odd]);
    assert_eq!(h.state().work.doc.vectors.len(), 2);
    assert_eq!((h.state().work.doc.bitmaps.len(), h.state().work.doc.bitmaps[0].name.as_str()), (1, "photo.webp"));
    assert!(h.state().work.notices.message.as_ref().is_some_and(|m| m.contains("notes.odt")));
    // Dropped on the window, the same.
    h.state_mut().work.notices.message = None;
    h.input_mut().dropped_files.push(std::sync::Arc::new(DroppedForTest(picture)));
    h.run();
    assert_eq!(h.state().work.doc.bitmaps.len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The pictures inside an SVG come in with it, stay in the project, and can be carved.
#[test]
fn an_svgs_pictures_come_in_with_it() {
    let dir = scratch_folder("svg-pictures");
    let png = |c: u8| {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(20, 10, image::Rgba([c, c, c, 255])).write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    };
    std::fs::write(dir.join("beside.png"), png(200)).unwrap();
    let drawing = dir.join("badge.svg");
    let inside = crate::import::base64::encode(&png(0));
    let image = |x: u32, link: &str| format!(r#"<image x="{x}" y="0" width="96" height="96" href="{link}"/>"#);
    let all = [image(0, &format!("data:image/png;base64,{inside}")), image(200, "beside.png"), image(400, "../beside.png")].concat();
    std::fs::write(&drawing, format!(r#"<svg width="10in" height="10in" viewBox="0 0 960 960">{all}</svg>"#)).unwrap();
    let mut h = job_with_square([3.0, 3.0]);
    h.state_mut().import_files(&[drawing]);
    assert_eq!(h.state().work.notices.message, None);
    let b = &h.state().work.doc.bitmaps;
    assert_eq!(b.len(), 2, "one inside, one beside; not the one elsewhere");
    // An inch wide, half as tall, in the middle of its place.
    assert!((b[0].width - 1.0).abs() < 1e-9 && (b[0].at[1] - 9.25).abs() < 1e-9, "{:?}", b[0].at);
    let text = h.state().work.doc.to_text().unwrap();
    let back = crate::project::Doc::from_text(&text).unwrap_or_else(|_| panic!("the project opens again"));
    assert_eq!(back.bitmaps[0].data, b[0].data);
    // Its pixels come from the project itself.
    let mut other = App::for_tests();
    other.work.doc = back;
    assert_eq!(other.bitmap_image(0).map(|i| (i.w, i.h)), Some((20, 10)));
    // Carved turned on its side, it's taller than wide.
    (other.work.doc.bitmaps[0].width, other.work.doc.bitmaps[0].at, other.work.doc.bitmaps[0].angle) = (4.0, [3.0, 4.0], 90.0);
    other.start_op(toolpath::OpKind::Photo);
    other.calculate_op();
    let moves = &other.work.doc.toolpaths[0].moves();
    let (lo, hi) = moves.iter().filter(|m| m.p[2] < 0.0).fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), m| {
        ([lo[0].min(m.p[0]), lo[1].min(m.p[1])], [hi[0].max(m.p[0]), hi[1].max(m.p[1])])
    });
    assert!(lo[0] > 3.9 && hi[0] < 6.1 && lo[1] < 3.2 && hi[1] > 6.8, "{lo:?} {hi:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn another_programs_machine_file_comes_in_as_a_toolpath_that_stays_as_it_is() {
    let mut h = job_with_square([3.0, 3.0]);
    h.state_mut().work.doc.set_units(crate::project::Units::Mm);
    h.state_mut().import_toolpath("other.nc", "G20\nG0 X1 Y1 Z0.2\nG1 Z-0.1\nG1 X2\nG0 Z0.2\n").unwrap();
    h.run();
    let tp = h.state().work.doc.toolpaths.last().unwrap().clone();
    assert_eq!(tp.op.name, "other.nc");
    assert!(tp.op.imported);
    let cut: Vec<[f64; 3]> = tp.moves().iter().filter(|m| !m.rapid).map(|m| m.p).collect();
    let zero = h.state().work.doc.job.origin();
    assert!((cut[1][0] - (50.8 + zero[0])).abs() < 1e-9, "inches turned to millimetres: {cut:?}");
    assert!(h.state().work.notices.status.contains("Check its tool"));
    h.state_mut().work.selection.toolpath = Some(h.state().work.doc.toolpaths.len() - 1);
    h.state_mut().edit_toolpath();
    assert!(h.state().work.notices.message.as_ref().unwrap().contains("another program"));
    h.state_mut().work.notices.message = None;
    h.state_mut().recalculate_all();
    h.run();
    assert_eq!(*h.state().work.doc.toolpaths.last().unwrap().moves(), *tp.moves(), "recalculating leaves it alone");
    assert!(h.state_mut().import_toolpath("x.nc", "G0 X1\nM30").is_err());
}

/// The test drawing made for the person to run through their CAM program reads back whole: 15 holes
/// from 4.8 to 7.6 mm across, and 5 closed shapes for the V-Carve test. (The folder stays out of
/// the repository; without it the test says it was skipped.)
#[test]
fn the_test_drawing_reads_back() {
    let Some(file) = local_job("01-entrees-et-vcarve.dxf") else { return };
    let drawn = |bytes: &[u8]| -> Vec<crate::geom::Path> {
        crate::import::dxfin::read(bytes, true).unwrap().shapes.into_iter().map(|s| s.path).collect()
    };
    let bytes = std::fs::read(&file).unwrap();
    let paths = drawn(&bytes);
    assert_eq!(paths.len(), 20);
    assert!(paths.iter().all(|p| p.closed));
    let mut holes: Vec<f64> = paths
        .iter()
        .filter_map(|p| {
            let (lo, hi) = crate::geom::bbox(std::slice::from_ref(p)).unwrap();
            (hi[1] > 95.0).then_some(hi[0] - lo[0])
        })
        .collect();
    holes.sort_by(f64::total_cmp);
    assert_eq!(holes.len(), 15);
    assert!((holes[0] - 4.8).abs() < 0.02 && (holes[14] - 7.6).abs() < 0.02, "{holes:?}");
    // The rest of the series reads back too, every shape closed, as many as were drawn.
    let dir = file.parent().unwrap();
    for (name, count) in [("02-rampes.dxf", 6), ("03-attaches.dxf", 3), ("04-poche-balayage.dxf", 3), ("05-poche-ilots.dxf", 4)] {
        let bytes = std::fs::read(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let paths = drawn(&bytes);
        assert_eq!(paths.len(), count, "{name}");
        assert!(paths.iter().all(|p| p.closed), "{name}");
    }
}

/// Ctrl+C and Ctrl+V as the window library sends them on a computer: a copy event, then a paste
/// event carrying the computer's clipboard text (it sends nothing for Ctrl+V when that clipboard
/// has no text, so Burin puts the shapes there as an SVG drawing when it copies). The copy goes
/// out to the computer's clipboard, the paste makes a second shape, and an SVG drawing from
/// another program comes in as shapes where it was drawn.
#[test]
fn copy_and_paste_work_through_the_computers_clipboard() {
    let mut h = job_with_square([5.0, 5.0]);
    h.event(egui::Event::Copy);
    h.run();
    assert_eq!(h.state().clipboard.held(), 1, "copied");
    let sent = h.state().clipboard.text_sent().map(str::to_string).expect("put on the computer's clipboard");
    let waiting = h.state_mut().clipboard.take_text_out();
    assert!(sent.contains("<svg") && waiting.is_none(), "handed over at the end of the frame");
    assert!(crate::import::svg::read(&sent, 1.0).is_ok_and(|d| d.objects.len() == 1));
    h.event(egui::Event::Paste(sent));
    h.run();
    assert_eq!(h.state().work.doc.vectors.len(), 2, "pasted Burin's own copy");
    let other = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20in" height="20in" viewBox="0 0 20 20"><rect x="1" y="1" width="3" height="2"/></svg>"#;
    h.event(egui::Event::Paste(other.into()));
    h.run();
    assert_eq!(h.state().work.doc.vectors.len(), 3, "another program's drawing");
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors[2].paths).unwrap();
    assert!((hi[0] - lo[0] - 3.0).abs() < 1e-6 && (hi[1] - lo[1] - 2.0).abs() < 1e-6, "{lo:?} {hi:?}");
    // A picture on the clipboard is still Ctrl+V: Burin's copy is pasted.
    h.event(egui::Event::PasteImage(std::sync::Arc::new(egui::ColorImage::new([1, 1], vec![egui::Color32::WHITE]))));
    h.run();
    assert_eq!(h.state().work.doc.vectors.len(), 4);
}

/// The person's request: copies of an object made with variables, a variable stepped at each
/// copy, texts filled from the lines of a CSV with column names.
#[test]
fn copies_with_variables_step_and_fill_from_data() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().set_variables(vec![crate::formula::Variable { name: "a".into(), value: 10.0 }]).unwrap();
    // A rectangle {a} wide, and a text holding ##nom## (a column) and {a} (a variable).
    let mut f = crate::project::DrawForm::new(crate::project::DrawKind::Rect, &h.state().work.doc.job);
    (f.w, f.h, f.c) = (10.0, 5.0, [20.0, 20.0]);
    f.formulas.insert("w".into(), "{a}".into());
    h.state_mut().drawing.in_hand.form = LeftForm::Draw(f);
    h.state_mut().apply_draw();
    let rect = h.state().work.doc.vectors[0].id();
    let label = Prim::Text { at: [15.0, 10.0], height: 3.0, text: "##nom## {a}".into(), style: Default::default() };
    let text = h.state_mut().work.doc.add_vector(label.paths(), label);
    h.state_mut().drawing.in_hand.form = LeftForm::None;
    h.state_mut().work.selection.shapes = vec![rect, text];
    h.state_mut().open_var_copy();
    {
        let f = h.state_mut().shape_windows.var_copy.as_mut().unwrap();
        f.copies.steps = vec![("a".into(), 10.0)];
        f.copies.data = "nom;prenom\nMartin;Anne\nDurand;Paul\n".into();
        f.copies.titles = true;
        // Three columns, 40 from one to the next.
        (f.copies.cols, f.copies.dx, f.copies.dy, f.copies.use_offset) = (3, 40.0, 30.0, true);
    }
    h.run();
    assert!(h.get_all_by_label("Copy with Variables").count() >= 1);
    click(&mut h, "Make the copies");
    let doc = &h.state().work.doc;
    // Two lines of data: two copies, each a rectangle and a text.
    assert_eq!(doc.vectors.len(), 6);
    let texts: Vec<String> =
        doc.vectors.iter().filter_map(|v| if let Prim::Text { text, .. } = v.prim() { Some(text.clone()) } else { None }).collect();
    assert_eq!(texts, ["##nom## {a}", "Martin 20", "Durand 30"]);
    // The copies' rectangles are a = 20 and 30 wide, placed one step on each.
    let widths: Vec<f64> = doc
        .vectors
        .iter()
        .filter(|v| matches!(v.prim(), Prim::Rect { .. }))
        .map(|v| {
            let (lo, hi) = crate::geom::bbox(&v.paths).unwrap();
            hi[0] - lo[0]
        })
        .collect();
    assert_eq!(widths, [10.0, 20.0, 30.0]);
    let middles: Vec<f64> = doc
        .vectors
        .iter()
        .filter(|v| matches!(v.prim(), Prim::Rect { .. }))
        .map(|v| {
            let (lo, hi) = crate::geom::bbox(&v.paths).unwrap();
            (lo[0] + hi[0]) / 2.0
        })
        .collect();
    assert_eq!(middles, [20.0, 60.0, 100.0]);
    // Without column names, the columns go to the {name}s in order.
    let (names, lines) = crate::formula::read_data("Martin;Anne", false);
    assert!(names.is_empty() && lines[0][0] == "Martin");
}

/// A drawing in inches brought into a job in millimetres comes in at its real size, and the
/// window that says so lets its numbers be counted another way.
#[test]
fn the_size_of_a_drawing_can_be_put_right_after_the_import() {
    let dir = scratch_folder("import-size");
    let file = dir.join("plate.dxf");
    let header = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n1\n0\nENDSEC\n";
    let body = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n1\n20\n1\n11\n3\n21\n2\n0\nTEXT\n8\n0\n1\nhi\n0\nENDSEC\n0\nEOF\n";
    std::fs::write(&file, format!("{header}{body}")).unwrap();
    let mut h = job_with_square([3.0, 3.0]);
    h.state_mut().work.doc.set_units(crate::project::Units::Mm);
    h.state_mut().import_files(&[file]);
    h.run();
    let wide = |h: &egui_kittest::Harness<App>| {
        let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors.last().unwrap().paths).unwrap();
        hi[0] - lo[0]
    };
    assert!((wide(&h) - 50.8).abs() < 1e-9);
    assert!(h.get_all_by_label("About the import").count() >= 1);
    assert!(h.get_all_by_label_contains("Left out: texts (1)").count() >= 1);
    click(&mut h, "millimetres");
    assert!((wide(&h) - 2.0).abs() < 1e-9);
    // Undone, the choice goes back too: the other one can be taken again.
    h.state_mut().do_undo();
    h.run();
    assert!((wide(&h) - 50.8).abs() < 1e-9);
    click(&mut h, "millimetres");
    assert!((wide(&h) - 2.0).abs() < 1e-9);
    click(&mut h, "inches");
    assert!((wide(&h) - 50.8).abs() < 1e-9);
    click(&mut h, "OK");
    h.run();
    assert_eq!(h.query_all_by_label("About the import").count(), 0);
    // Closed, it can be opened again.
    click(&mut h, "File");
    click(&mut h, "About the import");
    h.run();
    h.get_by_label_contains("Left out: texts (1)");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Writes a file, imports it in a job in millimetres of the sample's size, and gives the window's state.
fn imported(name: &str, text: &str) -> (egui_kittest::Harness<'static, App>, bool) {
    let dir = scratch_folder(&format!("import-{name}"));
    let file = dir.join(name);
    std::fs::write(&file, text).unwrap();
    let mut h = job_with_square([3.0, 3.0]);
    h.state_mut().work.doc.set_units(crate::project::Units::Mm);
    h.state_mut().import_files(&[file]);
    h.run();
    let _ = std::fs::remove_dir_all(&dir);
    let shown = h.query_all_by_label("OK").count() > 0;
    (h, shown)
}

#[test]
fn the_window_about_an_import_opens_only_for_what_matters() {
    let (h, shown) = imported("plain.svg", r#"<svg width="96" height="48" viewBox="0 0 96 48"><rect width="96" height="48"/></svg>"#);
    assert!(!shown, "a size in dots is only said");
    let status = &h.state().work.notices.status;
    assert!(status.contains("96 dots to the inch") && status.contains("It is 25.4 × 12.7 mm."), "{status}");
    assert!(h.state().files.import_notice.any(), "it can still be opened");
    let (h, shown) = imported("real.svg", r#"<svg width="9mm" height="9mm" viewBox="0 0 9 9"><rect width="9" height="9"/></svg>"#);
    assert!(!shown && !h.state().files.import_notice.any());
    let (_, shown) = imported("words.svg", r#"<svg width="96" height="48"><rect width="96" height="48"/><flowRoot>a</flowRoot></svg>"#);
    assert!(shown, "something was left out");
    let dxf = |to: f64| format!("0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n{to}\n21\n1\n0\nENDSEC\n0\nEOF\n");
    // The sheet is 254 mm.
    for (to, odd) in [(100.0, false), (4.0, true), (2540.0, true)] {
        assert_eq!(imported("unit.dxf", &dxf(to)).1, odd, "{to}");
    }
}

#[test]
fn a_drill_files_holes_can_be_spread_another_way() {
    let (mut h, shown) = imported("plate.drl", "M48\nMETRIC,TZ\nT1C2.0\n%\nT1\nX10000Y10000\nX20000Y10000\nM30\n");
    assert!(shown);
    let spread = |h: &egui_kittest::Harness<App>| {
        let v = &h.state().work.doc.vectors;
        let [a, b] = [&v[v.len() - 2], &v[v.len() - 1]].map(|v| crate::geom::bbox(&v.paths).unwrap());
        assert!((a.1[0] - a.0[0] - 2.0).abs() < 0.02, "as big as they were");
        (b.0[0] - a.0[0]).round()
    };
    assert_eq!(spread(&h), 10.0);
    click(&mut h, "4 digits before the point, 2 after");
    assert_eq!(spread(&h), 100.0);
    h.state_mut().do_undo();
    h.run();
    assert_eq!(spread(&h), 10.0);
    click(&mut h, "2 digits before the point, 4 after");
    assert_eq!(spread(&h), 1.0);
    h.state_mut().do_undo();
    h.state_mut().do_redo();
    h.run();
    click(&mut h, "3 digits before the point, 3 after");
    assert_eq!(spread(&h), 10.0);
}
