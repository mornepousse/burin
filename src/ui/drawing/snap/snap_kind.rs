//! What kind of point the pointer was caught by.

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SnapKind {
    Point,
    Middle,
    Center,
    Crossing,
    Edge,
    Guide,
    Aligned,
}

impl SnapKind {
    pub(in crate::ui::drawing) fn label(self) -> &'static str {
        match self {
            SnapKind::Point => crate::i18n::tr("Point"),
            SnapKind::Middle => crate::i18n::tr("Midpoint"),
            SnapKind::Center => crate::i18n::tr("Center"),
            SnapKind::Crossing => crate::i18n::tr("Crossing"),
            SnapKind::Edge => crate::i18n::tr("On shape"),
            SnapKind::Guide => crate::i18n::tr("Guide"),
            SnapKind::Aligned => crate::i18n::tr("Aligned"),
        }
    }
}
