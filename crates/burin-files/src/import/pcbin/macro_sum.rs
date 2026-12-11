//! The sums an aperture macro is written with: numbers, `$n`, + - x /, brackets.

use std::collections::HashMap;

/// A sum of an aperture macro being worked out: its text, how far the reading is, and the values of its `$n`.
struct MacroSum<'a> {
    s: &'a [u8],
    i: usize,
    vars: &'a HashMap<usize, f64>,
}

impl MacroSum<'_> {
    fn peek(&self) -> u8 {
        *self.s.get(self.i).unwrap_or(&0)
    }
    fn sum(&mut self) -> f64 {
        let mut v = self.product();
        loop {
            match self.peek() {
                b'+' => {
                    self.i += 1;
                    v += self.product();
                }
                b'-' => {
                    self.i += 1;
                    v -= self.product();
                }
                _ => return v,
            }
        }
    }
    fn product(&mut self) -> f64 {
        let mut v = self.single();
        loop {
            match self.peek() {
                b'x' | b'X' | b'*' => {
                    self.i += 1;
                    v *= self.single();
                }
                b'/' => {
                    self.i += 1;
                    let d = self.single();
                    v = if d == 0.0 { 0.0 } else { v / d };
                }
                _ => return v,
            }
        }
    }
    fn single(&mut self) -> f64 {
        match self.peek() {
            b'-' => {
                self.i += 1;
                -self.single()
            }
            b'+' => {
                self.i += 1;
                self.single()
            }
            b'(' => {
                self.i += 1;
                let v = self.sum();
                if self.peek() == b')' {
                    self.i += 1;
                }
                v
            }
            b'$' => {
                self.i += 1;
                let start = self.i;
                while self.peek().is_ascii_digit() {
                    self.i += 1;
                }
                let n: usize = std::str::from_utf8(&self.s[start..self.i]).ok().and_then(|t| t.parse().ok()).unwrap_or(0);
                self.vars.get(&n).copied().unwrap_or(0.0)
            }
            _ => {
                let start = self.i;
                while self.peek().is_ascii_digit() || self.peek() == b'.' {
                    self.i += 1;
                }
                std::str::from_utf8(&self.s[start..self.i]).ok().and_then(|t| t.parse().ok()).unwrap_or(0.0)
            }
        }
    }
}

/// A tiny calculator for aperture macros: numbers, $n, + - x /, brackets.
pub(super) fn macro_value(text: &str, vars: &HashMap<usize, f64>) -> f64 {
    let clean: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    MacroSum { s: clean.as_bytes(), i: 0, vars }.sum()
}
