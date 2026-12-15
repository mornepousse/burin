//! Tests of the embroidery file reader, on stitch files written here.

use super::*;

/// The bits of each digit of a move in threes (1, 3, 9, 27, 81): byte, bit for +, bit for −,
/// along X then along Y.
const X_BITS: [(usize, u8, u8); 5] = [(0, 0x01, 0x02), (1, 0x01, 0x02), (0, 0x04, 0x08), (1, 0x04, 0x08), (2, 0x04, 0x08)];
const Y_BITS: [(usize, u8, u8); 5] = [(0, 0x80, 0x40), (1, 0x80, 0x40), (0, 0x20, 0x10), (1, 0x20, 0x10), (2, 0x20, 0x10)];

/// One stitch of three bytes, moving by `d` tenths of a millimetre, with the marks of `last`.
fn record(d: [i32; 2], last: u8) -> [u8; 3] {
    let mut r = [0, 0, last | 0x03];
    for (mut v, bits) in [(d[0], X_BITS), (d[1], Y_BITS)] {
        for (byte, plus, minus) in bits {
            let digit = match v.rem_euclid(3) {
                1 => 1,
                2 => -1,
                _ => 0,
            };
            if digit == 1 {
                r[byte] |= plus;
            } else if digit == -1 {
                r[byte] |= minus;
            }
            v = (v - digit) / 3;
        }
    }
    r
}

fn dst(records: &[[u8; 3]]) -> Vec<u8> {
    let mut file = b"LA:SQUARE".to_vec();
    file.resize(512, b' ');
    file.extend(records.iter().flatten());
    file
}

/// A 10 mm square in stitches of 5 mm, then a change of thread and a line of 3 mm.
fn square_and_line() -> Vec<u8> {
    let s = |x, y| record([x, y], 0);
    dst(&[
        record([10, 10], 0x80),
        s(50, 0),
        s(50, 0),
        s(0, 50),
        s(0, 50),
        s(-50, 0),
        s(-50, 0),
        s(0, -50),
        s(0, -50),
        record([0, 0], 0xC0),
        record([121, 0], 0x80),
        record([79, 0], 0x80),
        s(0, 30),
        record([0, 0], 0xF0),
    ])
}

#[test]
fn each_run_of_stitches_is_an_open_line_on_its_threads_layer() {
    let d = read(&square_and_line(), 25.4).unwrap();
    assert_eq!(d.paths.len(), 2);
    assert!(d.paths.iter().all(|p| !p.closed));
    assert_eq!(d.paths[0].pts.len(), 9, "{:?}", d.paths[0].pts);
    assert_eq!(d.paths[0].pts[0], [0.0, 0.0], "its corner on the sheet's");
    assert_eq!(d.paths[0].pts[4], [10.0, 10.0]);
    assert_eq!(d.paths[1].pts, [[20.0, 0.0], [20.0, 3.0]]);
    assert_eq!(d.layers, ["Thread colour 1", "Thread colour 2"]);
    assert!(d.said.is_empty());
}

#[test]
fn stitches_come_in_inches_too() {
    let d = read(&square_and_line(), 1.0).unwrap();
    assert!((d.paths[0].pts[4][0] - 10.0 / 25.4).abs() < 1e-12);
}

#[test]
fn a_file_cut_short_brings_what_it_holds_and_says_so() {
    let mut file = square_and_line();
    file.truncate(512 + 3 * 5);
    let d = read(&file, 25.4).unwrap();
    assert_eq!(d.paths.len(), 1);
    assert_eq!(d.said.len(), 1);
    assert!(read(&file[..300], 25.4).is_err());
    assert!(read(&[b'x'; 600], 25.4).is_err(), "no header");
}

/// A stitch block: its header, then the stitches.
fn pec_block(stitches: &[u8]) -> Vec<u8> {
    let mut block = b"LA:SQUARE".to_vec();
    block.resize(0x210, 0x20);
    block.extend(stitches);
    block
}

/// A jump of 10 mm to the right in two long bytes, then a 2 mm square in short ones, Y going
/// down, a change of thread, a line and the end.
const STITCHES: [u8; 20] = [0x90, 100, 0, 20, 0, 0, 20, 108, 0, 0, 108, 0xFE, 0xB0, 1, 0, 98, 0xFF, 0x00, 7, 7];

#[test]
fn the_stitch_block_of_a_pes_file_is_found_and_read_y_up() {
    let mut file = b"#PES0001".to_vec();
    file.extend(16u32.to_le_bytes());
    file.resize(16, 0);
    file.extend(pec_block(&STITCHES));
    let d = read(&file, 25.4).unwrap();
    assert_eq!(d.paths.len(), 2, "{:?}", d.paths);
    // The stitches go down in the file: on the sheet the square's second corner is below its first.
    assert_eq!(d.paths[0].pts, [[0.0, 2.0], [2.0, 2.0], [2.0, 0.0], [0.0, 0.0], [0.0, 2.0]]);
    assert_eq!(d.layers.len(), 2);
    let mut pec = b"#PEC0001".to_vec();
    pec.extend(pec_block(&STITCHES));
    assert_eq!(read(&pec, 25.4).unwrap().paths, d.paths);
}

#[test]
fn a_pes_file_whose_block_is_elsewhere_is_refused() {
    let mut file = b"#PES0001".to_vec();
    file.extend(u32::MAX.to_le_bytes());
    assert!(read(&file, 25.4).is_err());
    assert!(read(b"#PES", 25.4).is_err());
}
