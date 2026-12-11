//! The sum itself worked out, once its letters and names are numbers: `+ - * / ^ !` and brackets.

use super::FormulaError;

/// The largest whole number whose factorial still fits in a number Burin can show.
const FACTORIAL_MOST: f64 = 170.0;

pub(super) struct Parser<'a> {
    pub(super) s: &'a [u8],
    pub(super) at: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.at).copied()
    }

    pub(super) fn sum(&mut self) -> Result<f64, FormulaError> {
        let mut v = self.product()?;
        while let Some(op @ (b'+' | b'-')) = self.peek() {
            self.at += 1;
            let r = self.product()?;
            v = if op == b'+' { v + r } else { v - r };
        }
        Ok(v)
    }

    fn product(&mut self) -> Result<f64, FormulaError> {
        let mut v = self.power()?;
        while let Some(op @ (b'*' | b'/')) = self.peek() {
            self.at += 1;
            let r = self.power()?;
            if op == b'/' {
                if r == 0.0 {
                    return Err(FormulaError::DivideByZero);
                }
                v /= r;
            } else {
                v *= r;
            }
        }
        Ok(v)
    }

    /// `^` and `!` share the top rank and, like every operator, are worked out from left to
    /// right: it splits a sum at its rightmost operator of lowest rank, so `2^3^2` is 64.
    fn power(&mut self) -> Result<f64, FormulaError> {
        let mut v = self.unary()?;
        loop {
            match self.peek() {
                Some(b'^') => {
                    self.at += 1;
                    let exponent = self.unary()?;
                    v = v.powf(exponent);
                }
                Some(b'!') => {
                    self.at += 1;
                    v = factorial(v)?;
                }
                _ => return Ok(v),
            }
        }
    }

    fn unary(&mut self) -> Result<f64, FormulaError> {
        match self.peek() {
            Some(b'-') => {
                self.at += 1;
                Ok(-self.unary()?)
            }
            Some(b'+') => {
                self.at += 1;
                self.unary()
            }
            _ => self.atom(),
        }
    }

    fn atom(&mut self) -> Result<f64, FormulaError> {
        if self.peek() == Some(b'(') {
            self.at += 1;
            let v = self.sum()?;
            if self.peek() != Some(b')') {
                return Err(FormulaError::Brackets);
            }
            self.at += 1;
            return Ok(v);
        }
        let start = self.at;
        let mut dots = 0;
        while let Some(c) = self.peek().filter(|c| c.is_ascii_digit() || *c == b'.') {
            dots += usize::from(c == b'.');
            self.at += 1;
        }
        if dots > 1 {
            return Err(FormulaError::Dots);
        }
        std::str::from_utf8(&self.s[start..self.at]).ok().and_then(|t| t.parse().ok()).ok_or(FormulaError::Expression)
    }
}

/// `n!`: 1 × 2 × … × n, with n cut to a whole number and 0! = 1. Past 170! the answer is too big to show anyway, so the
/// sum is refused instead.
fn factorial(n: f64) -> Result<f64, FormulaError> {
    if !(0.0..=FACTORIAL_MOST).contains(&n) {
        return Err(FormulaError::Expression);
    }
    Ok((1..=n.trunc() as u32).fold(1.0, |p, k| p * f64::from(k)))
}
