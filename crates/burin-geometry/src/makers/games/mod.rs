//! Games: a dice tower and a dice box, puzzle blocks, the Royal Game of Ur and a jigsaw puzzle. Everything is cut flat
//! in the board with a round cutter: the boxes are jointed with fingers at right angles, the ramps of the tower lie
//! at a slant on tabs through slots, and the markings on the board are shallow pockets and engraved lines.

pub(super) mod block_puzzle;
mod block_shape;
pub(super) mod dice_box;
pub(super) mod dice_tower;
mod dice_tray;
pub(super) mod jigsaw;
mod jigsaw_grid;
mod jigsaw_knob;
mod lid_box;
#[cfg(test)]
mod made;
pub(super) mod royal_game;
mod tilted_slot;
mod tower_ramps;

#[cfg(test)]
mod tests {
    use super::made::built;
    use crate::makers::{catalogue, Common, Family, SettingKind, Values};

    /// Every length and count of a game at its smallest, the others at their start values, builds pieces: no
    /// minimum is one the model always refuses.
    #[test]
    fn the_smallest_value_of_every_setting_builds_at_the_others_start() {
        let mut refused: Vec<String> = Vec::new();
        for maker in catalogue().iter().filter(|maker| maker.family == Family::Games) {
            for setting in maker.settings {
                let smallest = match setting.kind() {
                    SettingKind::Length { min, .. } | SettingKind::Angle { min, .. } => *min,
                    SettingKind::Count { min, .. } => *min as f64,
                    _ => continue,
                };
                if let Err(problem) = built(maker, &[(setting.key(), smallest)]) {
                    refused.push(format!("{} with {} at {smallest}: {problem:?}", maker.key, setting.key()));
                }
            }
        }
        assert!(refused.is_empty(), "{refused:#?}");
    }

    /// The same at the other end: every length and count at its largest gives pieces or says why not, and nothing
    /// stops, with 6 mm and with 12 mm cutters.
    #[test]
    fn the_largest_value_of_every_setting_gives_pieces_or_a_problem() {
        for cutter in [6.0, 12.0] {
            let common = Common::new(18.0, cutter, 0.1);
            for maker in catalogue().iter().filter(|maker| maker.family == Family::Games) {
                for setting in maker.settings {
                    let largest = match setting.kind() {
                        SettingKind::Length { max, .. } | SettingKind::Angle { max, .. } => *max,
                        SettingKind::Count { max, .. } => *max as f64,
                        _ => continue,
                    };
                    let mut values = Values::starting(maker.settings);
                    values.set(setting, largest);
                    let _ = maker.pieces(&values, &common);
                }
            }
        }
    }

    /// A cutter too big for the smallest things the games make is refused by name, never drawn.
    #[test]
    fn a_cutter_of_12_refuses_what_it_cannot_cut_and_nothing_stops() {
        let common = Common::new(18.0, 12.0, 0.1);
        let mut refused: Vec<&str> = Vec::new();
        for maker in catalogue().iter().filter(|maker| maker.family == Family::Games) {
            if maker.pieces(&Values::starting(maker.settings), &common).is_err() {
                refused.push(maker.key);
            }
        }
        assert!(refused.contains(&"jigsaw"), "{refused:?}");
    }
}
