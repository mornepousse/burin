//! On the wall: boards that hang by screws and carry hooks, shelves, slots and bins. Most are a back
//! board with other boards standing out from it, each held by a tab through a slot in the back.

mod back;
pub(super) mod caliper_holder;
pub(super) mod chisel_holder;
mod hanging;
mod hook_row;
pub(super) mod key_holder;
#[cfg(test)]
mod made;
pub(super) mod pegboard;
pub(super) mod pliers_holder;
pub(in crate::makers) mod rib;
pub(super) mod roll_holder;
mod room;
mod shelf;
pub(super) mod slotted_holder;
pub(super) mod wall_bin;
pub(super) mod wall_hook;
pub(super) mod wall_rack;
pub(super) mod wall_stairs;
pub(super) mod wrench_holder;

#[cfg(test)]
mod tests {
    use super::made::built;
    use crate::makers::{catalogue, Family, SettingKind};

    /// Every length, angle and count of a wall model at its smallest, the others at their start values, builds
    /// pieces: no minimum is one the model always refuses.
    #[test]
    fn the_smallest_value_of_every_setting_builds_at_the_others_start() {
        let mut refused: Vec<String> = Vec::new();
        let models = catalogue().iter().filter(|maker| maker.family == Family::Wall);
        for maker in models {
            for setting in maker.settings {
                let smallest = match setting.kind() {
                    SettingKind::Length { min, .. } | SettingKind::Angle { min, .. } => *min,
                    SettingKind::Count { min, .. } => *min as f64,
                    _ => continue,
                };
                let result = built(maker, &[(setting.key(), smallest)]);
                if let Err(problem) = result {
                    refused.push(format!("{} with {} at {smallest}: {problem:?}", maker.key, setting.key()));
                }
            }
        }
        assert!(refused.is_empty(), "{refused:#?}");
    }
}
