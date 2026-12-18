//! Tests of placing and tracing pictures.

use super::paint::{shown_pixels, SHOWN_SIDE};
use super::*;
use crate::cam::toolpath::OpKind;
use crate::geom::{bbox, signed_area, Path};
use crate::project::pictures::{sort_black_white, sort_colors, trace_color, BitmapRef, Image, TraceFit};
use crate::project::Doc;

/// White picture with a black disc, and optionally a red square.
fn picture(w: usize, h: usize, red_square: bool) -> Image {
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = (x as f64 - 50.0, y as f64 - 50.0);
            let colour = if dx.hypot(dy) < 30.0 {
                [0, 0, 0]
            } else if red_square && (120..170).contains(&x) && (30..80).contains(&y) {
                [220, 20, 20]
            } else {
                [255, 255, 255]
            };
            rgba.extend_from_slice(&[colour[0], colour[1], colour[2], 255]);
        }
    }
    Image { w, h, rgba: Arc::new(rgba) }
}

fn fit() -> TraceFit {
    TraceFit { at: [0.0, 0.0], width: 10.0, corner: 0.82, noise: 2.0 }
}

#[test]
fn a_black_disc_traces_to_one_round_outline_in_the_right_place() {
    let img = picture(100, 100, false);
    let sorted = sort_black_white(&img, 0.5);
    let loops = trace_color(&sorted, 0, fit());
    assert_eq!(loops.len(), 1);
    let (lo, hi) = bbox(&loops).unwrap();
    // Pixel 50,50 of 100 is the middle of a 10 wide job; row 50 from the top too.
    assert!(((lo[0] + hi[0]) / 2.0 - 5.05).abs() < 0.1, "{lo:?} {hi:?}");
    assert!(((lo[1] + hi[1]) / 2.0 - 4.95).abs() < 0.1, "{lo:?} {hi:?}");
    assert!((hi[0] - lo[0] - 6.0).abs() < 0.2, "diameter {}", hi[0] - lo[0]);
    let area = signed_area(&loops[0].pts).abs();
    assert!((area - std::f64::consts::PI * 9.0).abs() < 1.0, "{area}");
    assert!(loops[0].closed);
}

#[test]
fn up_in_the_picture_is_up_on_the_job() {
    // A black bar along the top rows only.
    let (w, h) = (40, 40);
    let mut rgba = vec![255u8; w * h * 4];
    for y in 0..5 {
        for x in 0..w {
            let i = (y * w + x) * 4;
            rgba[i..i + 3].copy_from_slice(&[0, 0, 0]);
        }
    }
    let img = Image { w, h, rgba: Arc::new(rgba) };
    let loops = trace_color(&sort_black_white(&img, 0.5), 0, fit());
    let (lo, _) = bbox(&loops).unwrap();
    assert!(lo[1] > 8.0, "the bar is at the top: {lo:?}");
}

#[test]
fn specks_are_filtered_out_by_the_noise_setting() {
    let (w, h) = (100, 100);
    let mut rgba = vec![255u8; w * h * 4];
    for (x, y) in [(10, 10), (30, 40), (70, 20)] {
        let i = (y * w + x) * 4;
        rgba[i..i + 3].copy_from_slice(&[0, 0, 0]);
    }
    for y in 60..90 {
        for x in 60..90 {
            let i = (y * w + x) * 4;
            rgba[i..i + 3].copy_from_slice(&[0, 0, 0]);
        }
    }
    let img = Image { w, h, rgba: Arc::new(rgba) };
    let sorted = sort_black_white(&img, 0.9);
    assert_eq!(trace_color(&sorted, 0, TraceFit { noise: 5.0, ..fit() }).len(), 1, "only the big square");
}

#[test]
fn a_tighter_corner_fit_keeps_more_points() {
    let sorted = sort_black_white(&picture(100, 100, false), 0.5);
    let tight = trace_color(&sorted, 0, TraceFit { corner: 1.0, ..fit() })[0].pts.len();
    let loose = trace_color(&sorted, 0, TraceFit { corner: 0.0, ..fit() })[0].pts.len();
    assert!(loose < tight && loose >= 6, "loose {loose}, tight {tight}");
}

#[test]
fn colors_are_told_apart_and_traced_separately() {
    let img = picture(200, 100, true);
    let sorted = sort_colors(&img, 3);
    assert_eq!(sorted.palette.len(), 3, "{:?}", sorted.palette);
    let red = sorted.palette.iter().position(|c| c[0] > 150 && c[1] < 100).expect("red is found") as u8;
    let black = sorted.palette.iter().position(|c| c[0] < 60).expect("black is found") as u8;
    assert_eq!(trace_color(&sorted, red, TraceFit { width: 20.0, ..fit() }).len(), 1);
    let disc = trace_color(&sorted, black, TraceFit { width: 20.0, ..fit() });
    assert_eq!(disc.len(), 1);
    assert!(bbox(&disc).unwrap().1[0] < 9.0, "the disc is on the left");
}

#[test]
fn asking_for_more_colors_than_exist_gives_only_real_ones() {
    let sorted = sort_colors(&picture(100, 100, false), 8);
    assert_eq!(sorted.palette.len(), 2, "{:?}", sorted.palette);
}

#[test]
fn very_large_pictures_are_reduced_for_the_screen_only() {
    let img = Image { w: 9000, h: 2, rgba: Arc::new(vec![255; 9000 * 2 * 4]) };
    let (size, pixels) = shown_pixels(&img);
    assert!(size[0] <= SHOWN_SIDE && size[1] >= 1, "{size:?}");
    assert_eq!(pixels.len(), size[0] * size[1] * 4);
    let small = picture(100, 100, false);
    assert_eq!(shown_pixels(&small).0, [100, 100]);
    // A long thin picture still has something to trace.
    assert_eq!(sort_black_white(&img, 0.5).h, 1);
}

#[test]
fn a_missing_picture_is_only_searched_for_once() {
    let mut a = App::for_tests();
    a.new_file();
    a.work.doc.bitmaps.push(BitmapRef {
        name: "gone".into(),
        file: "/nowhere/gone.png".into(),
        at: [0.0, 0.0],
        width: 1.0,
        fade: 0.5,
        visible: true,
        angle: 0.0,
        data: None,
    });
    assert!(a.bitmap_image(0).is_none());
    assert!(a.work.notices.status.contains("can't be found"));
    a.work.notices.status.clear();
    assert!(a.bitmap_image(0).is_none());
    assert!(a.work.notices.status.is_empty(), "not searched again");
}

#[test]
fn transparent_pixels_count_as_white() {
    let img = Image { w: 1, h: 1, rgba: Arc::new(vec![0, 0, 0, 0]) };
    assert_eq!(img.pixel(0, 0), [255.0, 255.0, 255.0]);
}

#[test]
fn a_shape_with_a_hole_gives_two_outlines() {
    let (w, h) = (100, 100);
    let mut rgba = vec![255u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let r = (x as f64 - 50.0).hypot(y as f64 - 50.0);
            if (15.0..35.0).contains(&r) {
                let i = (y * w + x) * 4;
                rgba[i..i + 3].copy_from_slice(&[0, 0, 0]);
            }
        }
    }
    let img = Image { w, h, rgba: Arc::new(rgba) };
    assert_eq!(trace_color(&sort_black_white(&img, 0.5), 0, fit()).len(), 2);
}

#[test]
fn apply_adds_vectors_and_undo_takes_them_away() {
    let mut a = App::for_tests();
    a.new_file();
    a.place_bitmap("disc".into(), "memory".into(), picture(100, 100, false));
    assert!((a.work.doc.bitmaps[0].width - 10.0).abs() < 1e-9, "fills the job");
    let mut f = TraceForm::new();
    a.refresh_sorting(&mut f);
    assert_eq!(f.ticked, vec![true, false], "black is traced, the white background isn't");
    assert_eq!(a.apply_trace(&f), 1);
    assert_eq!(a.work.doc.vectors.len(), 1);
    assert_eq!(a.work.selection.shapes.len(), 1);
    a.do_undo();
    assert!(a.work.doc.vectors.is_empty());
    f.ticked = vec![false, false];
    assert_eq!(a.apply_trace(&f), 0);
    assert!(a.work.notices.status.contains("Nothing to trace"));
}

#[test]
fn grouping_makes_one_shape_from_many_outlines() {
    let mut a = App::for_tests();
    a.new_file();
    a.place_bitmap("disc".into(), "memory".into(), picture(200, 100, true));
    let mut f = TraceForm { color: true, colors: 3, group: true, ..TraceForm::new() };
    a.refresh_sorting(&mut f);
    assert_eq!(a.apply_trace(&f), 2, "black disc and red square");
    assert_eq!(a.work.doc.vectors.len(), 2, "one group for each colour");
}

#[test]
fn a_placed_picture_is_carved_as_grooves_deepest_where_it_is_darkest() {
    let dir = std::env::temp_dir().join(format!("burin-photo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("ball.png");
    crate::ui::states::invented_picture().save(&file).unwrap();
    let mut a = App::for_tests();
    a.new_file();
    a.confirm_job();
    a.import_bitmap(&file).unwrap();
    a.work.doc.bitmaps[0].width = a.work.doc.job.width() / 3.0;
    a.start_op(OpKind::Photo);
    let RightMode::Op { op, .. } = &a.machining.right else { panic!("the form opens") };
    let src = op.photo.clone().expect("the placed picture is taken");
    assert_eq!(op.tool.kind, crate::model3d::relief::ToolKind::VBit);
    assert!((src.size[1] / src.size[0] - 0.75).abs() < 1e-9, "its own proportions");
    a.calculate_op();
    assert_eq!(a.work.doc.toolpaths.len(), 1, "{:?}", a.machining.right);
    let tp = &a.work.doc.toolpaths[0];
    let cuts: Vec<_> = tp.moves().iter().filter(|m| !m.rapid).collect();
    assert!(cuts.len() > 100);
    // The picture is 85% black at its darkest: grooves go that share of the depth down.
    let deepest = cuts.iter().map(|m| m.p[2]).fold(0.0, f64::min);
    assert!(deepest < -tp.op.cut_depth * 0.8 && deepest >= -tp.op.cut_depth - 1e-9, "{deepest}");
    for m in &cuts {
        let (lo, hi) = (src.at, [src.at[0] + src.size[0], src.at[1] + src.size[1]]);
        assert!(
            m.p[0] >= lo[0] - 1e-6 && m.p[0] <= hi[0] + 1e-6 && m.p[1] >= lo[1] - 1e-6 && m.p[1] <= hi[1] + 1e-6,
            "inside the picture: {:?}",
            m.p
        );
    }
    // Recalculate works it out again, with no shapes chosen.
    let before = tp.moves().clone();
    a.work.doc.toolpaths[0].clear_moves();
    a.recalculate_all();
    assert_eq!(*a.work.doc.toolpaths[0].moves(), before);
    // And the project keeps it.
    let back = Doc::from_text(&a.work.doc.to_text().unwrap()).unwrap();
    assert_eq!(back.toolpaths[0].op.photo.as_ref(), Some(&src));
    let _ = std::fs::remove_dir_all(dir);
}

/// With a 3D model and no picture, the model is what's carved, drawn like a pencil drawing.
#[test]
fn the_3d_model_is_carved_as_a_drawing_and_follows_the_model() {
    let mut a = App::for_tests();
    a.new_file();
    a.confirm_job();
    let (w, h) = (a.work.doc.job.width(), a.work.doc.job.height());
    let dome = |a: &mut App, at: f64| {
        let id = a.work.doc.add_vector(vec![Path::closed(crate::geom::circle([at, h / 2.0], h / 6.0))], crate::project::Prim::Free);
        a.work.selection.shapes = vec![id];
        a.add_component(crate::ui::app::ShapeForm {
            profile: crate::model3d::relief::Profile::Round,
            height: 0.3,
            base: 0.0,
            combine: crate::model3d::relief::Combine::Add,
            shaping: Default::default(),
            editing: None,
        });
        a.work.selection.shapes.clear();
    };
    dome(&mut a, w / 4.0);
    assert!(!a.work.doc.components.is_empty());
    a.start_op(OpKind::Photo);
    let RightMode::Op { op, .. } = &mut a.machining.right else { panic!("the form opens") };
    let photo = op.photo.as_mut().expect("the model is taken");
    assert!(photo.from_model);
    photo.sketch = true;
    a.calculate_op();
    assert_eq!(a.work.doc.toolpaths.len(), 1, "{:?}", a.machining.right);
    let reach = |a: &App| a.work.doc.toolpaths[0].moves().iter().filter(|m| !m.rapid).map(|m| m.p[0]).fold(0.0, f64::max);
    assert!(reach(&a) < w / 2.0, "only where the shape is: {}", reach(&a));
    let Some(c) = a.work.doc.components.last_mut() else { panic!("the model is there") };
    c.visible = false;
    dome(&mut a, w * 0.75);
    a.recalculate_all();
    assert!(reach(&a) > w / 2.0, "follows the model: {}", reach(&a));
}

#[test]
fn a_photo_carve_without_a_v_bit_or_a_picture_says_what_it_needs() {
    let mut a = App::for_tests();
    a.new_file();
    a.confirm_job();
    a.start_op(OpKind::Photo);
    a.calculate_op();
    assert!(a.work.doc.toolpaths.is_empty());
    assert!(matches!(&a.machining.right, RightMode::Op { error: Some(e), .. } if e.contains("picture")), "{:?}", a.machining.right);
}

#[test]
fn pictures_load_from_files_and_bad_files_are_explained() {
    let dir = std::env::temp_dir().join(format!("burin-bitmap-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("shape.png");
    let out = std::fs::File::create(&file).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(out), 4, 2);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&[0u8; 32]).unwrap();
    let mut a = App::for_tests();
    a.new_file();
    a.import_bitmap(&file).unwrap();
    assert_eq!(a.work.doc.bitmaps[0].name, "shape.png");
    assert!((a.work.doc.bitmaps[0].width - 10.0).abs() < 1e-9);
    assert!((a.work.doc.bitmaps[0].at[1] - 2.5).abs() < 1e-9, "centred: {:?}", a.work.doc.bitmaps[0].at);
    let bad = dir.join("broken.png");
    crate::platform::write(&bad, "not a picture").unwrap();
    assert!(a.import_bitmap(&bad).unwrap_err().contains("Could not read"));
    // The pixels come back from the file after a project is reopened.
    a.drawing.pictures.pixels.clear();
    assert_eq!(a.bitmap_image(0).unwrap().w, 4);
    std::fs::remove_dir_all(&dir).unwrap();
    a.drawing.pictures.pixels.clear();
    assert!(a.bitmap_image(0).is_none());
    assert!(a.work.notices.status.contains("can't be found"));
}

/// A picture as a project names it, with no pixels kept in the project.
fn named_picture(file: &str) -> BitmapRef {
    BitmapRef { name: "named".into(), file: file.into(), at: [0.0, 0.0], width: 1.0, fade: 0.5, visible: true, angle: 0.0, data: None }
}

#[test]
fn a_picture_on_the_network_shows_as_missing_and_says_why() {
    let mut a = App::for_tests();
    a.new_file();
    a.work.doc.bitmaps.push(named_picture(r"\\server\share\a.png"));
    assert!(a.bitmap_image(0).is_none());
    assert!(a.work.notices.status.contains("network"), "{}", a.work.notices.status);
}

/// Opens the pipe to write into it from time to time, after a while, so that a reader stuck on it goes
/// on (and the test fails instead of waiting for ever). Stops once the pipe is gone.
#[cfg(unix)]
fn free_stuck_readers_after_a_while(pipe: std::path::PathBuf) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(5));
        while std::fs::OpenOptions::new().write(true).open(&pipe).is_ok() {}
    });
}

/// A project whose picture and photo carving name a pipe opens, paints and works out its toolpaths
/// without waiting for the pipe.
#[cfg(unix)]
#[test]
fn a_project_whose_pictures_name_a_pipe_opens_without_waiting() {
    let dir = std::env::temp_dir().join(format!("burin-pipe-project-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("ball.png");
    crate::ui::states::invented_picture().save(&file).unwrap();
    let mut a = App::for_tests();
    a.new_file();
    a.confirm_job();
    a.import_bitmap(&file).unwrap();
    a.start_op(OpKind::Photo);
    a.calculate_op();
    assert_eq!(a.work.doc.toolpaths.len(), 1, "{:?}", a.machining.right);
    // Its picture is then said to be a pipe, as a hostile project would.
    let pipe = dir.join("pipe.png");
    assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
    let named = pipe.display().to_string();
    a.work.doc.bitmaps[0].file = named.clone();
    let tp = &mut a.work.doc.toolpaths[0];
    tp.clear_moves();
    tp.op.photo.as_mut().unwrap().file = named;
    let project = dir.join("pipe.burin");
    a.save_to(project.clone()).unwrap();
    free_stuck_readers_after_a_while(pipe);
    let started = std::time::Instant::now();
    let mut b = App::for_tests();
    b.open_path(project).unwrap();
    assert!(b.work.doc.toolpaths[0].moves().is_empty(), "no picture, no grooves");
    assert!(b.bitmap_image(0).is_none());
    assert!(b.work.notices.status.contains("ordinary"), "{}", b.work.notices.status);
    assert!(started.elapsed() < std::time::Duration::from_secs(4), "waited on the pipe");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_picture_kept_in_the_project_is_shown_without_reading_its_name() {
    let mut a = App::for_tests();
    a.new_file();
    let mut kept = named_picture(r"\\server\share\a.png");
    let mut png = Vec::new();
    crate::ui::states::invented_picture().write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    kept.data = Some(Arc::new(png));
    a.work.doc.bitmaps.push(kept);
    assert!(a.bitmap_image(0).is_some());
}

/// A small PNG that says it is 100 000 pixels square.
fn huge_png() -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut enc = png::Encoder::new(&mut bytes, 100_000, 100_000);
    enc.set_color(png::ColorType::Grayscale);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().unwrap();
    // The start of compressed pixels only: what is said of the size is what matters.
    writer.write_chunk(png::chunk::IDAT, &[0x78, 0x9c, 0x03, 0x00]).unwrap();
    drop(writer);
    bytes
}

/// A small PNG that says it is 100 000 pixels square is refused before its pixels are made.
#[test]
fn a_picture_saying_it_is_huge_is_refused() {
    let why = Image::decode(&huge_png()).unwrap_err();
    assert!(why.contains("too large"), "{why}");
}

/// A picture a project names that is there but can't be shown says why, not that it is missing.
#[test]
fn a_named_picture_that_cant_be_shown_says_why() {
    let dir = std::env::temp_dir().join(format!("burin-named-picture-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (huge, broken) = (dir.join("huge.png"), dir.join("broken.png"));
    std::fs::write(&huge, huge_png()).unwrap();
    std::fs::write(&broken, "not a picture").unwrap();
    for (file, why) in [(&huge, "too large"), (&broken, "Could not read")] {
        let mut a = App::for_tests();
        a.new_file();
        a.work.doc.bitmaps.push(named_picture(&file.display().to_string()));
        assert!(a.bitmap_image(0).is_none());
        let said = &a.work.notices.status;
        assert!(said.contains(why) && !said.contains("can't be found"), "{said}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
