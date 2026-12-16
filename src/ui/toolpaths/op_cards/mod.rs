//! The cards of the toolpath operation form that belong to one kind of operation (drill, engrave, photo, thread, texture, moulding, model...).

use crate::cam::toolpath::{self, OpKind};
use crate::model3d::relief::ToolKind;
use crate::ui::icons::Icon;
use crate::ui::labelled;
use egui::Ui;

mod kind_cards;
mod model_cards;
mod model_diagrams;
mod photo;
mod photo_diagrams;

pub(super) use kind_cards::drill_cards;
pub(super) use kind_cards::engrave_cards;
pub(super) use kind_cards::flute_cards;
pub(super) use kind_cards::moulding_cards;
pub(super) use kind_cards::texture_cards;
pub(super) use kind_cards::thread_cards;
pub(super) use kind_cards::vcarve_flat_pictures;
pub(super) use model_cards::model_cards;

/// The kinds of tool a V-Carve can carve with: not an end mill or a drill.
pub(crate) fn vcarve_can_use(kind: ToolKind) -> bool {
    !matches!(kind, ToolKind::EndMill | ToolKind::Drill)
}

/// The kinds of tool a V-Carve can clear its flat areas with: an end mill, a ball nose or an
/// engraving tool (not a V-bit, not a drill).
pub(crate) fn vcarve_clearing_can_use(kind: ToolKind) -> bool {
    matches!(kind, ToolKind::EndMill | ToolKind::BallNose | ToolKind::Engraving)
}

/// The picture of each kind of toolpath, in the forms and in the list.
pub(super) fn op_icon(kind: OpKind) -> Icon {
    match kind {
        OpKind::Profile => Icon::TpProfile,
        OpKind::Pocket => Icon::TpPocket,
        OpKind::Drill => Icon::TpDrill,
        OpKind::Engrave => Icon::TpEngrave,
        OpKind::VCarve => Icon::TpVCarve,
        OpKind::Rough3D => Icon::TpRough,
        OpKind::Finish3D => Icon::TpFinish,
        OpKind::Prism => Icon::TpPrism,
        OpKind::Texture => Icon::TpTexture,
        OpKind::Moulding => Icon::TpMoulding,
        OpKind::Flute => Icon::TpFlute,
        OpKind::Chamfer => Icon::TpChamfer,
        OpKind::Thread => Icon::TpThread,
        OpKind::Photo => Icon::TpPhoto,
    }
}

/// The feed and plunge rates of a tool, per minute or per second as chosen.
pub(super) fn rate_fields(ui: &mut Ui, tool: &mut toolpath::Tool, unit: &str, label_width: f32, field_width: f32) {
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr("Rates in"));
        ui.radio_value(&mut tool.per_second, false, format!("{unit}/min"));
        ui.radio_value(&mut tool.per_second, true, format!("{unit}/s"));
    });
    let (k, shown_unit) = if tool.per_second { (60.0, format!("{unit}/s")) } else { (1.0, format!("{unit}/min")) };
    for (name, value) in [(crate::i18n::tr("Feed Rate"), &mut tool.feed), (crate::i18n::tr("Plunge Rate"), &mut tool.plunge)] {
        let mut shown = *value / k;
        if labelled(ui, name, label_width, &mut shown, field_width, &shown_unit) {
            *value = shown * k;
        }
    }
}
