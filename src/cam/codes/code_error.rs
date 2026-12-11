//! Why a text can't be made into a code, and how it is said.

use super::CodeKind;

#[derive(Clone, Debug, PartialEq)]
pub enum CodeError {
    Empty,
    TooLong,
    /// A character this kind of code can't hold.
    Character(CodeKind, char),
    /// This kind takes so many digits, check digit included, and the text has another number.
    DigitCount {
        kind: CodeKind,
        with_check: usize,
        found: usize,
    },
    /// The last digit doesn't agree with the others.
    CheckDigit {
        right: char,
        found: char,
    },
    /// The ninth character of a vehicle's number doesn't agree with the others.
    VehicleCheck {
        right: char,
        found: char,
    },
    /// The text isn't of the form this kind of code takes.
    Form(CodeKind),
    /// A number this kind can't hold.
    Range {
        kind: CodeKind,
        least: u32,
        most: u32,
    },
    /// Data for goods that doesn't say what each piece is.
    Gs1Form,
    /// A number in brackets that names no kind of data.
    Gs1Unknown(String),
    /// A piece of data of the wrong length, or letters where there must be digits.
    Gs1Value(String),
    /// Digits two by two, with one left over.
    OddDigits,
    /// A size that is no size.
    Size,
}

impl CodeError {
    pub fn text(&self) -> String {
        use crate::base::i18n::tr;
        match self {
            CodeError::Empty => tr("Type the text of the code.").into(),
            CodeError::TooLong => tr("This text is too long for the code.").into(),
            CodeError::Character(CodeKind::Code128, c) => {
                tf!("Code 128 holds letters without accents, digits and ordinary signs, not {}.", shown(*c))
            }
            CodeError::Character(CodeKind::Code39, c) => {
                tf!("Code 39 holds capitals without accents, digits, spaces and - . $ / + % only, not {}.", shown(*c))
            }
            CodeError::Character(kind, c) => tf!("{} holds digits only, not {}.", kind.name(), shown(*c)),
            CodeError::DigitCount { kind, with_check, found } => {
                tf!("{} takes {} digits, or {} with the check digit: here there are {}.", kind.name(), with_check - 1, with_check, found)
            }
            CodeError::CheckDigit { right, found } => tf!("The last digit, which checks the others, should be {}, not {}.", right, found),
            CodeError::VehicleCheck { right, found } => {
                tf!("The ninth character, which checks the others, should be {}, not {}.", right, found)
            }
            CodeError::Form(kind) => tf!("{}: {}", kind.name(), kind.accepts()),
            CodeError::Range { kind, least, most } => tf!("{} takes a number from {} to {}.", kind.name(), least, most),
            CodeError::Gs1Form => tr("Put the number of each piece of data in brackets before it: (01)09501101530003(10)ABC.").into(),
            CodeError::Gs1Unknown(ai) => tf!("({}) is no kind of data the GS1 standard knows.", ai),
            CodeError::Gs1Value(ai) => tf!("What follows ({}) is too short, too long, or has letters where digits go.", ai),
            CodeError::OddDigits => tr("ITF takes an even number of digits: put a 0 in front.").into(),
            CodeError::Size => tr("The code's size must be more than 0.").into(),
        }
    }
}

/// A character as it shows in a message.
fn shown(c: char) -> String {
    if c.is_control() {
        c.escape_default().to_string()
    } else {
        format!("\"{c}\"")
    }
}
