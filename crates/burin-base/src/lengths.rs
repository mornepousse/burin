//! How a length shows on the screen, the same in every box, bar and message: three decimals in
//! millimetres, four in inches, and the zeros at the end left off but one ("12.0").

/// Decimals of a length in millimetres: a thousandth of a millimetre.
const MM_DECIMALS: usize = 3;
/// Decimals of a length in inches: a ten-thousandth of an inch.
const INCH_DECIMALS: usize = 4;

/// A length as the screen shows it, in millimetres when `metric`, else in inches.
pub fn shown(value: f64, metric: bool) -> String {
    let places = if metric { MM_DECIMALS } else { INCH_DECIMALS };
    let text = format!("{value:.places$}");
    let kept = text.trim_end_matches('0');
    let kept = if kept.ends_with('.') { format!("{kept}0") } else { kept.to_string() };
    // A small negative number rounded away is no number below zero.
    if kept == "-0.0" {
        "0.0".to_string()
    } else {
        kept
    }
}

#[cfg(test)]
mod tests {
    use super::shown;

    #[test]
    fn millimetres_keep_three_decimals_and_inches_four() {
        assert_eq!(shown(120.82734, true), "120.827");
        assert_eq!(shown(4.79834, false), "4.7983");
        assert_eq!(shown(0.25, false), "0.25");
    }

    #[test]
    fn whole_numbers_keep_one_zero() {
        assert_eq!(shown(18.0, true), "18.0");
        assert_eq!(shown(0.0, false), "0.0");
        assert_eq!(shown(-0.00001, true), "0.0");
        assert_eq!(shown(-2.5, true), "-2.5");
    }
}
