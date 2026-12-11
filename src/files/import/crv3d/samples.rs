//! Invented project files, built in memory, for tests here and in the program.

use crate::geometry::geom::P;

/// What a compound file writes where there is nothing to point at: no sector, no neighbour (a table entry).
const NONE: u32 = 0xFFFF_FFFF;

fn dir_entry(name: &str, kind: u8, left: u32, right: u32, child: u32, start: u32, size: u32) -> Vec<u8> {
    let mut e = vec![0u8; 128];
    let units: Vec<u16> = name.encode_utf16().collect();
    for (i, u) in units.iter().enumerate() {
        e[i * 2..i * 2 + 2].copy_from_slice(&u.to_le_bytes());
    }
    e[64..66].copy_from_slice(&((units.len() as u16 + 1) * 2).to_le_bytes());
    e[66] = kind;
    e[68..72].copy_from_slice(&left.to_le_bytes());
    e[72..76].copy_from_slice(&right.to_le_bytes());
    e[76..80].copy_from_slice(&child.to_le_bytes());
    e[116..120].copy_from_slice(&start.to_le_bytes());
    e[120..124].copy_from_slice(&size.to_le_bytes());
    e
}

/// A compound file with its streams in two folders, written the plain way: no small-stream area.
fn compound_with(material: &[u8], vectors: &[u8], toolpaths: &[u8]) -> Vec<u8> {
    let sectors = |n: usize| n.div_ceil(512).max(1);
    let (dir, mat, vec_, tps) = (2usize, sectors(material.len()), sectors(vectors.len()), sectors(toolpaths.len()));
    let fat_sectors = 1 + (dir + mat + vec_ + tps) / 128;
    let (dir_at, mat_at) = (fat_sectors, fat_sectors + dir);
    let vec_at = mat_at + mat;
    let tp_at = vec_at + vec_;
    let mut fat = vec![0xFFFF_FFFDu32; fat_sectors];
    for (start, n) in [(dir_at, dir), (mat_at, mat), (vec_at, vec_), (tp_at, tps)] {
        for k in 0..n {
            fat.push(if k + 1 == n { 0xFFFF_FFFE } else { (start + k + 1) as u32 });
        }
    }
    fat.resize(fat_sectors * 128, 0xFFFF_FFFF);
    let mut h = vec![0u8; 512];
    h[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    h[30..32].copy_from_slice(&9u16.to_le_bytes());
    h[32..34].copy_from_slice(&6u16.to_le_bytes());
    h[44..48].copy_from_slice(&(fat_sectors as u32).to_le_bytes());
    h[48..52].copy_from_slice(&(dir_at as u32).to_le_bytes());
    h[60..64].copy_from_slice(&0xFFFF_FFFEu32.to_le_bytes());
    h[68..72].copy_from_slice(&0xFFFF_FFFEu32.to_le_bytes());
    for i in 0..109 {
        let v = if i < fat_sectors { i as u32 } else { NONE };
        h[76 + i * 4..80 + i * 4].copy_from_slice(&v.to_le_bytes());
    }
    let mut out = h;
    for v in &fat {
        out.extend_from_slice(&v.to_le_bytes());
    }
    let mut directory = Vec::new();
    directory.extend(dir_entry("Root Entry", 5, NONE, NONE, 1, 0xFFFF_FFFE, 0));
    directory.extend(dir_entry("VectorData", 1, 4, NONE, 2, 0, 0));
    directory.extend(dir_entry("MaterialSize", 2, 3, NONE, NONE, mat_at as u32, material.len() as u32));
    directory.extend(dir_entry("2dDataV2", 2, NONE, NONE, NONE, vec_at as u32, vectors.len() as u32));
    directory.extend(dir_entry("Toolpaths", 1, NONE, NONE, 5, 0, 0));
    directory.extend(dir_entry("ToolpathData", 2, NONE, NONE, NONE, tp_at as u32, toolpaths.len() as u32));
    directory.resize(dir * 512, 0);
    out.extend(directory);
    for s in [material, vectors, toolpaths] {
        let mut b = s.to_vec();
        b.resize(sectors(s.len()) * 512, 0);
        out.extend(b);
    }
    out
}

pub(super) fn compound(material: &[u8], vectors: &[u8]) -> Vec<u8> {
    compound_with(material, vectors, &[])
}

pub fn sample_with_toolpath(material: &[u8]) -> Vec<u8> {
    compound_with(material, &sample(), &toolpath_stream(&SHAPE_MARK))
}

pub fn material(min: [f64; 3], max: [f64; 3], datum: u32) -> Vec<u8> {
    let mut m = vec![8, 0, 0, 0, 1, 1];
    for v in min.iter().chain(&max) {
        m.extend_from_slice(&v.to_le_bytes());
    }
    m.extend_from_slice(&datum.to_le_bytes());
    m
}

pub(super) fn line(a: P, b: P) -> Vec<u8> {
    let mut s = vec![0u8];
    s.extend_from_slice(&2u32.to_le_bytes());
    s.extend_from_slice(&1u32.to_le_bytes());
    for v in [a[0], a[1], 0.0, b[0], b[1], 0.0] {
        s.extend_from_slice(&f64::to_le_bytes(v));
    }
    s.extend_from_slice(&1u32.to_le_bytes());
    s
}

pub(super) fn arc(a: P, b: P, bulge: f64) -> Vec<u8> {
    let mut s = line(a, b);
    s[0] = 1;
    s[5..9].copy_from_slice(&0u32.to_le_bytes());
    s.extend_from_slice(&bulge.to_le_bytes());
    s
}

fn bezier(a: P, c1: P, c2: P, b: P) -> Vec<u8> {
    let mut s = line(a, b);
    s[0] = 2;
    for v in [c1[0], c1[1], c2[0], c2[1]] {
        s.extend_from_slice(&v.to_le_bytes());
    }
    s
}

/// A shape as the newer files keep it, with `mark` saying which layer it is on.
pub(super) fn shape(mark: &[u8; 16], spans: &[Vec<u8>]) -> Vec<u8> {
    let mut r = vec![0u8; 4];
    r.extend_from_slice(&SHAPE_MARK);
    r.extend_from_slice(mark);
    r.extend_from_slice(&[0u8; 30]);
    r.extend_from_slice(&16u32.to_le_bytes());
    r.extend_from_slice(b"Vectric__Version");
    r.extend_from_slice(&1u32.to_le_bytes());
    r.extend_from_slice(&36u32.to_le_bytes());
    r.extend_from_slice(&[b'a'; 36]);
    r.extend_from_slice(&2u32.to_le_bytes());
    r.extend_from_slice(&0x8007u16.to_le_bytes());
    r.extend_from_slice(&7u32.to_le_bytes());
    r.extend_from_slice(&0u32.to_le_bytes());
    r.extend_from_slice(&0.001f64.to_le_bytes());
    r.push(0);
    r.extend_from_slice(&0f64.to_le_bytes());
    r.push(0);
    r.extend_from_slice(&(spans.len() as u32).to_le_bytes());
    for s in spans {
        r.extend_from_slice(s);
    }
    r.extend_from_slice(&[0x11; 16]);
    r
}

pub(super) fn layer(mark: &[u8; 16], name: &str, color: [u8; 3]) -> Vec<u8> {
    let mut r = 4u32.to_le_bytes().to_vec();
    r.extend_from_slice(mark);
    r.extend_from_slice(&[0xFF, 0xFE, 0xFF, name.encode_utf16().count() as u8]);
    for u in name.encode_utf16() {
        r.extend_from_slice(&u.to_le_bytes());
    }
    r.extend_from_slice(&color);
    r.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 0, 0, 0]);
    r
}

/// The mark of the first shape in `sample`, for a toolpath to refer to.
const SHAPE_MARK: [u8; 16] = [0x5A; 16];

pub fn sample() -> Vec<u8> {
    let (red, blue) = ([7u8; 16], [9u8; 16]);
    let mut v = 1u32.to_le_bytes().to_vec();
    v.extend(layer(&[3u8; 16], "Pr\u{e9}visualisation", [0, 0, 0]));
    // A toolpath preview: same outline format, but not a shape to import.
    let mut preview = 2u32.to_le_bytes().to_vec();
    preview.extend_from_slice(&0x8007u16.to_le_bytes());
    preview.extend(shape(&red, &[line([0.0, 0.0], [1.0, 1.0])])[80 + 44 + 16..].to_vec());
    v.extend(preview);
    v.extend(layer(&red, "per\u{e7}age", [255, 0, 0]));
    // A rectangle, 100 by 50, and a circle of four arcs around (50, -25), radius 10.
    v.extend(shape(
        &red,
        &[
            line([10.0, -10.0], [110.0, -10.0]),
            line([110.0, -10.0], [110.0, -60.0]),
            line([110.0, -60.0], [10.0, -60.0]),
            line([10.0, -60.0], [10.0, -10.0]),
        ],
    ));
    let k = std::f64::consts::FRAC_PI_8.tan();
    v.extend(shape(
        &red,
        &[
            arc([60.0, -25.0], [50.0, -15.0], k),
            arc([50.0, -15.0], [40.0, -25.0], k),
            arc([40.0, -25.0], [50.0, -35.0], k),
            arc([50.0, -35.0], [60.0, -25.0], k),
        ],
    ));
    v.extend(layer(&blue, "courbes", [0, 0, 255]));
    // An open curve: a line then a Bezier.
    v.extend(shape(&blue, &[line([120.0, -10.0], [130.0, -10.0]), bezier([130.0, -10.0], [130.0, -30.0], [150.0, -30.0], [150.0, -10.0])]));
    v
}

/// The records of a toolpath: start at home, go over, down, cut, a curve, up, home again.
pub(super) fn toolpath_stream(source: &[u8; 16]) -> Vec<u8> {
    let body = sample_moves();
    // The tool, then height, gap and home, then the group of moves.
    let mut out = sample_tool_and_heights(source);
    // The size leaves out the first record, and counts through the last.
    let first = {
        let mut r = 9u32.to_le_bytes().to_vec();
        for v in [0.0f32, 0.0, 20.0, 0.0, 0.0, 20.0] {
            r.extend_from_slice(&v.to_le_bytes());
        }
        r
    };
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend(first);
    out.extend(body);
    // Its settings.
    sample_settings(&mut out);
    out
}

/// One stored move of `kind` from `a` to `b`, with its size in front.
fn move_record(kind: u32, a: [f32; 3], b: [f32; 3]) -> Vec<u8> {
    let mut r = 0x20u32.to_le_bytes().to_vec();
    r.extend_from_slice(&kind.to_le_bytes());
    for v in a.iter().chain(&b) {
        r.extend_from_slice(&v.to_le_bytes());
    }
    r
}

/// The sample toolpath's moves after the first: down, a cut, a curve, a pause, up and home.
fn sample_moves() -> Vec<u8> {
    let rec = move_record;
    let mut body = rec(2, [0.0, 0.0, 20.0], [10.0, -10.0, 15.0]);
    body.extend(rec(15, [10.0, -10.0, 15.0], [10.0, -10.0, 15.0]));
    body.extend(rec(0, [10.0, -10.0, 15.0], [10.0, -10.0, 15.0]));
    body.extend(rec(7, [10.0, -10.0, 15.0], [10.0, -10.0, -6.0]));
    body.extend(rec(3, [10.0, -10.0, -6.0], [110.0, -10.0, -6.0]));
    // A curve: its marker, a head holding the first side, then one more side.
    body.extend(rec(4, [110.0, -10.0, -6.0], [120.0, -20.0, -6.0]));
    body.extend_from_slice(&0x58u32.to_le_bytes());
    body.extend_from_slice(&10.0f64.to_le_bytes());
    body.extend_from_slice(&0.4142f64.to_le_bytes());
    for v in [110.0f32, -20.0, -6.0, 117.0, -13.0, -6.0] {
        body.extend_from_slice(&v.to_le_bytes());
    }
    body.extend_from_slice(&90.0f64.to_le_bytes());
    body.extend_from_slice(&2u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&3u32.to_le_bytes());
    for v in [110.0f32, -10.0, -6.0, 117.0, -13.0, -6.0] {
        body.extend_from_slice(&v.to_le_bytes());
    }
    body.extend(rec(3, [117.0, -13.0, -6.0], [120.0, -20.0, -6.0]));
    // A pause, then going up.
    body.extend_from_slice(&0x28u32.to_le_bytes());
    body.extend_from_slice(&1.5f64.to_le_bytes());
    body.extend_from_slice(&8u32.to_le_bytes());
    for v in [120.0f32, -20.0, -6.0, 120.0, -20.0, 15.0] {
        body.extend_from_slice(&v.to_le_bytes());
    }
    body.extend(rec(1, [120.0, -20.0, 15.0], [120.0, -20.0, 15.0]));
    body.extend(rec(16, [120.0, -20.0, 15.0], [120.0, -20.0, 15.0]));
    body.extend(rec(10, [0.0, 0.0, 20.0], [0.0, 0.0, 20.0]));
    body
}

/// What comes before the sample toolpath's moves: the tool, then height, gap and home, then
/// the shape it was made from.
fn sample_tool_and_heights(source: &[u8; 16]) -> Vec<u8> {
    let mut out = vec![5, 0, 0, 0, 1, 0, 0, 0];
    out.extend_from_slice(&[2, 0, 0, 0, 1, 0, 0, 0]);
    out.extend_from_slice(&1.5f32.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0, 6, 0, 0, 0, 1]);
    for v in [3.0f64, 2.5, 1.2, 800.0, 200.0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&18000u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&8u32.to_le_bytes());
    out.extend_from_slice(b"Fraise 3");
    out.extend_from_slice(&[0u8; 12]);
    out.extend_from_slice(&15.0f64.to_le_bytes());
    out.extend_from_slice(&2.0f64.to_le_bytes());
    for v in [0.0f32, 0.0, 20.0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&[0, 0, 0, 0, 1]);
    out.extend_from_slice(&0x8010u16.to_le_bytes());
    out.extend_from_slice(&[2, 0, 0, 0, 0]);
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(source);
    out
}

/// The sample toolpath's settings, written after its moves.
fn sample_settings(out: &mut Vec<u8>) {
    let text = |s: &str| -> Vec<u8> {
        let mut r = vec![0xFF, 0xFE, 0xFF, s.encode_utf16().count() as u8];
        for u in s.encode_utf16() {
            r.extend_from_slice(&u.to_le_bytes());
        }
        r
    };
    let mut setting = |name: &str, tail: Vec<u8>| {
        out.extend_from_slice(&0x800Bu16.to_le_bytes());
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend(text(name));
        out.extend(tail);
    };
    let number = |v: f64| {
        let mut r = 0u32.to_le_bytes().to_vec();
        r.extend_from_slice(&v.to_le_bytes());
        r
    };
    let words = |t: &str| {
        let mut r = 3u32.to_le_bytes().to_vec();
        r.extend(text(t));
        r
    };
    setting("ToolpathType", words("Profile Outside"));
    setting("_ppdToolpathName", words("Contour \u{e9}"));
    setting("_ppdStartDepth", number(0.0));
    setting("_ppdCutDepth", number(6.0));
    setting("_ppdAllowance", number(0.25));
    setting("_ppdUseTabs", vec![2, 0, 0, 0, 1]);
    setting("_ppdVersion", vec![1, 0, 0, 0, 12, 0, 0, 0]);
}

pub fn sample_compound(material: &[u8], vectors: &[u8]) -> Vec<u8> {
    compound(material, vectors)
}
