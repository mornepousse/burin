//! The families the kinds of codes are listed in.

use crate::base::i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeFamily {
    Square,
    Shop,
    Industry,
    Health,
    Post,
}

impl CodeFamily {
    pub const ALL: [CodeFamily; 5] = [CodeFamily::Square, CodeFamily::Shop, CodeFamily::Industry, CodeFamily::Health, CodeFamily::Post];

    pub fn name(self) -> &'static str {
        match self {
            CodeFamily::Square => tr("Square codes (2D)"),
            CodeFamily::Shop => tr("Shops and goods (GS1)"),
            CodeFamily::Industry => tr("Industry and libraries"),
            CodeFamily::Health => tr("Medicines and health"),
            CodeFamily::Post => tr("Post"),
        }
    }
}
