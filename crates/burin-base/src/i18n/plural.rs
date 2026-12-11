//! Which of a language's plurals goes with a number.

/// A language's rule for its plurals, as the `Plural-Forms` line of its file writes it: how many
/// there are, and a sum in `n` that gives the one to use, counted from 0.
///
/// ```text
/// nplurals=2; plural=(n > 1);                                          French
/// nplurals=3; plural=(n == 1 ? 0 : n % 10 >= 2 && n % 10 <= 4 ? 1 : 2)
/// ```
pub(super) struct PluralRule {
    plurals: usize,
    sum: Sum,
}

/// A sum in `n`.
enum Sum {
    N,
    Number(u64),
    Not(Box<Sum>),
    Two(&'static str, Box<Sum>, Box<Sum>),
    /// `a ? b : c`.
    Choice(Box<Sum>, Box<Sum>, Box<Sum>),
}

/// What's left to read of a rule.
struct Reading<'a> {
    rest: &'a str,
    /// How many sums within others were read.
    depth: usize,
}

/// What can stand between two sums, the last done first in a sum coming first.
const LEVELS: [&[&str]; 6] = [&["||"], &["&&"], &["==", "!="], &["<=", ">=", "<", ">"], &["+", "-"], &["*", "/", "%"]];

/// More sums within others than any rule has.
const DEEPEST: usize = 50;

impl Default for PluralRule {
    /// One thing, or several.
    fn default() -> PluralRule {
        PluralRule { plurals: 2, sum: Sum::Two("!=", Box::new(Sum::N), Box::new(Sum::Number(1))) }
    }
}

impl PluralRule {
    pub(super) fn read(line: &str) -> Option<PluralRule> {
        let mut parts = line.split(';').map(str::trim);
        let plurals = parts.next()?.strip_prefix("nplurals=")?.trim().parse().ok().filter(|p| *p > 0)?;
        let mut reading = Reading { rest: parts.next()?.strip_prefix("plural=")?, depth: 0 };
        let sum = reading.choice()?;
        reading.rest.trim().is_empty().then_some(PluralRule { plurals, sum })
    }

    /// How many plurals the language has.
    #[cfg(test)]
    pub(super) fn plurals(&self) -> usize {
        self.plurals
    }

    /// Which plural goes with a number of things, counted from 0.
    pub(super) fn form(&self, number: u64) -> usize {
        usize::try_from(self.sum.value(number)).unwrap_or(usize::MAX).min(self.plurals - 1)
    }
}

impl Sum {
    fn value(&self, n: u64) -> u64 {
        match self {
            Sum::N => n,
            Sum::Number(number) => *number,
            Sum::Not(a) => (a.value(n) == 0).into(),
            Sum::Choice(a, b, c) => if a.value(n) != 0 { b } else { c }.value(n),
            Sum::Two(sign, a, b) => together(sign, a.value(n), b.value(n)),
        }
    }
}

impl Reading<'_> {
    fn choice(&mut self) -> Option<Sum> {
        self.deeper()?;
        let first = self.level(0)?;
        let sum = if self.takes("?") {
            let yes = self.choice()?;
            self.takes(":").then_some(())?;
            Sum::Choice(Box::new(first), Box::new(yes), Box::new(self.choice()?))
        } else {
            first
        };
        Some(sum)
    }

    /// Sums joined by the signs of a level, or of the levels under it.
    fn level(&mut self, level: usize) -> Option<Sum> {
        let Some(signs) = LEVELS.get(level) else { return self.alone() };
        let mut sum = self.level(level + 1)?;
        while let Some(sign) = signs.iter().find(|s| self.takes(s)) {
            sum = Sum::Two(sign, Box::new(sum), Box::new(self.level(level + 1)?));
        }
        Some(sum)
    }

    fn alone(&mut self) -> Option<Sum> {
        if self.takes("n") {
            return Some(Sum::N);
        }
        if self.takes("!") {
            self.deeper()?;
            return Some(Sum::Not(Box::new(self.alone()?)));
        }
        if self.takes("(") {
            let inside = self.choice()?;
            return self.takes(")").then_some(inside);
        }
        let digits = self.rest.len() - self.rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let (number, rest) = self.rest.split_at(digits);
        self.rest = rest;
        number.parse().ok().map(Sum::Number)
    }

    /// Counts a sum within another; none when there are too many to be a rule.
    fn deeper(&mut self) -> Option<()> {
        self.depth += 1;
        (self.depth <= DEEPEST).then_some(())
    }

    /// Goes past a sign if it's next.
    fn takes(&mut self, sign: &str) -> bool {
        let rest = self.rest.trim_start();
        self.rest = rest.strip_prefix(sign).unwrap_or(rest);
        self.rest.len() < rest.len()
    }
}

/// Two numbers with a sign between; what's true is 1, what's false 0.
fn together(sign: &str, a: u64, b: u64) -> u64 {
    match sign {
        "||" => (a != 0 || b != 0).into(),
        "&&" => (a != 0 && b != 0).into(),
        "==" => (a == b).into(),
        "!=" => (a != b).into(),
        "<=" => (a <= b).into(),
        ">=" => (a >= b).into(),
        "<" => (a < b).into(),
        ">" => (a > b).into(),
        "+" => a.saturating_add(b),
        "-" => a.saturating_sub(b),
        "*" => a.saturating_mul(b),
        "/" => a.checked_div(b).unwrap_or(0),
        _ => a.checked_rem(b).unwrap_or(0),
    }
}
