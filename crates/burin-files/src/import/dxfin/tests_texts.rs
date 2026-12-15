//! Tests of what the DXF reader brings in besides lines: the outlines of hatchings, dimensions
//! and texts.

use super::*;
use crate::import::LeftOut;
use burin_geometry::fonts::TextAlign;
use burin_geometry::geom::bbox;

/// Pairs of a DXF file, codes and values written one after the other between bars.
fn pairs(list: &str) -> String {
    list.split('|').map(|v| format!("{}\n", v.trim())).collect()
}

fn dxf(blocks: &str, entities: &str) -> String {
    format!("0\nSECTION\n2\nBLOCKS\n{blocks}0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n")
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// A hatching of three loops: a polyline with a bowed side, edges with an arc each way round, and
/// a whole circle drawn clockwise.
#[test]
fn a_hatching_gives_the_outlines_it_fills() {
    let hatch = pairs("0|HATCH|8|H|10|0|20|0|30|0|2|SOLID|70|1|71|0|91|3|92|2|72|1|73|1|93|4|10|0|20|0|42|0|10|10|20|0|42|0|10|10|20|10|42|1|10|0|20|10|42|0|97|0|92|1|93|4|72|1|10|2|20|2|11|4|21|2|72|2|10|4|20|3|40|1|50|270|51|90|73|1|72|1|10|4|20|4|11|2|21|4|72|2|10|2|20|3|40|1|50|270|51|90|73|0|97|0|92|1|93|1|72|2|10|20|20|0|40|2|50|0|51|360|73|0|97|0|75|0|76|1|98|0");
    let d = read(dxf("", &hatch).as_bytes(), true).unwrap();
    assert_eq!(d.shapes.len(), 3);
    assert!(d.shapes.iter().all(|s| s.path.closed && s.layer == "H"));
    assert_eq!(d.left_out.of(LeftOut::Hatch), 0);
    let size = |k: usize| bbox(std::slice::from_ref(&d.shapes[k].path)).unwrap();
    // The bowed side is half a circle above the square.
    let (lo, hi) = size(0);
    assert!(near(lo[1], 0.0) && (hi[1] - 15.0).abs() < 0.01, "{lo:?} {hi:?}");
    // The clockwise arc bows inwards: nothing goes left of 2.
    let (lo, hi) = size(1);
    assert!(near(lo[0], 2.0) && near(hi[0], 5.0) && near(lo[1], 2.0) && near(hi[1], 4.0), "{lo:?} {hi:?}");
    let (lo, hi) = size(2);
    assert!(near(lo[0], 18.0) && near(hi[0], 22.0), "{lo:?} {hi:?}");
}

/// A dimension brings its block's line and words on its own layer; one whose block is gone is
/// left out.
#[test]
fn a_dimension_gives_the_lines_and_words_of_its_block() {
    let block = pairs("0|BLOCK|8|0|2|*D1|10|0|20|0|0|LINE|8|0|10|0|20|0|11|30|21|0|0|MTEXT|8|0|10|15|20|2|40|2.5|71|8|1|30|0|ENDBLK");
    let entities = pairs("0|DIMENSION|8|DIMS|2|*D1|10|30|20|0|0|DIMENSION|8|DIMS|2|*D9");
    let d = read(dxf(&block, &entities).as_bytes(), true).unwrap();
    assert_eq!(d.shapes.len(), 1);
    assert_eq!(d.shapes[0].layer, "DIMS");
    assert_eq!(d.texts.len(), 1);
    let text = &d.texts[0];
    assert_eq!((text.words.as_str(), text.layer.as_str(), text.align), ("30", "DIMS", TextAlign::Centre));
    assert!(near(text.at[0], 15.0) && near(text.at[1], 2.0) && near(text.height, 2.5), "{text:?}");
    assert_eq!(d.left_out.of(LeftOut::Dimension), 1);
}

/// A text set by its middle and turned, and a paragraph of two lines inside a block that is
/// doubled and turned a quarter.
#[test]
fn texts_and_paragraphs_come_in_where_they_are_written() {
    let block = pairs("0|BLOCK|8|0|2|TAG|10|0|20|0|0|MTEXT|8|0|10|1|20|0|40|1|71|1|3|{\\fArial;A|1|}\\PB|0|ENDBLK");
    let entities = pairs("0|TEXT|8|T|1|Hi %%d|10|0|20|0|11|10|21|5|40|2|50|90|72|1|73|0|0|INSERT|8|INS|2|TAG|10|100|20|0|41|2|42|2|50|90|0|TEXT|8|T|10|0|20|0|40|0|1|no height");
    let d = read(dxf(&block, &entities).as_bytes(), true).unwrap();
    assert_eq!(d.texts.len(), 2);
    let (line, paragraph) = (&d.texts[0], &d.texts[1]);
    assert_eq!((line.words.as_str(), line.align, line.layer.as_str()), ("Hi °", TextAlign::Centre, "T"));
    assert!(near(line.at[0], 10.0) && near(line.at[1], 5.0) && near(line.angle, 90.0) && near(line.height, 2.0), "{line:?}");
    assert_eq!((paragraph.words.as_str(), paragraph.layer.as_str()), ("A\nB", "INS"));
    // Its first baseline a capital below its top: (1, -1), doubled, turned and moved.
    assert!(near(paragraph.at[0], 102.0) && near(paragraph.at[1], 2.0), "{paragraph:?}");
    assert!(near(paragraph.angle, 90.0) && near(paragraph.height, 2.0), "{paragraph:?}");
    assert_eq!(d.left_out.of(LeftOut::Text), 1);
}
