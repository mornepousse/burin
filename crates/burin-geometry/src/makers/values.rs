//! The values chosen for a model's settings.

use super::setting::Setting;

/// The values chosen, by key. A key not set has the start of its setting.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Values {
    chosen: Vec<(&'static str, f64)>,
}

impl Values {
    /// Each setting at its start.
    pub fn starting(settings: &[Setting]) -> Values {
        Values { chosen: settings.iter().map(|s| (s.key(), s.start())).collect() }
    }

    /// The value of a setting; 0 for a key no setting has.
    pub fn get(&self, key: &str) -> f64 {
        self.chosen.iter().find(|(k, _)| *k == key).map_or(0.0, |(_, v)| *v)
    }

    /// The value of a count or a choice, as a whole number.
    pub fn count(&self, key: &str) -> usize {
        self.get(key).round().max(0.0) as usize
    }

    /// Whether a check is on.
    pub fn on(&self, key: &str) -> bool {
        self.get(key) >= 0.5
    }

    /// Sets a value, brought within the setting's limits.
    pub fn set(&mut self, setting: &Setting, v: f64) {
        let v = setting.clamp(v);
        match self.chosen.iter_mut().find(|(k, _)| *k == setting.key()) {
            Some(slot) => slot.1 = v,
            None => self.chosen.push((setting.key(), v)),
        }
    }
}
