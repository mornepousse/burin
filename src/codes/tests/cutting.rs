//! Tests that codes can be cut: pocketed and V-carved, they still read.

use super::*;
use crate::cam::toolpath::{blank_op, default_tools, generate, JobSize, Machine, Op, OpKind};
use crate::model3d::relief::ToolKind;

const MACHINE: Machine = Machine::new(5.0, [0.0, 0.0, 20.0], 2.0);
const JOB: JobSize = JobSize::new(300.0, 300.0, 18.0);
const TEXT: &str = "https://example.org/A-0007";

fn cut(kind: OpKind, tool: ToolKind, diameter: f64, shapes: &CodeShapes) -> Op {
    let mut tool = default_tools().into_iter().find(|t| t.kind == tool).unwrap().in_units(true);
    (tool.dia, tool.pass_depth, tool.angle) = (diameter, 1.0, if kind == OpKind::VCarve { 60.0 } else { tool.angle });
    blank_op(kind, "code".into(), tool, 0.5, shapes.paths.clone())
}

/// A code whose squares are 2 wide.
fn code(kind: CodeKind, text: &str, look: CodeLook) -> CodeShapes {
    symbol(kind, text).shapes(&CodeLook { size: CodeSize::Module(2.0), ..look }).unwrap()
}

fn assert_like(kind: CodeKind, cut: &Picture, shapes: &CodeShapes, corners: f64) {
    let wanted = Picture::of_outlines(shapes);
    assert!(cut.differs(&wanted) < corners, "{kind:?}: {} of it is wrong", cut.differs(&wanted));
    assert_eq!(cut.squares(shapes.module), wanted.squares(shapes.module), "{kind:?}: each square is cut or left whole");
}

#[test]
fn a_pocketed_code_reads() {
    for look in [QUIET, INVERTED] {
        for raster in [false, true] {
            let shapes = code(CodeKind::Qr, TEXT, look);
            let mut op = cut(OpKind::Pocket, ToolKind::EndMill, 1.5, &shapes);
            op.raster = raster;
            let moves = generate(&op, MACHINE, &JOB, None).unwrap();
            let picture = Picture::of_cuts(&shapes, &moves, |_| 0.75);
            assert_like(CodeKind::Qr, &picture, &shapes, 0.04);
            let picture = if look.inverted { picture.inverted() } else { picture };
            assert_eq!(picture.read_qr().as_deref(), Some(TEXT));
        }
    }
}

#[test]
fn a_v_carved_code_reads() {
    for look in [QUIET, INVERTED] {
        let shapes = code(CodeKind::Qr, TEXT, look);
        let mut op = cut(OpKind::VCarve, ToolKind::VBit, 6.0, &shapes);
        op.flat_depth = 0.0;
        let moves = generate(&op, MACHINE, &JOB, None).unwrap();
        let picture = Picture::of_cuts(&shapes, &moves, |depth| depth.min(op.tool.dia) * 30f64.to_radians().tan());
        let picture = if look.inverted { picture.inverted() } else { picture };
        assert_eq!(picture.read_qr().as_deref(), Some(TEXT));
    }
}

#[test]
fn every_kind_of_code_pockets_and_v_carves() {
    for (kind, text) in [(CodeKind::DataMatrix, TEXT), (CodeKind::Code128, "A-0007"), (CodeKind::Ean13, "400638133393")] {
        for look in [QUIET, INVERTED] {
            let shapes = code(kind, text, look);
            let pocket = cut(OpKind::Pocket, ToolKind::EndMill, 1.5, &shapes);
            let moves = generate(&pocket, MACHINE, &JOB, None).unwrap();
            let wanted = Picture::of_outlines(&shapes);
            assert!(Picture::of_cuts(&shapes, &moves, |_| 0.75).differs(&wanted) < 0.04, "{kind:?}");
            let carve = cut(OpKind::VCarve, ToolKind::VBit, 6.0, &shapes);
            let moves = generate(&carve, MACHINE, &JOB, None).unwrap();
            let carved = Picture::of_cuts(&shapes, &moves, |depth| depth * 30f64.to_radians().tan());
            assert!(carved.differs(&wanted) < 0.04, "{kind:?}: {}", carved.differs(&wanted));
        }
    }
}

#[test]
fn a_tool_wider_than_the_squares_leaves_some_out() {
    let shapes = code(CodeKind::Qr, TEXT, QUIET);
    assert!(shapes.lets_through(1.5) && !shapes.lets_through(3.0));
    let moves = generate(&cut(OpKind::Pocket, ToolKind::EndMill, 3.0, &shapes), MACHINE, &JOB, None).unwrap();
    let picture = Picture::of_cuts(&shapes, &moves, |_| 1.5);
    assert_ne!(picture.squares(2.0), Picture::of_outlines(&shapes).squares(2.0));
}

/// With the widest tool that is said to go through, or nearly.
#[test]
fn dots_hexagons_and_rows_pocket() {
    for kind in [CodeKind::DotCode, CodeKind::MaxiCode, CodeKind::Pdf417] {
        for look in [QUIET, INVERTED] {
            let shapes = code(kind, "A-0007", look);
            let diameter = shapes.narrowest * 0.9;
            assert!(shapes.lets_through(diameter));
            let moves = generate(&cut(OpKind::Pocket, ToolKind::EndMill, diameter, &shapes), MACHINE, &JOB, None).unwrap();
            let wrong = Picture::of_cuts(&shapes, &moves, |_| diameter / 2.0).differs(&Picture::of_outlines(&shapes));
            assert!(wrong < 0.04, "{kind:?}: {wrong}");
        }
    }
}
