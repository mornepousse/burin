//! Tests of printing to a PDF file.

use super::paper::Paper;
use super::pdf::pdf;
use super::print_setup::PrintSetup;
use burin_geometry::geom::Path;

/// A sheet of A4, upright: its width and height in points.
const A4: [f64; 2] = [595.2756, 841.8898];

#[test]
fn a_job_bigger_than_the_paper_is_spread_over_pages_at_its_real_size() {
    // 600 x 400 mm on A4 upright: 190 x 277 mm inside the margins.
    let job = [600.0 * 72.0 / 25.4, 400.0 * 72.0 / 25.4];
    let tall = PrintSetup { paper: Paper::A4, landscape: false, fit: false }.layout(job);
    assert_eq!((tall.across, tall.up, tall.scale), (4, 2, 1.0));
    let wide = PrintSetup { landscape: true, ..PrintSetup { paper: Paper::A4, landscape: false, fit: false } }.layout(job);
    assert_eq!((wide.across, wide.up), (3, 3));
    assert!((wide.page[0] - A4[1]).abs() < 0.01, "turned: {:?}", wide.page);
}

#[test]
fn shrinking_keeps_the_proportions_and_never_enlarges() {
    let job = [600.0 * 72.0 / 25.4, 400.0 * 72.0 / 25.4];
    let fit = PrintSetup { paper: Paper::A4, landscape: true, fit: true }.layout(job);
    assert_eq!((fit.across, fit.up), (1, 1));
    assert!((fit.scale - 277.0 / 600.0).abs() < 1e-3, "{}", fit.scale);
    let small = PrintSetup { paper: Paper::A4, landscape: false, fit: true }.layout([100.0, 100.0]);
    assert_eq!(small.scale, 1.0);
}

#[test]
fn the_pdf_has_one_page_for_each_part() {
    let square = Path::closed(vec![[0.0, 0.0], [600.0, 0.0], [600.0, 400.0], [0.0, 400.0]]);
    let setup = PrintSetup { paper: Paper::A4, landscape: false, fit: false };
    let text = String::from_utf8(pdf(std::slice::from_ref(&square), [600.0, 400.0], 72.0 / 25.4, &setup)).unwrap();
    assert!(text.contains("/Count 8"), "4 across and 2 up");
    // To look at it: BURIN_PDF_OUT=/some/file.pdf cargo test the_pdf_has
    if let Ok(out) = std::env::var("BURIN_PDF_OUT") {
        let circle = Path::closed(burin_geometry::geom::circle([300.0, 200.0], 150.0));
        std::fs::write(out, pdf(&[square.clone(), circle], [600.0, 400.0], 72.0 / 25.4, &setup)).unwrap();
    }
    assert!(text.contains("(B2   Page 6 / 8)"), "each page says where it goes");
    let whole = String::from_utf8(pdf(&[square], [600.0, 400.0], 72.0 / 25.4, &PrintSetup::default())).unwrap();
    assert!(whole.contains("/Count 1") && whole.contains("/MediaBox [0 0 1700.7874 1133.8583]"));
}
