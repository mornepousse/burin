//! Tests of the laser project reader, on invented projects.

use super::*;
use crate::import::LeftOut;
use burin_geometry::fonts::TextAlign;
use burin_geometry::geom::bbox;

/// A project of two cut layers: a rectangle moved, a group turned holding an ellipse, a path of
/// a line and a curve, a copy of that path, a text, a picture.
const PROJECT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<LightBurnProject FormatVersion="1">
  <CutSetting type="Cut"><index Value="0"/><name Value="Outline"/></CutSetting>
  <CutSetting type="Scan"><index Value="3"/><name Value=""/></CutSetting>
  <Shape Type="Rect" CutIndex="0" W="20" H="10" Cr="0"><XForm>1 0 0 1 50 40</XForm></Shape>
  <Shape Type="Group">
    <XForm>0 1 -1 0 100 0</XForm>
    <Children>
      <Shape Type="Ellipse" CutIndex="3" Rx="5" Ry="2"><XForm>1 0 0 1 10 0</XForm></Shape>
    </Children>
  </Shape>
  <Shape Type="Path" CutIndex="0" VertID="7" PrimID="7">
    <XForm>1 0 0 1 0 0</XForm>
    <VertList>V0 0c0x1c1x1V10 0c0x10c0y5c1x1V20 0c0x1c1x20c1y5</VertList>
    <PrimList>L0 1B1 2</PrimList>
  </Shape>
  <Shape Type="Path" CutIndex="0" VertID="7" PrimID="7"><XForm>1 0 0 1 0 100</XForm></Shape>
  <Shape Type="Text" CutIndex="3" Str="Hello" H="8" Ah="1"><XForm>1 0 0 1 30 60</XForm></Shape>
  <Shape Type="Bitmap" CutIndex="0" W="5" H="5"><XForm>1 0 0 1 0 0</XForm></Shape>
</LightBurnProject>"#;

#[test]
fn shapes_come_in_placed_on_their_cut_layers() {
    let read = read(PROJECT.as_bytes(), 25.4).unwrap();
    assert_eq!(read.paths.len(), 4);
    assert_eq!(read.layers, ["Outline", "Layer 3", "Outline", "Outline"]);
    // The rectangle about its middle.
    let (lo, hi) = bbox(&read.paths[0..1]).unwrap();
    assert!((lo[0] - 40.0).abs() < 1e-9 && (hi[1] - 45.0).abs() < 1e-9, "{lo:?} {hi:?}");
    // The ellipse moved 10 along x, then turned a quarter and moved by the group: 4 wide, 10 tall.
    let (lo, hi) = bbox(&read.paths[1..2]).unwrap();
    assert!((lo[0] - 98.0).abs() < 1e-6 && (hi[0] - 102.0).abs() < 1e-6 && (hi[1] - 15.0).abs() < 1e-6, "{lo:?} {hi:?}");
    // The path's curve rises to about 3.75 between its handles; the copy is 100 higher.
    let (lo, hi) = bbox(&read.paths[2..3]).unwrap();
    assert!(lo[1].abs() < 1e-9 && (hi[1] - 3.75).abs() < 0.01 && (hi[0] - 20.0).abs() < 1e-9, "{lo:?} {hi:?}");
    assert!(!read.paths[2].closed);
    let (lo_copy, _) = bbox(&read.paths[3..4]).unwrap();
    assert!((lo_copy[1] - 100.0).abs() < 1e-9);
    assert_eq!(read.texts.len(), 1);
    let text = &read.texts[0];
    assert_eq!((text.words.as_str(), text.layer.as_str(), text.align), ("Hello", "Layer 3", TextAlign::Centre));
    assert!((text.at[0] - 30.0).abs() < 1e-9 && (text.height - 8.0).abs() < 1e-9);
    assert_eq!(read.left_out.of(LeftOut::Picture), 1);
}

#[test]
fn a_project_in_inches_and_the_older_way_of_writing_paths() {
    let older = r#"<LightBurnProject>
  <Shape Type="Path" CutIndex="1">
    <XForm>1 0 0 1 0 0</XForm>
    <V vx="0" vy="0"/><V vx="25.4" vy="0"/><V vx="25.4" vy="25.4"/>
    <P T="L" p0="0" p1="1"/><P T="L" p0="1" p1="2"/><P T="L" p0="2" p1="0"/>
  </Shape>
  <Shape Type="Path" CutIndex="1"><VertList>V0 0V5 0V5 5V0 5</VertList><PrimList>LineClosed</PrimList></Shape>
</LightBurnProject>"#;
    let read = read(older.as_bytes(), 1.0).unwrap();
    assert_eq!(read.paths.len(), 2);
    assert!(read.layers.is_empty(), "one cut layer only");
    assert!(read.paths[0].closed && read.paths[0].pts.len() == 3);
    let (_, hi) = bbox(&read.paths[0..1]).unwrap();
    assert!((hi[0] - 1.0).abs() < 1e-9, "25.4 mm is an inch: {hi:?}");
    assert!(read.paths[1].closed && read.paths[1].pts.len() == 4);
}

#[test]
fn what_is_not_a_laser_project_is_refused() {
    assert!(read(b"<svg/>", 25.4).is_err());
    assert!(read(b"not xml at all", 25.4).is_err());
}

#[test]
fn a_path_of_endless_curve_pieces_stops_at_the_point_limit() {
    // Each 4-byte curve piece over 20 m is followed in 500 steps.
    let pieces = "B0 1".repeat(5_000);
    let project = format!(
        r#"<LightBurnProject><Shape Type="Path" CutIndex="0"><VertList>V0 0V20000 0</VertList><PrimList>{pieces}</PrimList></Shape></LightBurnProject>"#
    );
    let read = read(project.as_bytes(), 25.4).unwrap();
    let points: usize = read.paths.iter().map(|p| p.pts.len()).sum();
    assert!(points <= crate::import::budget::POINTS_ONLY_ALLOWANCE, "{points}");
    assert!(read.left_out.of(LeftOut::TooBig) > 0, "{:?}", read.left_out);
}

#[test]
fn copies_of_a_long_list_of_pieces_stop_at_the_copy_limit() {
    // One path holding a long list of pieces that draw nothing, then many 50-byte copies of it.
    let pieces = "L5 6".repeat(5_000);
    let copies = r#"<Shape Type="Path" CutIndex="0" VertID="1" PrimID="1"/>"#.repeat(500);
    let project = format!(
        r#"<LightBurnProject><Shape Type="Path" CutIndex="0" VertID="1" PrimID="1"><VertList>V0 0V1 0</VertList><PrimList>{pieces}</PrimList></Shape>{copies}</LightBurnProject>"#
    );
    let read = read(project.as_bytes(), 25.4).unwrap();
    assert!(read.left_out.of(LeftOut::TooBig) > 0, "{:?}", read.left_out);
}
