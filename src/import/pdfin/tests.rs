//! Tests of the PDF and PostScript reader.

use super::objects::Object;
use super::streams::{a85_decoded, hex_decoded, stream_data};
use super::*;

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
        let (lo, hi) = crate::geom::bbox(std::slice::from_ref(r)).unwrap();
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
    assert_eq!(a85_decoded(b"<~87cURD]i,\"Ebo80~>").unwrap(), b"Hello World!");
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
    let paths = vec![Path::closed(crate::geom::rect([1.0, 1.0], 1.0, 1.0, 0.0))];
    let eps = crate::export::eps_text(&paths, 10.0, 5.0, 72.0);
    let d = read(eps.as_bytes(), 1.0).unwrap();
    assert_eq!(d.objects.len(), 1, "{eps}");
    let (lo, hi) = crate::geom::bbox(&d.objects[0]).unwrap();
    assert!((lo[0] - 0.5).abs() < 1e-6 && (hi[1] - 1.5).abs() < 1e-6, "{lo:?} {hi:?}");
    // Illustrator's names, and a procedure definition that isn't drawn.
    let ai = b"%!PS-Adobe-3.0\n/m {moveto} def\n%%EndProlog\n0 0 m\n72 0 L\n72 72 L\n0 72 L\nf\n";
    let d = read(ai, 1.0).unwrap();
    assert_eq!(d.objects.len(), 1);
    assert!(d.objects[0][0].closed && d.objects[0][0].pts.len() == 4);
}
