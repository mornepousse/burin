//! A payment in euros that a bank's application fills in (the European Payments Council's
//! EPC069-12, version 2).

use super::ContentError;

const LONGEST_NAME: usize = 70;
const LONGEST_MESSAGE: usize = 140;
const MOST_CENTS: f64 = 99_999_999_999.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Payment {
    /// Who is paid, and on which account.
    pub name: String,
    pub iban: String,
    /// Their bank: only needed outside the European Economic Area.
    pub bic: String,
    pub euros: f64,
    pub message: String,
}

impl Payment {
    pub fn text(&self) -> Result<String, ContentError> {
        let one_line = |text: &str| text.split_whitespace().collect::<Vec<&str>>().join(" ");
        let (name, message) = (one_line(&self.name), one_line(&self.message));
        let packed = |text: &str| text.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase();
        let (iban, bic) = (packed(&self.iban), packed(&self.bic));
        if name.is_empty() {
            return Err(ContentError::Name);
        }
        if name.chars().count() > LONGEST_NAME || message.chars().count() > LONGEST_MESSAGE {
            return Err(ContentError::Length);
        }
        if !is_iban(&iban) {
            return Err(ContentError::Iban);
        }
        let bic_fits = bic.is_empty() || matches!(bic.len(), 8 | 11) && bic.bytes().all(|b| b.is_ascii_alphanumeric());
        if !bic_fits {
            return Err(ContentError::Bic);
        }
        let cents = (self.euros * 100.0).round();
        if !(1.0..=MOST_CENTS).contains(&cents) {
            return Err(ContentError::Amount);
        }
        let cents = cents as u64;
        let amount = format!("EUR{}.{:02}", cents / 100, cents % 100);
        // In UTF-8 (1), as a credit transfer; no purpose and no structured reference.
        let lines = ["BCD", "002", "1", "SCT", &bic, &name, &iban, &amount, "", "", &message];
        Ok(lines.join("\n").trim_end().to_string())
    }
}

/// Whether an account number agrees with the two digits that check it (ISO 13616): the first
/// four characters put last and letters counted from 10, it is one more than a multiple of 97.
fn is_iban(iban: &str) -> bool {
    let shaped = (15..=34).contains(&iban.len())
        && iban.bytes().enumerate().all(|(k, b)| match k {
            0 | 1 => b.is_ascii_uppercase(),
            2 | 3 => b.is_ascii_digit(),
            _ => b.is_ascii_digit() || b.is_ascii_uppercase(),
        });
    if !shaped {
        return false;
    }
    let turned = iban.chars().skip(4).chain(iban.chars().take(4));
    let rest = turned.filter_map(|c| c.to_digit(36)).fold(0, |rest, n| if n < 10 { (rest * 10 + n) % 97 } else { (rest * 100 + n) % 97 });
    rest == 1
}
