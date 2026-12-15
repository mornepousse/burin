//! Tests of the pictures: their sizes, their order and how sharp they are.

use super::*;

#[test]
fn a_groove_one_cell_wide_still_shows_in_the_sharp_picture() {
    let cell = Grid::new(10.0, 10.0, 1_000_000, 0.0).cell;
    let baked = surface(1_000_000, |x, _| ((x - 5.01).abs() < cell * 0.6).then_some(-0.1));
    let s = scene(&baked);
    let (w, h, samples) = picture_size(TEST_VIEW, 1.0, s.proj.scale, baked.cell, true, MOST_QUICK_PIXELS);
    assert!(samples >= 2, "{samples}");
    let picture = s.render(TEST_VIEW, w, h, samples, EDGE_SAMPLES);
    // Along the screen row through the middle of the job: the groove is the darkest spot.
    let middle = s.proj.project(5.0, 5.0, 0.0);
    let y = middle.y as usize;
    let row = &picture[y * w..(y + 1) * w];
    let plain = row[middle.x as usize + 60].r();
    let groove = row[middle.x as usize - 30..middle.x as usize + 30].iter().map(|p| p.r()).min().unwrap();
    assert!(groove + 6 < plain, "groove {groove} plain {plain}");
}

#[test]
fn the_sharp_picture_softens_the_board_edge_and_the_quick_one_does_not() {
    let baked = surface(40_000, |_, _| None);
    let s = scene(&baked);
    let partial = |p: &Vec<Color32>| p.iter().filter(|c| c.a() > 0 && c.a() < 255).count();
    let sharp = s.render(TEST_VIEW, 200, 200, 1, EDGE_SAMPLES);
    assert!(partial(&sharp) > 20);
    let levels: std::collections::HashSet<u8> = sharp.iter().map(|c| c.a()).collect();
    assert!(levels.len() > 8, "edges fade in many steps, not a few: {}", levels.len());
    let quick = s.render(TEST_VIEW, 200, 200, 1, 1);
    assert_eq!(partial(&quick), 0);
    assert!(quick.iter().any(|c| c.a() == 0) && quick.iter().any(|c| c.a() == 255), "board and background");
}

#[test]
fn picture_sizes_stay_within_their_limits() {
    let big = Rect::from_min_size(pos2(0.0, 0.0), vec2(2500.0, 1500.0));
    let (w, h, samples) = picture_size(big, 1.0, 50.0, 0.01, false, MOST_QUICK_PIXELS);
    assert_eq!(samples, 1);
    assert!(w * h <= 1_210_000, "{w} {h}");
    let (w, h, samples) = picture_size(big, 1.0, 50.0, 0.01, true, MOST_QUICK_PIXELS);
    assert_eq!((w, h), (2500, 1500));
    assert!(w * h * samples * samples <= 8_000_000, "{samples}");
    let (_, _, samples) = picture_size(TEST_VIEW, 1.0, 35.0, 0.01, true, MOST_QUICK_PIXELS);
    assert_eq!(samples, 3, "coarse views look closer so thin cuts are not skipped");
    let (_, _, samples) = picture_size(TEST_VIEW, 1.0, 200.0, 0.01, true, MOST_QUICK_PIXELS);
    assert_eq!(samples, 1, "zoomed in, one look per pixel is enough away from edges");
    let (w, h, _) = picture_size(TEST_VIEW, 2.0, 35.0, 0.01, true, MOST_QUICK_PIXELS);
    assert_eq!((w, h), (1400, 1400), "follows the screen's real pixels");
}

#[test]
fn a_good_picture_comes_first_unless_the_light_one_is_all_there_is() {
    let mut a = carved_sample();
    let job = a.work.doc.job.clone();
    let proj = Projection::new(a.model3d.view.cam, TEST_VIEW, job.width(), job.height());
    let handed = |a: &App| {
        let mut stages = Vec::new();
        let mut surfaces = 0;
        a.model3d.view.order(&a.work, &a.layout, &proj, a.image_key(TEST_VIEW, 1.0, true)).run(&AtomicBool::new(false), &mut |done| {
            stages.push(done.key.fine);
            surfaces += usize::from(done.baked.cuts.is_some());
            assert_eq!(
                (done.picture.resolution()[0], done.picture.resolution()[1]),
                (TEST_VIEW.width() as usize, TEST_VIEW.height() as usize),
                "never the small picture"
            );
        });
        (stages, surfaces)
    };
    for q in [Quality3d::Balanced, Quality3d::Sharp] {
        a.model3d.view.surface.quality = q;
        assert_eq!(handed(&a), (vec![false, true], 2), "{q:?}");
    }
    a.model3d.view.surface.quality = Quality3d::Light;
    assert_eq!(handed(&a), (vec![true], 0), "the light picture needs nothing more than the grid");
}

#[test]
fn the_quality_decides_how_much_each_picture_looks_at() {
    assert_eq!(Quality3d::Sharp.samples(), (3, EDGE_SAMPLES), "sharp is the picture there was before");
    assert!(Quality3d::Light.samples().0 == 1 && Quality3d::Balanced.samples().1 < EDGE_SAMPLES);
    let mut a = App::for_tests();
    a.load_sample();
    a.work.doc.toolpaths[0].op.tool.dia = 0.001;
    for (q, most) in [(Quality3d::Light, 4_000_000), (Quality3d::Balanced, 8_000_000), (Quality3d::Sharp, 16_000_000)] {
        a.model3d.view.surface.quality = q;
        assert_eq!(a.sim_points(), most);
    }
}

#[test]
fn the_quick_picture_reads_only_the_grid_and_can_be_stopped() {
    let baked = surface(40_000, |x, y| inside(x, y, 3.0, 7.0).then_some(-0.2));
    let mut s = scene(&baked);
    s.quick = true;
    let quick = s.render(TEST_VIEW, 100, 100, 1, 1);
    assert!(quick.iter().any(|c| c.a() == 255), "it draws");
    // Told to stop, nothing is drawn.
    let stop = AtomicBool::new(true);
    s.stop = Some(&stop);
    let stopped = s.render(TEST_VIEW, 100, 100, 1, EDGE_SAMPLES);
    assert!(stopped.iter().all(|c| c.a() == 0));
}

#[test]
fn the_quick_picture_is_as_small_as_it_is_told() {
    let big = Rect::from_min_size(pos2(0.0, 0.0), vec2(2000.0, 1000.0));
    let (w, h, samples) = picture_size(big, 1.0, 50.0, 0.01, false, 60_000.0);
    assert!(w * h <= 61_000 && samples == 1, "{w} {h}");
    assert!((w as f32 / h as f32 - 2.0).abs() < 0.05, "keeping its shape");
}

#[test]
fn the_light_stays_on_the_job_unless_it_follows_the_viewer() {
    let turned = Camera { yaw: Camera::iso().yaw + std::f32::consts::FRAC_PI_2, ..Camera::iso() };
    assert_eq!(key_light(&turned, false), KEY_LIGHT);
    let start = key_light(&Camera::iso(), true);
    assert!(start.iter().zip(KEY_LIGHT).all(|(a, b)| (a - b).abs() < 1e-6), "the same at the starting view");
    let follows = key_light(&turned, true);
    // A quarter turn of the view takes the light a quarter turn the other way around the job.
    assert!((follows[0] - KEY_LIGHT[1]).abs() < 1e-5 && (follows[1] + KEY_LIGHT[0]).abs() < 1e-5, "{follows:?}");
    assert_eq!(follows[2], KEY_LIGHT[2]);
}
