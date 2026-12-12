//! Tests of the SolidCraft script: its curves, its commands, and a design SolidCraft builds.

use super::curve::{curves, Curve};
use super::*;

fn square(x: f64, y: f64, s: f64) -> Vec<P> {
    vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]]
}

#[test]
fn a_round_hole_is_a_circle_and_a_rounded_corner_an_arc() {
    let hole = burin_geometry::geom::circle([30.0, 30.0], 5.0);
    assert!(matches!(curves(&hole)[..], [Curve::Circle(c)] if (c.r - 5.0).abs() < 0.01 && (c.c[0] - 30.0).abs() < 0.01));
    // A square with one corner rounded: lines, then one arc, then lines.
    let mut l = vec![[0.0, 0.0], [100.0, 0.0], [100.0, 50.0]];
    for k in 0..=12 {
        let a = std::f64::consts::FRAC_PI_2 * k as f64 / 12.0;
        l.push([90.0 + 10.0 * a.cos(), 50.0 + 10.0 * a.sin()]);
    }
    l.push([0.0, 60.0]);
    let found = curves(&l);
    let arcs: Vec<&Curve> = found.iter().filter(|c| matches!(c, Curve::Arc(..))).collect();
    assert_eq!(arcs.len(), 1, "{found:?}");
    let Curve::Arc(a, _, b) = arcs[0] else { panic!("an arc was kept") };
    assert!((a[0] - 100.0).abs() < 1e-9 && (a[1] - 50.0).abs() < 1e-9 && (b[0] - 90.0).abs() < 1e-9 && (b[1] - 60.0).abs() < 1e-9);
    // The straight sides are one line each, not many little ones.
    let points: usize = found.iter().map(|c| if let Curve::Lines(p) = c { p.len() } else { 0 }).sum();
    assert!(points <= 6, "{found:?}");
}

#[test]
fn a_part_is_its_outline_extruded_less_its_pockets_cut_to_their_depth() {
    let part = Part {
        name: "Plate".into(),
        outline: vec![vec![square(0.0, 0.0, 100.0)]],
        removals: vec![
            Removal { region: vec![burin_geometry::geom::circle([20.0, 20.0], 4.0)], depth: 18.0 },
            Removal { region: vec![square(50.0, 50.0, 30.0)], depth: 6.0 },
        ],
    };
    let s = script(&[part], 18.0, 1.0);
    let commands: Vec<&str> = s.as_array().unwrap().iter().map(|c| c["command"].as_str().unwrap()).collect();
    assert_eq!(commands.iter().filter(|c| **c == "solid.extrude").count(), 2);
    assert_eq!(commands.iter().filter(|c| **c == "sketch.circle.center").count(), 1);
    let params: Vec<&Value> = s.as_array().unwrap().iter().filter(|c| c["command"] == "parameters.add").map(|c| &c["params"]).collect();
    assert_eq!(params[0]["expression"], "18 mm");
    assert_eq!(params[1]["name"], "depth_1");
    assert_eq!(params[1]["expression"], "6 mm");
    let cut = s.as_array().unwrap().iter().rfind(|c| c["command"] == "solid.extrude").unwrap();
    assert_eq!(cut["params"]["operation"], "cut");
    assert_eq!(cut["params"]["distance"], "depth_1");
    // The outline's profile is picked by a point in the material, not in the hole.
    let first = s.as_array().unwrap().iter().find(|c| c["command"] == "solid.extrude").unwrap();
    let q = &first["params"]["profiles"][0]["point"];
    let q = [q[0].as_f64().unwrap(), q[1].as_f64().unwrap()];
    assert!(q[0] > 0.0 && q[0] < 100.0 && q[1] > 0.0 && q[1] < 100.0 && (q[0] - 20.0).hypot(q[1] - 20.0) > 4.0);
}

/// A pocket running into the edge of a round part, and a deeper one inside it: SolidCraft
/// builds it (when it is on this computer), one closed body of the right volume. A pocket's
/// wall along the edge drawn apart from the edge was refused by its kernel.
#[test]
fn a_pocket_reaching_the_edge_of_a_round_part_is_built() {
    let disc = burin_geometry::geom::circle([0.0, 0.0], 50.0);
    let notch = vec![[20.0, -15.0], [70.0, -15.0], [70.0, 15.0], [20.0, 15.0]];
    let deep = vec![[30.0, -5.0], [40.0, -5.0], [40.0, 5.0], [30.0, 5.0]];
    let part = Part {
        name: "Disc".into(),
        outline: vec![vec![disc.clone()]],
        removals: vec![Removal { region: vec![notch.clone()], depth: 4.0 }, Removal { region: vec![deep.clone()], depth: 8.0 }],
    };
    let script = script(&[part], 12.0, 1.0);
    let Some(mut cli) = command_line() else { return };
    let folder = std::env::temp_dir().join(format!("burin-sc-edge-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let design = folder.join("disc.sc");
    write_design(&script, &design).unwrap();
    let out = cli.arg("eval").arg("--in").arg(&design).output().unwrap();
    let _ = std::fs::remove_dir_all(&folder);
    let text = String::from_utf8_lossy(&out.stdout);
    let measured: Value = serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap();
    let body = &measured["bodies"][0];
    assert_eq!(body["closed"], true);
    let area = |shapes: &Shapes| shapes.iter().map(|s| s.iter().map(|l| burin_geometry::geom::signed_area(l)).sum::<f64>()).sum::<f64>();
    let notched = area(&overlay(&[notch], std::slice::from_ref(&disc), OverlayRule::Intersect));
    let expected = area(&overlay(&[disc], &[], OverlayRule::Subject)) * 12.0 - notched * 4.0 - 100.0 * 4.0;
    let volume = body["volume_mm3"].as_f64().unwrap();
    assert!((volume - expected).abs() < 0.002 * expected, "volume {volume:.1} against {expected:.1}");
}

#[test]
fn a_point_inside_a_ring_is_in_its_material() {
    let shape = vec![square(0.0, 0.0, 10.0), square(1.0, 1.0, 8.0).into_iter().rev().collect()];
    let q = inner_point(&shape);
    assert!(q[0] > 0.0 && q[0] < 10.0 && q[1] > 0.0 && q[1] < 10.0);
    assert!(!(q[0] > 1.0 && q[0] < 9.0 && q[1] > 1.0 && q[1] < 9.0), "{q:?}");
}
