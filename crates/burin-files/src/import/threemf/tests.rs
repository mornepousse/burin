//! Tests of the 3MF reader.

use super::*;

/// An archive of some files, packed or not.
fn archive(files: &[(&str, &str)], packed: bool) -> Vec<u8> {
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for (name, text) in files {
        let data = if packed { miniz_oxide::deflate::compress_to_vec(text.as_bytes(), 6) } else { text.as_bytes().to_vec() };
        // What both heads say: version, flags, packing, time, date, checksum, lengths, the name's length, no extra.
        let mut said = vec![20, 0, 0, 0, if packed { 8 } else { 0 }, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        said.extend((data.len() as u32).to_le_bytes());
        said.extend((text.len() as u32).to_le_bytes());
        said.extend((name.len() as u16).to_le_bytes());
        said.extend([0, 0]);
        list.extend([b"PK\x01\x02\x14\x00", &said[..], &[0; 10]].concat());
        list.extend((out.len() as u32).to_le_bytes());
        list.extend(name.as_bytes());
        out.extend([b"PK\x03\x04", &said[..], name.as_bytes(), &data].concat());
    }
    let start = out.len() as u32;
    let count = files.len() as u16;
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0, 0]);
    out
}

const RELS: &str = r#"<Relationships><Relationship Target="/3D/main.model" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#;
const TRIANGLE: &str = r#"<mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="2" z="3"/></vertices><triangles><triangle v1="0" v2="1" v3="2"/><triangle v1="0" v2="1" v3="9"/></triangles></mesh>"#;

#[test]
fn the_objects_of_the_build_plate_come_in_where_they_are() {
    let main = format!(
        r#"<model unit="inch" xmlns:p="x"><resources><object id="1">{TRIANGLE}</object>
        <object id="2"><components><component objectid="1" transform="0 1 0 -1 0 0 0 0 1 0 0 0"/><component objectid="7" p:path="/3D/other.model"/></components></object></resources>
        <build><item objectid="2" transform="1 0 0 0 1 0 0 0 1 10 0 0"/></build></model>"#
    );
    let other = format!(r#"<model unit="inch"><resources><object id="7">{TRIANGLE}</object></resources></model>"#);
    for packed in [false, true] {
        let file = archive(
            &[("[Content_Types].xml", "<a/>"), ("_rels/.rels", RELS), ("3D/main.model", &main), ("3D/other.model", &other)],
            packed,
        );
        assert!(is_archive(&file));
        let tris = read(&file).unwrap();
        assert_eq!(tris.len(), 2);
        let near = |got: [f32; 3], want: [f32; 3]| assert!(got.iter().zip(want).all(|(a, b)| (a - b * 25.4).abs() < 1e-4), "{got:?}");
        // Turned a quarter, then moved by 10 inches.
        near(tris[0][1], [10.0, 1.0, 0.0]);
        near(tris[0][2], [8.0, 0.0, 3.0]);
        near(tris[1][2], [10.0, 2.0, 3.0]);
    }
}

#[test]
fn an_object_made_of_itself_and_a_file_with_nothing_are_no_trouble() {
    let model = |inside: &str| {
        format!(r#"<model><resources><object id="1">{inside}</object></resources><build><item objectid="1"/></build></model>"#)
    };
    let itself = model(r#"<components><component objectid="1"/><component objectid="1"/></components>"#);
    for text in [itself, model(""), "not xml".into()] {
        assert!(read(&archive(&[("3D/main.model", &text)], false)).is_err());
    }
    assert!(read(b"PK\x03\x04").is_err());
}
