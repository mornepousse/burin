//! The kinds of toolpath.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum OpKind {
    Profile,
    Pocket,
    Drill,
    Engrave,
    VCarve,
    Rough3D,
    Finish3D,
    Prism,
    Texture,
    Moulding,
    Flute,
    Chamfer,
    Thread,
    Photo,
}

impl OpKind {
    pub fn title(self) -> &'static str {
        match self {
            OpKind::Profile => burin_base::i18n::tr("Profile cut"),
            OpKind::Pocket => burin_base::i18n::tr("Pocket"),
            OpKind::Drill => burin_base::i18n::tr("Drilling"),
            OpKind::Engrave => burin_base::i18n::tr("Quick engrave"),
            OpKind::VCarve => burin_base::i18n::tr("V-carve"),
            OpKind::Rough3D => burin_base::i18n::tr("3D roughing"),
            OpKind::Finish3D => burin_base::i18n::tr("3D finishing"),
            OpKind::Prism => burin_base::i18n::tr("Prism carve"),
            OpKind::Texture => burin_base::i18n::tr("Texture"),
            OpKind::Moulding => burin_base::i18n::tr("Moulding"),
            OpKind::Flute => burin_base::i18n::tr("Fluting"),
            OpKind::Chamfer => burin_base::i18n::tr("Chamfer"),
            OpKind::Thread => burin_base::i18n::tr("Thread milling"),
            OpKind::Photo => burin_base::i18n::tr("Photo V-carve"),
        }
    }
    pub fn base_name(self) -> &'static str {
        match self {
            OpKind::Profile => burin_base::i18n::tr("Profile"),
            OpKind::Pocket => burin_base::i18n::tr("Pocket"),
            OpKind::Drill => burin_base::i18n::tr("Drill"),
            OpKind::Engrave => burin_base::i18n::tr("Quick Engrave"),
            OpKind::VCarve => burin_base::i18n::tr("V-Carve"),
            OpKind::Rough3D => burin_base::i18n::tr("3D Roughing"),
            OpKind::Finish3D => burin_base::i18n::tr("3D Finish"),
            OpKind::Prism => burin_base::i18n::tr("Prism Carve"),
            OpKind::Texture => burin_base::i18n::tr("Texture"),
            OpKind::Moulding => burin_base::i18n::tr("Swept Profile"),
            OpKind::Flute => burin_base::i18n::tr("Flute"),
            OpKind::Chamfer => burin_base::i18n::tr("Chamfer"),
            OpKind::Thread => burin_base::i18n::tr("Thread"),
            OpKind::Photo => burin_base::i18n::tr("Photo"),
        }
    }
    pub fn uses_model(self) -> bool {
        matches!(self, OpKind::Rough3D | OpKind::Finish3D)
    }
}
