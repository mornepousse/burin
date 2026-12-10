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
            OpKind::Profile => crate::i18n::tr("Profile cut"),
            OpKind::Pocket => crate::i18n::tr("Pocket"),
            OpKind::Drill => crate::i18n::tr("Drilling"),
            OpKind::Engrave => crate::i18n::tr("Quick engrave"),
            OpKind::VCarve => crate::i18n::tr("V-carve"),
            OpKind::Rough3D => crate::i18n::tr("3D roughing"),
            OpKind::Finish3D => crate::i18n::tr("3D finishing"),
            OpKind::Prism => crate::i18n::tr("Prism carve"),
            OpKind::Texture => crate::i18n::tr("Texture"),
            OpKind::Moulding => crate::i18n::tr("Moulding"),
            OpKind::Flute => crate::i18n::tr("Fluting"),
            OpKind::Chamfer => crate::i18n::tr("Chamfer"),
            OpKind::Thread => crate::i18n::tr("Thread milling"),
            OpKind::Photo => crate::i18n::tr("Photo V-carve"),
        }
    }
    pub fn base_name(self) -> &'static str {
        match self {
            OpKind::Profile => crate::i18n::tr("Profile"),
            OpKind::Pocket => crate::i18n::tr("Pocket"),
            OpKind::Drill => crate::i18n::tr("Drill"),
            OpKind::Engrave => crate::i18n::tr("Quick Engrave"),
            OpKind::VCarve => crate::i18n::tr("V-Carve"),
            OpKind::Rough3D => crate::i18n::tr("3D Roughing"),
            OpKind::Finish3D => crate::i18n::tr("3D Finish"),
            OpKind::Prism => crate::i18n::tr("Prism Carve"),
            OpKind::Texture => crate::i18n::tr("Texture"),
            OpKind::Moulding => crate::i18n::tr("Swept Profile"),
            OpKind::Flute => crate::i18n::tr("Flute"),
            OpKind::Chamfer => crate::i18n::tr("Chamfer"),
            OpKind::Thread => crate::i18n::tr("Thread"),
            OpKind::Photo => crate::i18n::tr("Photo"),
        }
    }
    pub fn uses_model(self) -> bool {
        matches!(self, OpKind::Rough3D | OpKind::Finish3D)
    }
}
