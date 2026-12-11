//! A drawing whose file doesn't say its real size, or says one in another unit than the job's.

/// How much there is to doubt a drawing's size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Weight {
    /// The usual guess, nearly always right.
    Slight,
    /// To be looked at when the drawing is far from the size of the sheet.
    IfOdd,
    /// To be looked at.
    Real,
}

/// Why a drawing's size may be wrong, and the sizes it may have instead.
#[derive(Clone, Debug, PartialEq)]
pub struct SizeDoubt {
    /// How its size was chosen, as a sentence.
    pub said: String,
    pub weight: Weight,
    /// The ways to take the file's numbers: what each is called, and how many of the job's units
    /// one of the file's is worth.
    choices: Vec<(String, f64)>,
    taken: usize,
}

impl SizeDoubt {
    /// The choices with the one worth `taken` among them, which the drawing was read with.
    pub(super) fn new(said: String, weight: Weight, choices: Vec<(String, f64)>, taken: f64) -> SizeDoubt {
        let taken = choices.iter().position(|c| (c.1 - taken).abs() <= taken.abs() * 1e-9).unwrap_or(0);
        SizeDoubt { said, weight, choices, taken }
    }

    /// What each choice is called, and whether it is the one in force.
    pub fn choices(&self) -> impl Iterator<Item = (&str, bool)> {
        self.choices.iter().enumerate().map(|(k, c)| (c.0.as_str(), k == self.taken))
    }

    /// The choice in force.
    pub fn taken(&self) -> usize {
        self.taken
    }

    /// Takes another choice: how many times bigger the drawing becomes.
    pub fn take(&mut self, choice: usize) -> f64 {
        let Some(new) = self.choices.get(choice) else { return 1.0 };
        let times = new.1 / self.choices[self.taken].1;
        self.taken = choice;
        times
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_size_says_how_many_times_bigger_it_is() {
        let mut d = SizeDoubt::new(String::new(), Weight::Real, vec![("mm".into(), 1.0), ("in".into(), 25.4)], 25.4);
        assert_eq!(d.choices().map(|c| c.1).collect::<Vec<_>>(), [false, true]);
        assert!((d.take(0) - 1.0 / 25.4).abs() < 1e-12);
        assert!((d.take(1) - 25.4).abs() < 1e-12);
        assert_eq!(d.take(9), 1.0);
    }
}
