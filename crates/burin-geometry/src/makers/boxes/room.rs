//! The room left between two parts that slide over or into each other.

use crate::makers::Common;

/// The room between two sliding parts, in mm: what was asked, or the play of the joints when that is more.
pub(super) fn room_round(asked: f64, common: &Common) -> f64 {
    asked.max(common.play())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_is_what_was_asked_unless_the_play_is_more() {
        let common = Common::new(18.0, 6.0, 0.2);
        assert_eq!(room_round(0.5, &common), 0.5);
        assert_eq!(room_round(0.1, &common), 0.2);
    }
}
