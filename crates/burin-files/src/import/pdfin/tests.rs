//! Tests of the PDF and PostScript reader.

use super::objects::Object;
use super::streams::{a85_decoded, hex_decoded, UNPACKED_BYTES_BUDGET};
use super::*;
use crate::import::Budget;
use crate::import::LeftOut;

/// A stream's bytes, its filters undone, with the whole budget of a file.
fn stream_data(bytes: &[u8], o: &Object) -> Option<Vec<u8>> {
    super::streams::stream_data(bytes, o, &mut Budget::of_bytes(UNPACKED_BYTES_BUDGET))
}

/// A PDF as a drawing program writes one, its page content compressed: a rectangle stroked and
/// a circle-ish curve filled, under a transform that turns points into a page of 72 per inch.
fn small_pdf(content: &str, compressed: bool) -> Vec<u8> {
    let data = if compressed { miniz_oxide::deflate::compress_to_vec_zlib(content.as_bytes(), 6) } else { content.as_bytes().to_vec() };
    let filter = if compressed { "/Filter /FlateDecode " } else { "" };
    let mut pdf = b"%PDF-1.5\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 720 360] >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>\nendobj\n".to_vec();
    pdf.extend_from_slice(format!("4 0 obj\n<< {filter}/Length {} >>\nstream\n", data.len()).as_bytes());
    pdf.extend_from_slice(&data);
    pdf.extend_from_slice(b"\nendstream\nendobj\ntrailer << /Root 1 0 R >>\n%%EOF\n");
    pdf
}

#[test]
fn a_pdf_pages_lines_come_in_at_their_size() {
    // A 1 × 0.5 inch rectangle at (1, 1) inch, stroked; and the same filled then stroked (one shape).
    for compressed in [false, true] {
        let pdf = small_pdf(
            "q 1 0 0 1 72 72 cm 0 0 72 36 re S Q\n0.5 w 300 100 m 372 100 l 372 172 l h f 300 100 m 372 100 l 372 172 l h S",
            compressed,
        );
        let d = read(&pdf, 1.0).unwrap();
        assert_eq!(d.objects.len(), 2, "two shapes, the second painted twice: {:?}", d.objects);
        let r = &d.objects[0][0];
        assert!(r.closed && r.pts.len() == 4);
        let (lo, hi) = burin_geometry::geom::bbox(std::slice::from_ref(r)).unwrap();
        assert!(
            (lo[0] - 1.0).abs() < 1e-9 && (lo[1] - 1.0).abs() < 1e-9 && (hi[0] - 2.0).abs() < 1e-9 && (hi[1] - 1.5).abs() < 1e-9,
            "{lo:?} {hi:?}"
        );
        assert!(d.objects[1][0].closed, "a filled triangle");
    }
}

/// Streams written in hexadecimal then compressed, as a CAD program's PDF export writes them,
/// and ASCII85 text, are read too.
#[test]
fn filter_chains_are_undone_in_order() {
    let content = b"0 0 m 72 0 l 72 72 l h S";
    let packed = miniz_oxide::deflate::compress_to_vec_zlib(content, 6);
    let hex: String = packed.iter().map(|b| format!("{b:02X}")).collect::<String>() + ">";
    let o = Object { text: b"<< /Length 9 /Filter [/ASCIIHexDecode /FlateDecode ] >>".to_vec(), stream: Some((0, hex.len())) };
    assert_eq!(stream_data(hex.as_bytes(), &o).unwrap(), content);
    assert_eq!(a85_decoded(b"<~87cURD]i,\"Ebo80~>", usize::MAX).unwrap(), b"Hello World!");
    assert_eq!(hex_decoded(b"48 65 6C6C6F>"), b"Hello");
}

#[test]
fn curves_are_followed_and_clipping_paths_left_out() {
    let pdf = small_pdf("0 0 720 360 re W n 0 0 m 0 72 72 72 72 0 c S", true);
    let d = read(&pdf, 25.4).unwrap();
    assert_eq!(d.objects.len(), 1, "the clip isn't a shape");
    let p = &d.objects[0][0];
    assert!(!p.closed && p.pts.len() > 8);
    let top = p.pts.iter().map(|q| q[1]).fold(f64::MIN, f64::max);
    // A cubic from (0,0) up to 72 and back peaks at 3/4 of its control height: 54 pt = 19.05 mm.
    assert!((top - 19.05).abs() < 0.01, "{top}");
}

#[test]
fn an_eps_file_is_read_from_its_commands() {
    // Burin's own EPS export, read back.
    let paths = vec![Path::closed(burin_geometry::geom::rect([1.0, 1.0], 1.0, 1.0, 0.0))];
    let eps = crate::export::eps_text(&paths, 10.0, 5.0, 72.0);
    let d = read(eps.as_bytes(), 1.0).unwrap();
    assert_eq!(d.objects.len(), 1, "{eps}");
    let (lo, hi) = burin_geometry::geom::bbox(&d.objects[0]).unwrap();
    assert!((lo[0] - 0.5).abs() < 1e-6 && (hi[1] - 1.5).abs() < 1e-6, "{lo:?} {hi:?}");
    // Illustrator's names, and a procedure definition that isn't drawn.
    let ai = b"%!PS-Adobe-3.0\n/m {moveto} def\n%%EndProlog\n0 0 m\n72 0 L\n72 72 L\n0 72 L\nf\n";
    let d = read(ai, 1.0).unwrap();
    assert_eq!(d.objects.len(), 1);
    assert!(d.objects[0][0].closed && d.objects[0][0].pts.len() == 4);
}

/// A PDF of the objects given, each with its number.
fn pdf_of(objects: &[(u32, String)]) -> Vec<u8> {
    let body: String = objects.iter().map(|(n, o)| format!("{n} 0 obj\n{o}\nendobj\n")).collect();
    format!("%PDF-1.4\n{body}trailer << /Root 1 0 R >>\n%%EOF\n").into_bytes()
}

fn stream(dict: &str, content: &str) -> String {
    format!("<< {dict} /Length {} >>\nstream\n{content}\nendstream", content.len())
}

/// A document of one page: what the tree of pages says, what the page says, what it draws, and other objects.
fn page(tree: &str, own: &str, content: &str, others: &[(u32, String)]) -> Vec<u8> {
    let mut objects = vec![
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, format!("<< /Type /Pages /Kids [3 0 R] /Count 1 {tree} >>")),
        (3, format!("<< /Type /Page /Parent 2 0 R /Contents 4 0 R {own} >>")),
        (4, stream("", content)),
    ];
    objects.extend_from_slice(others);
    pdf_of(&objects)
}

/// The box of everything a file draws, in inches.
fn box_of(file: &[u8]) -> (burin_geometry::geom::P, burin_geometry::geom::P) {
    burin_geometry::geom::bbox(read(file, 1.0).unwrap().objects.iter().flatten()).unwrap()
}

#[test]
fn a_page_comes_in_the_way_it_is_shown() {
    // From 1, 0.5 inch: 2 wide, 1 high; on a page of 10 × 5.
    let draw = "72 36 144 72 re S";
    let near = |got: (burin_geometry::geom::P, burin_geometry::geom::P), lo: [f64; 2], hi: [f64; 2]| {
        let off = (0..2).map(|k| (got.0[k] - lo[k]).abs().max((got.1[k] - hi[k]).abs())).fold(0.0, f64::max);
        assert!(off < 1e-9, "{got:?} is not {lo:?} {hi:?}");
    };
    near(box_of(&page("/MediaBox [0 0 720 360]", "", draw, &[])), [1.0, 0.5], [3.0, 1.5]);
    near(box_of(&page("/MediaBox 9 0 R", "", draw, &[(9, "[72 0 792 360]".into())])), [0.0, 0.5], [2.0, 1.5]);
    // A large sheet counts in a unit of its own.
    near(box_of(&page("/MediaBox [0 0 720 360]", "/UserUnit 2", draw, &[])), [2.0, 1.0], [6.0, 3.0]);
    near(box_of(&page("/MediaBox [0 0 720 360] /Rotate 90", "", draw, &[])), [0.5, 7.0], [1.5, 9.0]);
    near(box_of(&page("/MediaBox [0 0 720 360]", "/Rotate 180", draw, &[])), [7.0, 3.5], [9.0, 4.5]);
    near(box_of(&page("/MediaBox [0 0 720 360]", "/Rotate 270", draw, &[])), [3.5, 1.0], [4.5, 3.0]);
}

#[test]
fn the_first_page_is_the_documents_first() {
    let file = pdf_of(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".into()),
        (2, "<< /Type /Pages /Kids [6 0 R 3 0 R] /MediaBox [0 0 720 360] >>".into()),
        (3, "<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>".into()),
        (4, stream("", "0 0 72 72 re S")),
        (6, "<< /Type /Page /Parent 2 0 R /Contents 7 0 R >>".into()),
        (7, stream("", "0 0 360 72 re S")),
    ]);
    assert!((box_of(&file).1[0] - 5.0).abs() < 1e-9);
    assert!(!read(&file, 1.0).unwrap().said.is_empty());
}

#[test]
fn the_pages_above_give_their_forms_and_hidden_layers_stay_out() {
    let content = "/F Do /OC /L1 BDC 0 0 9 9 re S EMC /OC /L2 BDC 0 0 8 8 re f EMC /P Do BT (a) Tj (b) Tj ET BT 3 Tr (seen by nobody) Tj ET 1 1 5 5 re W f";
    let mut file = page(
        "/MediaBox [0 0 720 360] /Resources << /XObject << /F 5 0 R /P 6 0 R >> /Properties << /L1 7 0 R /L2 8 0 R >> >>",
        "",
        content,
        &[
            (5, stream("/Subtype /Form", "0 0 72 72 re S")),
            (6, "<< /Subtype /Image >>".into()),
            (7, "<< /Type /OCG /Name (a) >>".into()),
            (8, "<< /Type /OCG /Name (b) >>".into()),
        ],
    );
    let catalog = b"/Type /Catalog";
    let at = find(&file, catalog, 0).unwrap() + catalog.len();
    file.splice(at..at, b" /OCProperties << /OCGs [7 0 R 8 0 R] /D << /OFF [7 0 R] >> >>".iter().copied());
    let d = read(&file, 1.0).unwrap();
    assert_eq!(d.objects.len(), 3, "the form, what is on the layer shown, what is painted through a clip");
    let of = |k| d.left_out.of(k);
    assert_eq!([of(LeftOut::Hidden), of(LeftOut::Picture), of(LeftOut::Text)], [1, 1, 1]);
}

#[test]
fn locked_and_empty_files_are_explained() {
    let mut locked = page("/MediaBox [0 0 9 9]", "", "xx", &[]);
    let at = find(&locked, b"/Root", 0).unwrap();
    locked.splice(at..at, b"/Encrypt 9 0 R ".iter().copied());
    assert!(read(&locked, 1.0).unwrap_err().contains("protected"));
    let notice = "BT (This file was saved without PDF Content.) Tj ET";
    assert!(read(&page("/MediaBox [0 0 9 9]", "", notice, &[]), 1.0).unwrap_err().contains("compatibility"));
}

#[test]
fn streams_packed_in_older_ways_are_read() {
    // LZW, as its makers show it: 80 0B 60 50 22 0C 0C 85 01.
    let lzw = [0x80, 0x0B, 0x60, 0x50, 0x22, 0x0C, 0x0C, 0x85, 0x01];
    let of = |filter: &str, len: usize| Object { text: format!("<< /Filter /{filter} >>").into_bytes(), stream: Some((0, len)) };
    assert_eq!(stream_data(&lzw, &of("LZWDecode", 9)).unwrap(), b"-----A---B");
    assert_eq!(stream_data(b"\x02abc\xFEx\x80", &of("RunLengthDecode", 7)).unwrap(), b"abcxxx");
    // Cut short, what came before is kept; and a checksum ending in a line end spoils nothing.
    let packed = miniz_oxide::deflate::compress_to_vec_zlib(&b"0 0 m 5 5 l S\n".repeat(400), 6);
    assert!(!stream_data(&packed, &of("FlateDecode", packed.len() - 8)).unwrap().is_empty());
}

#[test]
fn an_eps_files_own_names_moves_and_arcs_are_followed() {
    let eps = |body: &str| format!("\u{4}%!PS-Adobe-3.0 EPSF-3.0\n{body}\nshowpage\n").into_bytes();
    let d = box_of(&eps("/M {moveto} bind def /R {rlineto} def /C {closepath stroke} bind def /C2 { C } def\n0 0 M 72 0 R 0 72 R C2"));
    assert!((d.1[0] - 1.0).abs() < 1e-9 && (d.1[1] - 1.0).abs() < 1e-9, "{d:?}");
    let d = box_of(&eps("gsave 72 72 translate 2 2 scale newpath 0 0 36 0 360 arc stroke grestore"));
    assert!(d.0[0].abs() < 1e-3 && (d.1[0] - 2.0).abs() < 1e-3, "{d:?}");
    // The path filled inside gsave is still there to be stroked: one shape.
    let d = read(&eps("0 0 moveto 9 0 rlineto 0 9 rlineto closepath gsave fill grestore stroke (words) show"), 1.0).unwrap();
    assert_eq!((d.objects.len(), d.left_out.of(LeftOut::Text)), (1, 1));
}

/// How many points a drawing holds, all its shapes together.
fn points_of(d: &Drawing) -> usize {
    d.objects.iter().flatten().map(|p| p.pts.len()).sum()
}

#[test]
fn a_file_of_endless_curves_stops_at_the_point_limit() {
    // Each curve of about 20 bytes is followed in 400 steps.
    let curves = "0 0 9e9 9e9 1 1 curveto\n".repeat(5_000);
    let d = read(format!("%!PS\n0 0 moveto\n{curves}stroke\n").as_bytes(), 25.4).unwrap();
    assert!(d.left_out.of(LeftOut::TooBig) > 0, "{:?}", d.left_out);
    assert!(points_of(&d) <= crate::import::budget::POINTS_ONLY_ALLOWANCE);
    // Arcs of a huge radius: 4096 steps each.
    let arcs = "0 0 9e9 0 360 arc\n".repeat(500);
    let d = read(format!("%!PS\n{arcs}stroke\n").as_bytes(), 25.4).unwrap();
    assert!(d.left_out.of(LeftOut::TooBig) > 0, "{:?}", d.left_out);
    assert!(points_of(&d) <= crate::import::budget::POINTS_ONLY_ALLOWANCE);
}

#[test]
fn copies_of_a_long_path_kept_by_gsave_count_against_the_point_limit() {
    let curves = "0 0 9e9 9e9 1 1 curveto\n".repeat(500);
    let saves = "gsave\n".repeat(10);
    let d = read(format!("%!PS\n0 0 moveto\n{curves}{saves}stroke\n").as_bytes(), 25.4).unwrap();
    assert!(d.left_out.of(LeftOut::TooBig) > 0, "{:?}", d.left_out);
}

#[test]
fn run_lengths_undone_again_and_again_stop_at_the_unpacked_limit() {
    // Two bytes that each run-length pass makes 64 times longer: six passes would be 137 GB.
    for passes in [4, 6] {
        let filters = "/RL ".repeat(passes);
        let mut file = page("/MediaBox [0 0 9 9]", "", "0 0 9 9 re S", &[]);
        let at = find(&file, b"4 0 obj", 0).unwrap();
        let end = find(&file, b"endobj", at).unwrap();
        let packed = format!("4 0 obj\n<< /Filter [{filters}] /Length 2 >>\nstream\n\u{81}\u{81}\nendstream\n");
        // The two bytes as they are, not as UTF-8.
        let packed: Vec<u8> = packed.chars().map(|c| c as u32 as u8).collect();
        file.splice(at..end, packed);
        let started = std::time::Instant::now();
        let d = read(&file, 1.0).unwrap();
        assert!(d.said.iter().any(|s| s.contains("couldn't be unpacked")), "{passes}: {:?}", d.said);
        assert!(started.elapsed().as_secs() < 10);
    }
}

#[test]
fn objects_packed_over_one_another_are_copied_once() {
    // A pack whose objects each say they reach to its end: each copy would be the whole pack.
    let body = "0 ".repeat(50_000);
    let count = 2_000;
    let head: String = (0..count).map(|k| format!("{} {} ", 10 + k, if k % 2 == 0 { 0 } else { body.len() })).collect();
    let data = format!("{head}{body}");
    let pack = format!("<< /Type /ObjStm /N {count} /First {} /Length {} >>\nstream\n{data}\nendstream", head.len(), data.len());
    let file = pdf_of(&[(5, pack)]);
    let mut objects = objects::objects_of(&file);
    objects::unpack_object_streams(&file, &mut objects, &mut Budget::of_bytes(UNPACKED_BYTES_BUDGET));
    let copied: usize = objects.values().map(|o| o.text.len()).sum();
    assert!(copied < 2 * file.len(), "{copied} bytes copied from a file of {}", file.len());
}

#[test]
fn objects_with_no_stream_are_found_without_reading_to_the_end_each_time() {
    let body: String = (0..30_000).map(|k| format!("{k} 0 obj\n<< /K {k} >>\nendobj\n")).collect();
    let file = format!("%PDF-1.4\n{body}");
    let started = std::time::Instant::now();
    assert_eq!(objects::objects_of(file.as_bytes()).len(), 30_000);
    assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
}

#[test]
fn the_streams_of_a_file_together_stop_at_the_unpacked_limit() {
    // Each stream alone is under the limit of one stream; all of them together are not.
    let run = vec![0x81u8, 0x81];
    let o = Object { text: b"<< /Filter [/RL /RL] >>".to_vec(), stream: Some((0, 2)) };
    let mut budget = Budget::of_bytes(UNPACKED_BYTES_BUDGET);
    let read: Vec<bool> = (0..1_000).map(|_| super::streams::stream_data(&run, &o, &mut budget).is_some()).collect();
    assert!(read[0] && !read[999], "the first is read, the last is not");
}

#[test]
fn a_long_form_drawn_again_and_again_stops_at_the_work_limit() {
    // A form of nothing but `q Q`, drawn a thousand times: each time all of it was read again.
    let form = "q Q\n".repeat(100_000);
    let draws = "/A Do\n".repeat(1_000);
    let file = page("/MediaBox [0 0 9 9] /Resources << /XObject << /A 5 0 R >> >>", "", &draws, &[(5, stream("/Subtype /Form", &form))]);
    let started = std::time::Instant::now();
    let d = read(&file, 1.0).unwrap();
    assert!(d.left_out.of(LeftOut::TooBig) > 0, "{:?}", d.left_out);
    assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
}

#[test]
fn layers_looked_up_again_and_again_in_long_resources_are_looked_through_once() {
    // Each marked part looks its layer up through resources padded to 50 kB: once is enough.
    let padding = "/Pad 0 ".repeat(7_000);
    let marks = "/OC /L BDC EMC\n".repeat(20_000);
    let file = page(
        &format!("/MediaBox [0 0 9 9] /Resources << {padding} /Properties << /L 7 0 R >> >>"),
        "",
        &marks,
        &[(7, "<< /Type /OCG >>".into())],
    );
    let started = std::time::Instant::now();
    let d = read(&file, 1.0).unwrap();
    assert_eq!(d.left_out.of(LeftOut::TooBig), 0, "{:?}", d.left_out);
    assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
}

#[test]
fn a_set_of_layers_with_a_long_list_is_read_once_for_all_its_marks() {
    // One set naming 200 000 layers, its parts marked 2 000 times: the list was read at each mark.
    let members = "8 0 R ".repeat(200_000);
    let marks = "/OC /L BDC EMC\n".repeat(2_000);
    let file = page(
        "/MediaBox [0 0 9 9] /Resources << /Properties << /L 7 0 R >> >>",
        "",
        &marks,
        &[(7, format!("<< /Type /OCMD /OCGs [{members}] >>")), (8, "<< /Type /OCG >>".into())],
    );
    let started = std::time::Instant::now();
    read(&file, 1.0).unwrap();
    assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
}

#[test]
fn a_picture_with_a_long_description_drawn_again_and_again_is_looked_at_once() {
    // A picture whose own description runs to 2 MB, drawn 2 000 times.
    let padding = "/Pad 0 ".repeat(300_000);
    let draws = "/I Do\n".repeat(2_000);
    let file = page(
        "/MediaBox [0 0 9 9] /Resources << /XObject << /I 5 0 R >> >>",
        "",
        &draws,
        &[(5, stream(&format!("{padding} /Subtype /Image"), "x"))],
    );
    let started = std::time::Instant::now();
    let d = read(&file, 1.0).unwrap();
    assert!(d.left_out.of(LeftOut::Picture) > 0, "{:?}", d.left_out);
    assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
}

#[test]
fn a_page_drawing_many_things_from_a_long_list_reads_whole() {
    // As a drawing program writes a busy plan: 6 000 pictures and a form in one list of
    // about 100 kB, the pictures drawn 50 000 times in all and the form 5 000 times.
    let mut list: String = (0..6_000).map(|k| format!("/Im{k} 6 0 R ")).collect();
    list.push_str("/Fm 5 0 R ");
    let mut draws: String = (0..50_000).map(|k| format!("/Im{} Do\n", k % 6_000)).collect();
    draws.push_str(&"/Fm Do\n".repeat(5_000));
    draws.push_str("1 0 0 1 3 3 cm /Fm Do\n");
    let file = page(
        &format!("/MediaBox [0 0 9 9] /Resources << /XObject << {list}>> >>"),
        "",
        &draws,
        &[(5, stream("/Subtype /Form", "0 0 1 1 re S")), (6, stream("/Subtype /Image", "x"))],
    );
    let started = std::time::Instant::now();
    let d = read(&file, 72.0).unwrap();
    assert_eq!(d.left_out.of(LeftOut::TooMany), 0, "{:?}", d.left_out);
    assert_eq!(d.left_out.of(LeftOut::TooBig), 0, "{:?}", d.left_out);
    let (_, hi) = burin_geometry::geom::bbox(d.objects.iter().flatten()).unwrap();
    assert!((hi[0] - 4.0).abs() < 1e-9, "the last form is drawn too: {hi:?}");
    assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
}

#[test]
fn inline_pictures_with_no_end_are_passed_over_once() {
    let content = "BI\n".repeat(100_000);
    let started = std::time::Instant::now();
    let d = read(&page("/MediaBox [0 0 9 9]", "", &content, &[]), 1.0).unwrap();
    assert_eq!(d.left_out.of(LeftOut::Picture), 1);
    assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
}

#[test]
fn gsave_after_gsave_of_a_long_path_does_not_count_it_again_each_time() {
    // A path of many short pieces: counting it means going through each.
    let pieces = "0 0 moveto 1 1 lineto\n".repeat(450_000);
    let saves = "gsave\n".repeat(10_000);
    let started = std::time::Instant::now();
    let d = read(format!("%!PS\n{pieces}{saves}stroke\n").as_bytes(), 25.4).unwrap();
    assert!(d.left_out.of(LeftOut::TooBig) > 0, "{:?}", d.left_out);
    assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
}
