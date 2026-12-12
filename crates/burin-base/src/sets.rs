//! Things sorted into sets as links between them are found: each set named by one of its members.

/// The member that names the set `k` is in, when `set[i]` is another member of `i`'s set, or `i`
/// itself for the one that names it. Shortens the way there as it goes.
pub fn set_root(set: &mut [usize], mut k: usize) -> usize {
    while set[k] != k {
        set[k] = set[set[k]];
        k = set[k];
    }
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linked_members_end_in_one_set() {
        // 0-1-2 linked, 3 alone, 4 to 3.
        let mut set = vec![0, 0, 1, 3, 3];
        assert_eq!(set_root(&mut set, 2), 0);
        assert_eq!(set, [0, 0, 0, 3, 3], "the way from 2 is shortened");
        assert_eq!(set_root(&mut set, 4), 3);
        assert_eq!(set_root(&mut set, 1), 0);
    }
}
