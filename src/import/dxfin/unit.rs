//! The unit a DXF file's numbers are in.

use crate::formula::MM_PER_INCH;
use crate::i18n::tr;
use crate::import::SizeDoubt;

/// A unit a drawing may be in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Unit {
    Millimetre,
    Centimetre,
    Decimetre,
    Metre,
    Thou,
    Inch,
    Foot,
    Yard,
}

impl Unit {
    /// The unit a file's `$INSUNITS` says, when it says one anybody draws a part in.
    pub(super) fn of_code(code: Option<i64>) -> Option<Unit> {
        match code? {
            1 => Some(Unit::Inch),
            2 => Some(Unit::Foot),
            4 => Some(Unit::Millimetre),
            5 => Some(Unit::Centimetre),
            6 => Some(Unit::Metre),
            9 => Some(Unit::Thou),
            10 => Some(Unit::Yard),
            14 => Some(Unit::Decimetre),
            _ => None,
        }
    }

    fn millimetres(self) -> f64 {
        match self {
            Unit::Millimetre => 1.0,
            Unit::Centimetre => 10.0,
            Unit::Decimetre => 100.0,
            Unit::Metre => 1000.0,
            Unit::Thou => MM_PER_INCH / 1000.0,
            Unit::Inch => MM_PER_INCH,
            Unit::Foot => 12.0 * MM_PER_INCH,
            Unit::Yard => 36.0 * MM_PER_INCH,
        }
    }

    /// How many of the job's unit one of these is.
    pub(super) fn in_job(self, metric: bool) -> f64 {
        if metric {
            self.millimetres()
        } else {
            self.millimetres() / MM_PER_INCH
        }
    }

    fn name(self) -> &'static str {
        match self {
            Unit::Millimetre => tr("millimetres"),
            Unit::Centimetre => tr("centimetres"),
            Unit::Decimetre => tr("decimetres"),
            Unit::Metre => tr("metres"),
            Unit::Thou => tr("thousandths of an inch"),
            Unit::Inch => tr("inches"),
            Unit::Foot => tr("feet"),
            Unit::Yard => tr("yards"),
        }
    }
}

/// What to say of a drawing's size: nothing when the file's unit is the job's.
pub(super) fn doubt(unit: Option<Unit>, metric: bool) -> Option<SizeDoubt> {
    let of_job = if metric { Unit::Millimetre } else { Unit::Inch };
    let said = match unit {
        Some(u) if u == of_job => return None,
        Some(u) => tf!("The file says its numbers are in {}: they were converted to the job's unit.", u.name()),
        None => tf!("The file doesn't say what unit its numbers are in: they were taken as {}.", of_job.name()),
    };
    let mut choices = vec![Unit::Millimetre, Unit::Centimetre, Unit::Metre, Unit::Inch, Unit::Foot];
    let taken = unit.unwrap_or(of_job);
    if !choices.contains(&taken) {
        choices.push(taken);
    }
    Some(SizeDoubt::new(said, choices.into_iter().map(|u| (u.name().to_string(), u.in_job(metric))).collect(), taken.in_job(metric)))
}
