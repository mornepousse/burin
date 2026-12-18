//! Small hostile streams: each is read quickly, in little memory, without a crash.

use crate::import::crv3d::groups::{group_members, group_tree, SavedGroup, SavedItem};
use crate::import::crv3d::layers::UsedLayers;
use crate::import::crv3d::objects::find_objects;
use crate::import::crv3d::saved_toolpath::read_toolpaths;
use crate::import::crv3d::sheet::{Drawn, Sheet};
use std::time::Instant;

/// An object's head, as in the groups' tests: a group of `count` when the next is an object.
fn object(mark: u32, count: Option<u32>, next_is_object: bool) -> Vec<u8> {
    let mut m = [0xEE; 16];
    m[..4].copy_from_slice(&mark.to_le_bytes());
    let mut r = vec![0x34, 0x80];
    r.extend_from_slice(&7u32.to_le_bytes());
    r.extend_from_slice(&m);
    r.extend_from_slice(&[1; 16]);
    r.extend_from_slice(&[0; 8]);
    r.extend_from_slice(&[0x82, 0, 0, 0, 0x2A, 0, 0, 0, 9, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
    r.extend_from_slice(&[0; 16]);
    r.extend_from_slice(&[0; 4]);
    r.extend_from_slice(&1u32.to_le_bytes());
    r.extend_from_slice(&count.unwrap_or(0).to_le_bytes());
    if !next_is_object {
        r.extend_from_slice(&[0, 0]);
    }
    r
}

/// The smallest group of stored moves: its size, the first record (at home), then one move home.
fn bare_group() -> Vec<u8> {
    let mut g = 32u32.to_le_bytes().to_vec();
    g.extend_from_slice(&9u32.to_le_bytes());
    g.extend((0..6).flat_map(|_| 20.0f32.to_le_bytes()));
    g.extend_from_slice(&0x20u32.to_le_bytes());
    g.extend_from_slice(&10u32.to_le_bytes());
    g.extend((0..6).flat_map(|_| 20.0f32.to_le_bytes()));
    g
}

fn depth(item: &SavedItem) -> usize {
    match item {
        SavedItem::Shape(_) => 0,
        SavedItem::Group(g) => 1 + g.items.iter().map(depth).max().unwrap_or(0),
    }
}

#[test]
fn groups_inside_groups_without_end_stay_quick_small_and_shallow() {
    // Each group holds the next group and a shape: every group's list of shapes is as long as
    // what follows it, and the groups go thousands deep.
    let n = 3_000u32;
    let mut d = Vec::new();
    for k in 0..n {
        d.extend(object(k, Some(2), true));
    }
    for k in 0..n {
        d.extend(object(n + k, None, false));
    }
    let objects = find_objects(&d, &[[1; 16]]);
    assert_eq!(objects.len(), 2 * n as usize);
    let started = Instant::now();
    let members = group_members(&objects).0;
    let listed: usize = members.values().map(Vec::len).sum();
    assert!(listed <= crate::import::crv3d::groups::LISTED_SHAPE_BUDGET, "{listed}");
    let tree = group_tree(&objects, &|_| None).0;
    let deepest = tree.iter().map(|g| depth(&SavedItem::Group(g.clone()))).max().unwrap_or(0);
    assert!(deepest <= crate::import::crv3d::groups::DEEPEST + 1, "{deepest}");
    assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
}

#[test]
fn groups_saying_they_hold_a_million_shapes_stay_quick() {
    let n = 200u32;
    let mut d = Vec::new();
    for k in 0..n {
        d.extend(object(k, Some(999_999), true));
    }
    d.extend(object(n, None, false));
    let objects = find_objects(&d, &[[1; 16]]);
    let started = Instant::now();
    let members = group_members(&objects).0;
    assert_eq!(members.len(), n as usize);
    let _: Vec<SavedGroup> = group_tree(&objects, &|_| None).0;
    assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
}

#[test]
fn many_layers_are_looked_up_without_a_scan_each_time() {
    // Every 48 bytes a head of kind 7 whose layer is no layer: each was compared with every layer.
    let mut d = vec![0u8; 1_000_000];
    for at in (0..d.len() - 48).step_by(48) {
        d[at] = 7;
    }
    let layers: Vec<[u8; 16]> = (0..100_000u32)
        .map(|k| {
            let mut m = [0x33; 16];
            m[..4].copy_from_slice(&k.to_le_bytes());
            m
        })
        .collect();
    let started = Instant::now();
    assert!(find_objects(&d, &layers).is_empty());
    assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
}

#[test]
fn many_wanted_marks_are_found_in_one_pass() {
    // Twenty thousand shapes named by a group, none with an outline: each was looked for along
    // the whole stream.
    let n = 20_000u32;
    let mark = |k: u32| {
        let mut m = [0xEE; 16];
        m[..4].copy_from_slice(&k.to_le_bytes());
        m
    };
    let mut d = Vec::new();
    for k in 0..n {
        d.extend_from_slice(&mark(k));
        d.extend_from_slice(&[0; 28]);
    }
    let sheet = Sheet::new(&d, &[], &[]);
    let mut drawn = Drawn::default();
    let mut used = UsedLayers { layers: Vec::new(), map: vec![usize::MAX] };
    let started = Instant::now();
    sheet.named_shapes((0..n).map(mark).collect(), &mut drawn, &mut used);
    assert!(drawn.shapes.is_empty());
    assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
}

#[test]
fn a_project_whose_groups_go_past_the_limits_says_so() {
    use crate::import::crv3d::samples::{compound, layer, material};
    let n = 3_000u32;
    let mut d = layer(&[1; 16], "Cut", [0, 0, 0]);
    for k in 0..n {
        d.extend(object(k, Some(2), true));
    }
    for k in 0..n {
        d.extend(object(n + k, None, false));
    }
    let p = crate::import::crv3d::read(&compound(&material([0.0; 3], [100.0, 100.0, 10.0], 0), &d)).unwrap();
    assert!(p.cut_short, "what was left out is said");
}

#[test]
fn many_toolpaths_find_their_settings_without_a_scan_each_time() {
    // A hundred thousand toolpaths, each its settings' head, its shape and a group of moves: every
    // group looked through all the heads and all the groups before it.
    let n = 100_000;
    let mut d = Vec::new();
    for k in 0..n as u32 {
        d.extend(super::text_bytes("ToolpathType"));
        d.extend_from_slice(&[2, 0, 0, 0, 0, 1, 0, 0, 0]);
        d.extend_from_slice(&k.to_le_bytes());
        d.extend_from_slice(&[0xEE; 12]);
        d.extend(bare_group());
    }
    let started = Instant::now();
    let list = read_toolpaths(&d);
    assert_eq!(list.len(), n);
    assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
}

#[test]
fn a_group_whose_shapes_seem_to_start_before_the_one_before_it_is_read_without_a_crash() {
    // A list of shapes at the very start whose count reaches the second group's size: that group
    // then seemed to start before the settings of the first, and reading them went backwards.
    let mut d = vec![2, 0, 0, 0, 0];
    d.extend_from_slice(&7u32.to_le_bytes());
    d.resize(16, 0);
    d.extend(super::text_bytes("ToolpathType"));
    d.resize(48, 0);
    d.extend(bare_group());
    d.resize(121, 0);
    assert_eq!((d.len() - 9) / 16, 7);
    d.extend(bare_group());
    d.extend_from_slice(&[0; 40]);
    let list = read_toolpaths(&d);
    assert_eq!(list.len(), 1, "the second group carries on the first");
    assert!(list[0].sources.is_empty());
}
