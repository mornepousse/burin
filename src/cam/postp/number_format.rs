//! How a post processor file wants one number written, and reading that from its `VAR` line.

/// How one number is written.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct NumberFormat {
    /// Written every time, rather than only when it changed.
    pub(super) always: bool,
    pub(super) prefix: String,
    digits: usize,
    pub(super) decimals: usize,
    plus: bool,
    pub(super) scale: f64,
}

impl NumberFormat {
    pub(super) fn write(&self, value: f64) -> String {
        let v = value * self.scale;
        // Avoids "-0.000".
        let v = if v.abs() < 0.5 * 10f64.powi(-(self.decimals as i32)) { 0.0 } else { v };
        let mut number = if self.digits > 0 {
            format!("{v:0width$.decimals$}", width = self.digits + usize::from(self.decimals > 0) + self.decimals, decimals = self.decimals)
        } else {
            format!("{v:.decimals$}", decimals = self.decimals)
        };
        if self.plus && v >= 0.0 {
            number.insert(0, '+');
        }
        format!("{}{}", self.prefix, number)
    }
}

pub(super) fn parse_format(body: &str) -> Option<(String, NumberFormat)> {
    let inner = body.trim().strip_prefix('[')?.strip_suffix(']')?;
    let parts: Vec<&str> = inner.split('|').collect();
    let token = parts.first()?.trim().to_uppercase();
    if token.is_empty() {
        return None;
    }
    let always = parts.get(1).is_none_or(|m| m.trim().eq_ignore_ascii_case("A"));
    let prefix = parts.get(2).copied().unwrap_or("").to_string();
    let spec = parts.get(3).copied().unwrap_or("1.3").trim();
    let plus = spec.starts_with('+');
    let spec = spec.trim_start_matches('+');
    let (whole, fraction) = spec.split_once('.').unwrap_or((spec, "0"));
    let zero_padded = whole.len() > 1 && whole.starts_with('0');
    let digits = if zero_padded { whole.parse().unwrap_or(0) } else { 0 };
    let decimals = fraction.parse().unwrap_or(3);
    let scale = parts.get(4).and_then(|s| s.trim().parse::<f64>().ok()).filter(|s| *s != 0.0).unwrap_or(1.0);
    Some((token, NumberFormat { always, prefix, digits, decimals, plus, scale }))
}
