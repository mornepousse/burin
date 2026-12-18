//! Tests of the compound file reader, on small damaged files built here.

use super::*;

const END: u32 = 0xFFFF_FFFE;
const NONE: u32 = 0xFFFF_FFFF;

fn put(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// A header of 512-byte sectors, its table's sectors given, the directory at `dir`.
fn header(fat: &[u32], dir: u32, difat: (u32, u32)) -> Vec<u8> {
    let mut h = vec![0u8; 512];
    h[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    h[30..32].copy_from_slice(&9u16.to_le_bytes());
    h[32..34].copy_from_slice(&6u16.to_le_bytes());
    put(&mut h, 48, dir);
    put(&mut h, 56, 4096);
    put(&mut h, 60, END);
    put(&mut h, 68, difat.0);
    put(&mut h, 72, difat.1);
    for i in 0..109 {
        put(&mut h, 76 + i * 4, fat.get(i).copied().unwrap_or(NONE));
    }
    h
}

fn entry(name: &str, kind: u8, child: u32, start: u32, size: u32) -> Vec<u8> {
    let mut e = vec![0u8; 128];
    let units: Vec<u16> = name.encode_utf16().collect();
    for (i, u) in units.iter().enumerate() {
        e[i * 2..i * 2 + 2].copy_from_slice(&u.to_le_bytes());
    }
    e[64..66].copy_from_slice(&((units.len() as u16 + 1) * 2).to_le_bytes());
    e[66] = kind;
    put(&mut e, 68, NONE);
    put(&mut e, 72, NONE);
    put(&mut e, 76, child);
    put(&mut e, 116, start);
    put(&mut e, 120, size);
    e
}

#[test]
fn a_table_of_sectors_that_loops_on_itself_stays_the_size_of_the_file() {
    // One sector of the extended table, naming sector 0 127 times, then itself as the next,
    // said to be followed 2000 times.
    let mut bytes = header(&[], END, (0, 2000));
    let mut sector = vec![0u8; 512];
    put(&mut sector, 508, 0);
    bytes.extend(sector);
    let started = std::time::Instant::now();
    let c = Compound::open(&bytes).unwrap();
    assert!(c.fat.len() * 4 <= bytes.len(), "a table of {} entries from {} bytes", c.fat.len(), bytes.len());
    assert!(started.elapsed().as_secs() < 2);
}

#[test]
fn a_stream_whose_sectors_loop_is_read_once_round() {
    // Sector 0 the table, 1 the directory, 2 the stream, which goes on to itself.
    let mut bytes = header(&[0], 1, (END, 0));
    let mut fat = vec![0u8; 512];
    for (k, v) in [0xFFFF_FFFD, END, 2].into_iter().chain(std::iter::repeat_n(NONE, 125)).enumerate() {
        put(&mut fat, k * 4, v);
    }
    bytes.extend(fat);
    let mut dir = Vec::new();
    dir.extend(entry("Root Entry", 5, 1, END, 0));
    dir.extend(entry("VectorData", 1, 2, 0, 0));
    dir.extend(entry("2dDataV2", 2, NONE, 2, 0x7FFF_FFFF));
    dir.resize(512, 0);
    bytes.extend(dir);
    bytes.extend(vec![7u8; 512]);
    let c = Compound::open(&bytes).unwrap();
    let s = c.stream("VectorData", "2dDataV2").unwrap();
    assert!(s.len() <= bytes.len(), "a stream of {} bytes from {} bytes", s.len(), bytes.len());
}
