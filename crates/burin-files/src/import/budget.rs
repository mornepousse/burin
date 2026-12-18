//! How much one reading of a file may make and do: points of outlines; bytes of words, layer
//! names and pictures; and work, the bytes of the file gone through. Every copy of a block or of a
//! `use` is counted, all of the file together. A file made to fill the memory or to hang stops at
//! it: the reader asks before it makes or goes through something, leaves out what is refused and
//! says so (`LeftOut::TooBig`). Any reader can keep one.

/// The points one file may give, copies counted: 20 million points take 320 MB. Ordinary
/// drawings, even large ones, make well under a million.
const POINT_ALLOWANCE: usize = 20_000_000;
/// The bytes of words, layer names and pictures one file may give, copies counted: three times
/// the largest text an SVG file may unpack to.
const BYTE_ALLOWANCE: usize = 300_000_000;
/// The bytes of the file a reading may go through, copies counted each time: a few seconds' work.
/// A reader that goes through each part of an ordinary file once or twice stays far below it.
const WORK_ALLOWANCE: usize = 600_000_000;

/// What is left of one file's allowance.
#[derive(Debug)]
pub(crate) struct Budget {
    points: usize,
    bytes: usize,
    work: usize,
    used_up: bool,
}

impl Budget {
    /// The allowance of one file.
    pub(crate) fn for_one_file() -> Budget {
        Budget::with(POINT_ALLOWANCE, BYTE_ALLOWANCE).working(WORK_ALLOWANCE)
    }

    /// An allowance of so many points and bytes, and as much work as one file's.
    pub(crate) fn with(points: usize, bytes: usize) -> Budget {
        Budget { points, bytes, work: WORK_ALLOWANCE, used_up: false }
    }

    /// The same allowance with so much work.
    #[must_use]
    pub(crate) fn working(self, work: usize) -> Budget {
        Budget { work, ..self }
    }

    /// Takes `n` points if they are left, before they are made; false when they aren't, and then
    /// nothing is taken and the caller leaves the thing out.
    pub(crate) fn take_points(&mut self, n: usize) -> bool {
        Self::take(&mut self.points, n, &mut self.used_up)
    }

    /// Takes `n` bytes if they are left; as `take_points`.
    pub(crate) fn take_bytes(&mut self, n: usize) -> bool {
        Self::take(&mut self.bytes, n, &mut self.used_up)
    }

    /// Takes `n` bytes of work, before the file's bytes are gone through; as `take_points`.
    pub(crate) fn take_work(&mut self, n: usize) -> bool {
        Self::take(&mut self.work, n, &mut self.used_up)
    }

    /// Uses the allowance up: the reader has found the file made to hang it, and makes nothing more.
    pub(crate) fn use_up(&mut self) {
        self.used_up = true;
    }

    /// Whether something has been refused already: loops that make copies stop then.
    pub(crate) fn is_used_up(&self) -> bool {
        self.used_up
    }

    fn take(left: &mut usize, n: usize, used_up: &mut bool) -> bool {
        match left.checked_sub(n) {
            Some(rest) if !*used_up => {
                *left = rest;
                true
            }
            _ => {
                *used_up = true;
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_past_the_allowance_is_refused_and_stays_refused() {
        let mut b = Budget::with(10, 5);
        assert!(b.take_points(8) && b.take_bytes(5));
        assert!(!b.is_used_up());
        assert!(!b.take_points(3));
        assert!(b.is_used_up());
        // Once one thing is refused, the rest is too: a drawing is not cut into holes.
        assert!(!b.take_points(1));
        let mut b = Budget::with(10, 5).working(3);
        assert!(b.take_work(3) && !b.take_work(1) && !b.take_bytes(1));
        let mut b = Budget::with(10, 5);
        b.use_up();
        assert!(!b.take_points(1));
    }
}
