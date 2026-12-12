//! The drawing written as a PDF file, one page for each part of the job.

use super::paper::Paper;
use super::print_setup::{Layout, PrintSetup};
use super::MARGIN_PT;
use burin_base::i18n::tr;
use burin_geometry::geom::Path;

/// The drawing as a PDF on the paper chosen. `size` is the job's width and height in its units, and
/// `points_per_unit` turns those into points.
pub fn pdf(paths: &[Path], size: [f64; 2], points_per_unit: f64, setup: &PrintSetup) -> Vec<u8> {
    let job = [size[0] * points_per_unit, size[1] * points_per_unit];
    let layout = setup.layout(job);
    let art = drawing_strokes(paths, points_per_unit);
    let pages = page_contents(&art, job, setup, &layout);
    let objects = page_objects(&pages, &layout);
    pdf_file(&objects)
}

/// The drawing as strokes, in points.
fn drawing_strokes(paths: &[Path], points_per_unit: f64) -> String {
    let mut art = String::new();
    for path in paths {
        for (i, p) in path.pts.iter().enumerate() {
            art.push_str(&format!("{} {} {}\n", num(p[0] * points_per_unit), num(p[1] * points_per_unit), if i == 0 { "m" } else { "l" }));
        }
        art.push_str(if path.closed { "h S\n" } else { "S\n" });
    }
    art
}

/// What each page draws: the whole job, the job fitted to the page, or the page's share of it
/// with its place written in the margin.
fn page_contents(art: &str, job: [f64; 2], setup: &PrintSetup, layout: &Layout) -> Vec<String> {
    let one_page = setup.paper == Paper::JobSize;
    let room = [layout.page[0] - 2.0 * MARGIN_PT, layout.page[1] - 2.0 * MARGIN_PT];
    let mut pages = Vec::new();
    for row in 0..layout.up {
        for column in 0..layout.across {
            let mut content = String::new();
            if one_page {
                content.push_str(&format!("0.5 w\n{art}"));
            } else if setup.fit {
                // Centred on the page.
                let (dx, dy) = ((layout.page[0] - job[0] * layout.scale) / 2.0, (layout.page[1] - job[1] * layout.scale) / 2.0);
                content.push_str(&format!(
                    "q {s} 0 0 {s} {} {} cm {} w\n{art}Q\n",
                    num(dx),
                    num(dy),
                    num(0.5 / layout.scale),
                    s = num(layout.scale)
                ));
            } else {
                // This page's share of the job, from the bottom left, cut to the room inside the margins.
                let (left, bottom) = (column as f64 * room[0], row as f64 * room[1]);
                content.push_str(&format!(
                    "q {m} {m} {} {} re W n 1 0 0 1 {} {} cm 0.5 w\n{art}Q\n",
                    num(room[0]),
                    num(room[1]),
                    num(MARGIN_PT - left),
                    num(MARGIN_PT - bottom),
                    m = num(MARGIN_PT),
                ));
                // Where the page goes: its column and row, counted from the bottom left, and the edge of its share.
                let label = format!("{} {} / {}", tr("Page"), row * layout.across + column + 1, layout.across * layout.up);
                let place = format!("{}{}", (b'A' + (column % 26) as u8) as char, row + 1);
                content.push_str(&format!(
                    "0.2 w 0.6 G {m} {m} {} {} re S 0 g BT /F1 8 Tf {m} {} Td ({}) Tj ET\n",
                    num(room[0]),
                    num(room[1]),
                    num(MARGIN_PT * 0.4),
                    pdf_text(&format!("{place}   {label}")),
                    m = num(MARGIN_PT),
                ));
            }
            pages.push(content);
        }
    }
    pages
}

/// The file's objects: the catalogue, the list of pages, the font, then each page and what it draws.
fn page_objects(pages: &[String], layout: &Layout) -> Vec<String> {
    let mut objects = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_string()];
    let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    objects.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()));
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string());
    for (i, content) in pages.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
            num(layout.page[0]),
            num(layout.page[1]),
            5 + 2 * i
        ));
        objects.push(format!("<< /Length {} >>\nstream\n{content}endstream", content.len()));
    }
    objects
}

/// The objects written one after the other, with the table that says where each one starts.
fn pdf_file(objects: &[String]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{object}\nendobj\n", i + 1));
    }
    let table = out.len();
    out.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1));
    for offset in offsets {
        out.push_str(&format!("{offset:010} 00000 n \n"));
    }
    out.push_str(&format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n", objects.len() + 1));
    out.into_bytes()
}

/// A number as a PDF holds it: four decimals at most, no zeros left at the end.
fn num(v: f64) -> String {
    let text = format!("{v:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Text for a PDF string: plain letters only, as the standard font has no others.
fn pdf_text(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '(' | ')' | '\\' => format!("\\{c}"),
            c if c.is_ascii() && !c.is_control() => c.to_string(),
            _ => "?".into(),
        })
        .collect()
}
