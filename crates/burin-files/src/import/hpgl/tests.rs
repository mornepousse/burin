//! Tests of the plotter file reader.

use super::*;
use crate::import::LeftOut;
use burin_geometry::geom::Path;

fn paths(file: &str) -> Vec<Path> {
    read(file.as_bytes(), 25.4).unwrap().paths
}

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
}

#[test]
fn a_square_drawn_with_the_pen_down_comes_in_closed_and_in_millimetres() {
    let p = paths("IN;SP1;PU0,0;PD400,0,400,400,0,400,0,0;PU;SP0;");
    assert_eq!(p.len(), 1);
    assert!(p[0].closed);
    assert_eq!(p[0].pts.len(), 4);
    assert!(near(p[0].pts[2], [10.0, 10.0]), "{:?}", p[0].pts);
}

#[test]
fn any_separator_will_do_and_small_letters_too() {
    let p = paths("in sp1\npu 0 0\npd 400 0\n400 400;\r\npu\n");
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].pts.len(), 3);
    assert!(!p[0].closed);
    // Numbers told apart by their signs alone.
    let p = paths("IN;PU0,0;PR;PD400-400+0-400;");
    assert!(near(p[0].pts[2], [10.0, -20.0]), "{:?}", p[0].pts);
}

#[test]
fn a_lifted_pen_makes_separate_open_lines() {
    let p = paths("IN;PA;PU0,0;PD400,0;PU800,0;PD1200,0,1200,400;PU;");
    assert_eq!(p.len(), 2);
    assert!(p.iter().all(|p| !p.closed));
    assert!(near(p[1].pts[0], [20.0, 0.0]));
}

#[test]
fn relative_moves_add_up() {
    let p = paths("IN;PU40,40;PR;PD40,0,0,40,-40,0,0,-40;PA;PU;");
    assert!(p[0].closed);
    assert!(near(p[0].pts[0], [1.0, 1.0]) && near(p[0].pts[2], [2.0, 2.0]), "{:?}", p[0].pts);
}

#[test]
fn a_circle_goes_round_where_the_pen_is() {
    let p = paths("IN;SP1;PU2000,2000;CI400;PU;");
    assert_eq!(p.len(), 1);
    assert!(p[0].closed && p[0].pts.len() >= 128);
    assert!(p[0].pts.iter().all(|q| ((q[0] - 50.0).hypot(q[1] - 50.0) - 10.0).abs() < 1e-9));
}

#[test]
fn an_arc_turns_from_the_pen_round_its_centre() {
    // A half turn round (10, 0) mm, from (20, 0) to (0, 0), then the pen goes on.
    let p = paths("IN;PU800,0;PD;AA400,0,180;PD0,-400;PU;");
    assert_eq!(p.len(), 1);
    let pts = &p[0].pts;
    assert!(near(pts[0], [20.0, 0.0]));
    let end = pts.iter().position(|q| near(*q, [0.0, 0.0])).unwrap();
    assert!(pts[1..end].iter().all(|q| q[1] > 0.0 && ((q[0] - 10.0).hypot(q[1]) - 10.0).abs() < 1e-9));
    assert!(near(*pts.last().unwrap(), [0.0, -10.0]));
    // AR gives its centre from the pen.
    let p = paths("IN;PU800,0;PD;AR-400,0,-90;PU;");
    assert!(near(*p[0].pts.last().unwrap(), [10.0, -10.0]), "{:?}", p[0].pts.last());
}

#[test]
fn rectangles_are_closed_and_leave_the_pen_where_it_was() {
    let p = paths("IN;PU400,400;ER400,800;EA0,0;");
    assert_eq!(p.len(), 2);
    assert!(p.iter().all(|p| p.closed && p.pts.len() == 4));
    assert!(near(p[0].pts[2], [20.0, 30.0]) && near(p[1].pts[2], [0.0, 0.0]));
}

#[test]
fn pens_go_on_layers_of_their_own() {
    let d = read(b"IN;SP1;PU0,0;PD400,0;SP2;PU0,400;PD400,400;PU;", 25.4).unwrap();
    assert_eq!(d.layers, ["Pen 1", "Pen 2"]);
    let d = read(b"IN;SP3;PU0,0;PD400,0;PU0,400;PD400,400;PU;", 25.4).unwrap();
    assert!(d.layers.is_empty(), "one pen, no layers");
}

#[test]
fn the_files_own_units_are_spread_over_its_corners() {
    // 0..100 of the file's units over 0..4000 plotter units: one unit is a millimetre.
    let d = read(b"IN;IP0,0,4000,4000;SC0,100,0,100;PU10,10;PD20,10;PU;", 25.4).unwrap();
    assert!(near(d.paths[0].pts[1], [20.0, 10.0]), "{:?}", d.paths[0].pts);
    assert!(d.said.is_empty());
    // A unit's worth given straight (point factor).
    let d = read(b"IN;SC0,80,0,80,2;PU1,1;PD2,1;PU;", 25.4).unwrap();
    assert!(near(d.paths[0].pts[1], [4.0, 2.0]), "{:?}", d.paths[0].pts);
    assert_eq!(d.said.len(), 1, "the paper's size had to be guessed");
}

#[test]
fn labels_dots_and_unknown_commands_are_passed_over() {
    let d = read(b"IN;\x1b.(;\x1b.I81;;17:ZZ9;LBHELLO PD9,9\x03;PU0,0;PD;PU;QQ;PE<=_7;PU0,0;PD400,0;PU;", 25.4).unwrap();
    assert_eq!(d.paths.len(), 1);
    assert_eq!(d.left_out.of(LeftOut::Text), 1);
    assert_eq!(d.left_out.of(LeftOut::Point), 1);
    assert_eq!(d.left_out.of(LeftOut::Other), 1);
    // Another end of label.
    let d = read(b"IN;DT*;LBPD1,1*;PU0,0;PD400,0;", 25.4).unwrap();
    assert_eq!(d.paths.len(), 1);
}

#[test]
fn a_file_without_plotter_commands_is_refused() {
    assert!(read(b"", 25.4).is_err());
    assert!(read(b"\x89PNG\r\n\x1a\n12345", 25.4).is_err());
    // In inches, a plotter unit is a 1016th.
    let d = read(b"PU0,0;PD1016,0;", 1.0).unwrap();
    assert!(near(d.paths[0].pts[1], [1.0, 0.0]));
}
