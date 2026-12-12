//! What kind of point the pointer was caught by.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SnapKind {
    Point,
    Middle,
    Center,
    Crossing,
    Edge,
    Guide,
    Aligned,
}

impl SnapKind {
    pub fn label(self) -> &'static str {
        match self {
            SnapKind::Point => burin_base::i18n::tr("Point"),
            SnapKind::Middle => burin_base::i18n::tr("Midpoint"),
            SnapKind::Center => burin_base::i18n::tr("Center"),
            SnapKind::Crossing => burin_base::i18n::tr("Crossing"),
            SnapKind::Edge => burin_base::i18n::tr("On shape"),
            SnapKind::Guide => burin_base::i18n::tr("Guide"),
            SnapKind::Aligned => burin_base::i18n::tr("Aligned"),
        }
    }
}
