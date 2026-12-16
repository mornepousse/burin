//! One setting of a model: what it is called, what kind of value it takes, where it starts.

/// The kind of value a setting takes, with its limits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingKind {
    /// A length in mm.
    Length { min: f64, max: f64 },
    /// A whole number.
    Count { min: usize, max: usize },
    /// An angle in degrees.
    Angle { min: f64, max: f64 },
    /// On or off: 1 or 0.
    Check,
    /// One of a list, by its place in it: the English names, translated where shown.
    Choice(&'static [&'static str]),
}

/// One setting of a model. Its label is English, translated where it is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setting {
    key: &'static str,
    label: &'static str,
    kind: SettingKind,
    start: f64,
}

impl Setting {
    pub const fn length(key: &'static str, label: &'static str, start_mm: f64, min: f64, max: f64) -> Setting {
        Setting { key, label, kind: SettingKind::Length { min, max }, start: start_mm }
    }

    pub const fn count(key: &'static str, label: &'static str, start: usize, min: usize, max: usize) -> Setting {
        Setting { key, label, kind: SettingKind::Count { min, max }, start: start as f64 }
    }

    pub const fn angle(key: &'static str, label: &'static str, start_degrees: f64, min: f64, max: f64) -> Setting {
        Setting { key, label, kind: SettingKind::Angle { min, max }, start: start_degrees }
    }

    pub const fn check(key: &'static str, label: &'static str, on: bool) -> Setting {
        Setting { key, label, kind: SettingKind::Check, start: if on { 1.0 } else { 0.0 } }
    }

    pub const fn choice(key: &'static str, label: &'static str, choices: &'static [&'static str], start: usize) -> Setting {
        Setting { key, label, kind: SettingKind::Choice(choices), start: start as f64 }
    }

    pub fn key(&self) -> &'static str {
        self.key
    }

    /// The English label: the interface translates it.
    pub fn label(&self) -> &'static str {
        self.label
    }

    pub fn kind(&self) -> &SettingKind {
        &self.kind
    }

    pub fn start(&self) -> f64 {
        self.start
    }

    /// The value brought within the limits: rounded for a count or a choice, 0 or 1 for a check. A
    /// value that is not a number gives the start.
    pub fn clamp(&self, v: f64) -> f64 {
        if v.is_nan() {
            return self.start;
        }
        match self.kind {
            SettingKind::Length { min, max } | SettingKind::Angle { min, max } => v.max(min).min(max),
            SettingKind::Count { min, max } => v.round().max(min as f64).min(max as f64),
            SettingKind::Check => f64::from(u8::from(v >= 0.5)),
            SettingKind::Choice(choices) => v.round().max(0.0).min(choices.len().saturating_sub(1) as f64),
        }
    }
}
