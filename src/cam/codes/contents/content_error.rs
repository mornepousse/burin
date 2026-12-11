//! Why a ready-made content can't be written, and how it is said.

use crate::base::i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentError {
    Address,
    Network,
    Password,
    Name,
    Phone,
    Email,
    Place,
    Date,
    Order,
    Iban,
    Bic,
    Amount,
    Length,
}

impl ContentError {
    pub fn text(self) -> &'static str {
        match self {
            ContentError::Address => tr("This isn't a web address."),
            ContentError::Network => tr("The name of the network is missing."),
            ContentError::Password => tr("A Wi-Fi password has at least 8 characters, or 5 for the old WEP."),
            ContentError::Name => tr("The name is missing."),
            ContentError::Phone => tr("This isn't a telephone number."),
            ContentError::Email => tr("This isn't an e-mail address."),
            ContentError::Place => tr("This isn't a place on Earth: the latitude goes from -90 to 90, the longitude from -180 to 180."),
            ContentError::Date => tr("This date or time doesn't exist."),
            ContentError::Order => tr("The event must end after it starts."),
            ContentError::Iban => tr("This account number (IBAN) has a mistake in it."),
            ContentError::Bic => tr("This bank's number (BIC) has a mistake in it."),
            ContentError::Amount => tr("The amount goes from 0.01 to 999999999.99 euros."),
            ContentError::Length => tr("The name is longer than 70 characters, or the message than 140."),
        }
    }
}
