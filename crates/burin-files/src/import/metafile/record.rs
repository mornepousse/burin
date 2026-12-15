//! One record of a metafile: its number and its bytes, numbers read with the low byte first.

use burin_geometry::geom::P;

/// A record's bytes from its start, its size and number included, so that a value is read at the
/// place the format gives it. A value past the end is missing.
#[derive(Clone, Copy, Debug)]
pub(super) struct Record<'a> {
    /// The record's number: what it does.
    pub(super) kind: u32,
    bytes: &'a [u8],
}

impl<'a> Record<'a> {
    pub(super) fn new(kind: u32, bytes: &'a [u8]) -> Self {
        Record { kind, bytes }
    }

    fn take<const N: usize>(&self, at: usize) -> Option<[u8; N]> {
        self.bytes.get(at..at.checked_add(N)?)?.try_into().ok()
    }

    pub(super) fn u16(&self, at: usize) -> Option<u16> {
        self.take(at).map(u16::from_le_bytes)
    }

    pub(super) fn i16(&self, at: usize) -> Option<f64> {
        self.take(at).map(|b| f64::from(i16::from_le_bytes(b)))
    }

    pub(super) fn u32(&self, at: usize) -> Option<u32> {
        self.take(at).map(u32::from_le_bytes)
    }

    pub(super) fn i32(&self, at: usize) -> Option<f64> {
        self.take(at).map(|b| f64::from(i32::from_le_bytes(b)))
    }

    pub(super) fn f32(&self, at: usize) -> Option<f64> {
        self.take(at).map(|b| f64::from(f32::from_le_bytes(b)))
    }

    /// A point of two 32-bit numbers, x first.
    pub(super) fn point32(&self, at: usize) -> Option<P> {
        Some([self.i32(at)?, self.i32(at + 4)?])
    }

    /// A point of two 16-bit numbers, x first.
    pub(super) fn point16(&self, at: usize) -> Option<P> {
        Some([self.i16(at)?, self.i16(at + 2)?])
    }

    /// `count` points from `at`, of 16 or 32-bit numbers; as many as the record holds.
    pub(super) fn points(&self, at: usize, count: usize, wide: bool) -> Vec<P> {
        let size = if wide { 8 } else { 4 };
        let room = self.bytes.len().saturating_sub(at) / size;
        (0..count.min(room)).filter_map(|k| if wide { self.point32(at + k * size) } else { self.point16(at + k * size) }).collect()
    }

    /// The box of a record that gives its four sides as 32-bit numbers: left, top, right, bottom.
    pub(super) fn box32(&self, at: usize) -> Option<[P; 2]> {
        Some([self.point32(at)?, self.point32(at + 8)?])
    }
}
