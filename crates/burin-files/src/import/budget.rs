//! How much one reading of a file may make: points of outlines, and bytes of words, layer names
//! and pictures, every copy of a block or of a `use` counted, all of the file together. A file
//! made to fill the memory stops at it: the reader asks before it makes something, leaves out
//! what is refused and says so (`LeftOut::TooBig`). Any reader can keep one.

/// The most points one file gives, copies counted: 20 million points take 320 MB. Ordinary
/// drawings, even large ones, make well under a million.
const MOST_POINTS: usize = 20_000_000;
/// The most bytes of words, layer names and pictures one file gives, copies counted: as much as
/// the largest text an SVG file may unpack to, so that only copies can pass it.
const MOST_BYTES: usize = 300_000_000;

/// What is left of one file's allowance.
#[derive(Debug)]
pub(crate) struct Budget {
    points: usize,
    bytes: usize,
    used_up: bool,
}

impl Budget {
    /// The allowance of one file.
    pub(crate) fn for_one_file() -> Budget {
        Budget::with(MOST_POINTS, MOST_BYTES)
    }

    /// An allowance of so many points and bytes.
    pub(crate) fn with(points: usize, bytes: usize) -> Budget {
        Budget { points, bytes, used_up: false }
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
    }
}
