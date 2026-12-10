//! `ContentKind`: what a code can hold.

use crate::i18n::tr;
use crate::ui::icons::Icon;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui::drawing::codes) enum ContentKind {
    /// A text typed as it is.
    #[default]
    Text,
    Web,
    Wifi,
    Contact,
    Phone,
    Message,
    Email,
    Place,
    Event,
    Payment,
}

impl ContentKind {
    pub(super) const ALL: [ContentKind; 10] = [
        ContentKind::Text,
        ContentKind::Web,
        ContentKind::Wifi,
        ContentKind::Contact,
        ContentKind::Phone,
        ContentKind::Message,
        ContentKind::Email,
        ContentKind::Place,
        ContentKind::Event,
        ContentKind::Payment,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            ContentKind::Text => tr("A text as it is"),
            ContentKind::Web => tr("A web address"),
            ContentKind::Wifi => tr("A Wi-Fi network"),
            ContentKind::Contact => tr("A contact"),
            ContentKind::Phone => tr("A phone number"),
            ContentKind::Message => tr("A text message"),
            ContentKind::Email => tr("An e-mail"),
            ContentKind::Place => tr("A place on the map"),
            ContentKind::Event => tr("An event"),
            ContentKind::Payment => tr("A payment in euros"),
        }
    }

    pub(super) fn icon(self) -> Icon {
        match self {
            ContentKind::Text => Icon::Text,
            ContentKind::Web => Icon::WebAddress,
            ContentKind::Wifi => Icon::Wifi,
            ContentKind::Contact => Icon::Contact,
            ContentKind::Phone => Icon::Phone,
            ContentKind::Message => Icon::TextMessage,
            ContentKind::Email => Icon::Mail,
            ContentKind::Place => Icon::PlaceOnEarth,
            ContentKind::Event => Icon::Event,
            ContentKind::Payment => Icon::Payment,
        }
    }
}
