//! What can go wrong in a sum, and how it is said.

#[derive(Clone, Debug, PartialEq)]
pub enum FormulaError {
    Expression,
    Brackets,
    Dots,
    DivideByZero,
    TooBig,
    Unknown(String),
}

impl FormulaError {
    pub fn text(&self) -> String {
        match self {
            FormulaError::Expression => crate::base::i18n::tr("This sum can't be worked out.").into(),
            FormulaError::Brackets => crate::base::i18n::tr("The brackets don't pair up.").into(),
            FormulaError::Dots => crate::base::i18n::tr("A number has more than one dot.").into(),
            FormulaError::DivideByZero => crate::base::i18n::tr("It divides by zero.").into(),
            FormulaError::TooBig => crate::base::i18n::tr("That number is too big.").into(),
            FormulaError::Unknown(name) => tf!("The document has no variable called {}.", name),
        }
    }
}
