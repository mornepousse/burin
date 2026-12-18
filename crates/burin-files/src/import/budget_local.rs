//! How much a reader may make from one file (points, bytes), counted as it is made and checked
//! before the memory is taken: past it, the file is damaged or made to fill the memory.
//!
//! A small stand-in, kept to `new`, `take` and `spent` so a shared count can take its place.

/// What is left to make from one file.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Budget {
    left: usize,
    spent: bool,
}

impl Budget {
    pub(crate) const fn new(most: usize) -> Self {
        Budget { left: most, spent: false }
    }

    /// Takes `n` from what is left, before that much is made. False, taking nothing, when there
    /// isn't that much left: the budget is then spent.
    pub(crate) fn take(&mut self, n: usize) -> bool {
        if self.spent || n > self.left {
            self.spent = true;
            return false;
        }
        self.left -= n;
        true
    }

    /// A take has failed: nothing more is made from the file.
    pub(crate) fn spent(&self) -> bool {
        self.spent
    }

    /// What is left to make.
    pub(crate) fn left(&self) -> usize {
        if self.spent {
            0
        } else {
            self.left
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_budget_is_spent_by_the_first_take_too_big() {
        let mut b = Budget::new(10);
        assert!(b.take(4) && b.take(6));
        assert!(!b.spent());
        assert!(!b.take(1));
        assert!(b.spent() && b.left() == 0);
        // Once spent, even a small take is refused.
        let mut b = Budget::new(10);
        assert!(!b.take(11) && !b.take(1));
    }
}
