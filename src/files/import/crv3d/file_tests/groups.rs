//! Tests of reading groups of shapes.

use crate::files::import::crv3d::groups::{group_members, group_tree, SavedGroup, SavedItem};
use crate::files::import::crv3d::objects::find_objects;

fn object(version: u32, mark: u8, layer: u8, count: Option<u32>, next_is_object: bool) -> Vec<u8> {
    let mut r = vec![0x34, 0x80];
    r.extend_from_slice(&version.to_le_bytes());
    r.extend_from_slice(&[mark; 16]);
    r.extend_from_slice(&[layer; 16]);
    r.extend_from_slice(&[0; 8]);
    r.extend_from_slice(&[0x82, 0, 0, 0, 0x2A, 0, 0, 0, 9, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
    r.extend_from_slice(&[0; 16]);
    if version == 8 {
        r.extend_from_slice(&16u32.to_le_bytes());
        r.extend_from_slice(b"Vectric__Version");
        r.extend_from_slice(&[1, 0, 0, 0, 36, 0, 0, 0]);
        r.extend_from_slice(&[b'a'; 36]);
    } else {
        r.extend_from_slice(&[0; 4]);
    }
    // What kind it is, then how many it holds; a plain shape has its outline here instead.
    r.extend_from_slice(&1u32.to_le_bytes());
    r.extend_from_slice(&count.unwrap_or(0).to_le_bytes());
    if !next_is_object {
        r.extend_from_slice(&[0, 0]);
    }
    r
}

#[test]
fn a_group_counts_as_the_shapes_inside_it_in_old_and_new_records() {
    for version in [7, 8] {
        let mut d = Vec::new();
        d.extend(object(version, 0xA0, 1, Some(2), true));
        d.extend(object(version, 0xB0, 1, None, false));
        d.extend(object(version, 0xB1, 1, None, false));
        d.extend(object(version, 0xB2, 1, None, false));
        let objects = find_objects(&d, &[[1; 16]]);
        let kinds: Vec<_> = objects.iter().map(|o| (o.mark[0], o.children)).collect();
        assert_eq!(kinds, [(0xA0, Some(2)), (0xB0, None), (0xB1, None), (0xB2, None)], "version {version}");
        let members = group_members(&objects);
        assert_eq!(members[&[0xA0; 16]], [[0xB0; 16], [0xB1; 16]], "the third is outside it");
        // Another layer's mark is not a layer of this drawing, so nothing here is an object.
        assert!(find_objects(&d, &[[2; 16]]).is_empty());
    }
}

#[test]
fn the_groups_on_the_sheet_are_read_with_what_is_inside_them() {
    let mut d = Vec::new();
    d.extend(object(7, 0xB9, 1, None, false));
    d.extend(object(7, 0xA0, 1, Some(2), true));
    d.extend(object(7, 0xA1, 1, Some(2), true));
    d.extend(object(7, 0xB0, 1, None, false));
    d.extend(object(7, 0xB1, 1, None, false));
    d.extend(object(7, 0xB2, 1, None, false));
    d.extend(object(7, 0xB3, 1, None, false));
    let objects = find_objects(&d, &[[1; 16]]);
    let tree = group_tree(&objects, &|m| (*m == [1; 16]).then_some(4));
    let shape = |n: u8| SavedItem::Shape([n; 16]);
    let inner = SavedGroup { layer: Some(4), items: vec![shape(0xB0), shape(0xB1)] };
    assert_eq!(
        tree,
        [SavedGroup { layer: Some(4), items: vec![SavedItem::Group(inner), shape(0xB2)] }],
        "the shapes either side are outside it"
    );
}

#[test]
fn a_group_inside_a_group_gives_all_its_shapes() {
    let mut d = Vec::new();
    d.extend(object(7, 0xA0, 1, Some(2), true));
    d.extend(object(7, 0xA1, 1, Some(2), true));
    d.extend(object(7, 0xB0, 1, None, false));
    d.extend(object(7, 0xB1, 1, None, false));
    d.extend(object(7, 0xB2, 1, None, false));
    let members = group_members(&find_objects(&d, &[[1; 16]]));
    assert_eq!(members[&[0xA0; 16]], [[0xB0; 16], [0xB1; 16], [0xB2; 16]]);
    assert_eq!(members[&[0xA1; 16]], [[0xB0; 16], [0xB1; 16]]);
}
