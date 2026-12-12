//! Damaged files: they open or say why not, and leave the job alone.

use super::*;

#[test]
fn a_project_that_cant_be_read_leaves_the_current_job_alone() {
    let dir = std::env::temp_dir().join(format!("burin-crv3d-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("broken.crv3d");
    std::fs::write(&file, b"not really a project").unwrap();
    let (mut h, _) = job_with_shape(Prim::Circle { c: [3.0, 3.0], r: 1.0 });
    let e = h.state_mut().open_path(file).unwrap_err();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(e.contains("not a project file"), "{e}");
    assert_eq!(h.state().work.doc.vectors.len(), 1);
}

/// The program's own readers, given damaged files (the others are in tests/damaged.rs).
#[test]
fn damaged_reliefs_clipart_and_variables_are_turned_down() {
    let app = std::cell::RefCell::new(App::for_tests());
    let mut solid = vec![0u8; 80];
    solid.extend(2u32.to_le_bytes());
    for z in [0.0f32, 3.0] {
        solid.extend([0u8; 12]);
        for v in [0.0, 0.0, z, 10.0, 0.0, z, 0.0, 10.0, 1.0f32] {
            solid.extend(v.to_le_bytes());
        }
        solid.extend([0u8; 2]);
    }
    let words = b"solid a\nfacet normal 0 0 1\nouter loop\nvertex 0 0 1\nvertex 10 0 2\nvertex 0 10 3\nendloop\nendfacet\nendsolid a\n";
    for (name, file, text) in [("STL", &solid[..], false), ("STL in words", &words[..], true)] {
        app.borrow_mut().open_model_bytes("a.stl".into(), file).unwrap();
        survives(name, file, text, |b| {
            let _ = app.borrow_mut().open_model_bytes("a.stl".into(), b);
        });
    }
    let shape = crate::model3d::relief::Component {
        name: "Dome".into(),
        paths: vec![crate::geom::Path::closed(crate::geom::circle([5.0, 5.0], 2.0))],
        profile: crate::model3d::relief::Profile::Round,
        height: 2.0,
        base: 0.0,
        combine: crate::model3d::relief::Combine::Add,
        visible: true,
        surface: None,
        whole: false,
        ..Default::default()
    };
    let clip = crate::ui::model::modeltools::clip3d_text(&[shape]);
    assert!(crate::ui::model::modeltools::read_clip3d(&clip).is_ok());
    survives("3D clipart", clip.as_bytes(), true, |b| {
        let _ = crate::ui::model::modeltools::read_clip3d(&as_text(b));
    });
    survives("variables", b"[DocumentVariables]\nVersion=1\n[Variables]\nWidth=12.5\nHeight=3\n", true, |b| {
        let _ = crate::project::read_docvars(&as_text(b), &mut Vec::new());
    });
}

/// A project damaged one way or another opens, or says why not; and what opens can be drawn.
#[test]
fn damaged_projects_open_or_say_why_not() {
    let dir = std::env::temp_dir().join(format!("burin-damaged-projects-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let whole = include_bytes!("../../../../testdata/project-0.15.1.burin");
    let h = std::cell::RefCell::new(harness());
    survives_some(20, "project", whole, true, |b| {
        let file = dir.join("damaged.burin");
        std::fs::write(&file, b).unwrap();
        let mut h = h.borrow_mut();
        if h.state_mut().open_path(file).is_ok() {
            h.state_mut().drawing.view2d.camera.auto_fit = true;
            h.step();
        }
    });
    std::fs::remove_dir_all(&dir).unwrap();
}
