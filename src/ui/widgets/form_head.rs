//! The title row of a form in a side panel, with the small cross at its right that closes the form.

use super::{icon_button_saying, ICON_SIDE};
use crate::ui::icons::Icon;
use egui::{vec2, Align, Layout, Ui};

/// A form's title row, drawn by `head`, with a cross at its right: the form can be closed from its
/// top without going down to the button at its foot. Says whether the cross was clicked; the form
/// then does what that button does.
pub(in crate::ui) fn head_with_close(ui: &mut Ui, head: impl FnOnce(&mut Ui)) -> bool {
    ui.horizontal(|ui| {
        let gap = ui.spacing().item_spacing.x;
        let room = (ui.available_width() - ICON_SIDE - gap).max(0.0);
        // As tall as one row; a taller title grows it downwards.
        let one_row = ui.spacing().interact_size.y;
        ui.allocate_ui_with_layout(vec2(room, one_row), Layout::left_to_right(Align::Min), head);
        ui.add_space((ui.available_width() - ICON_SIDE).max(0.0));
        let name = crate::i18n::tr("Close the form");
        icon_button_saying(ui, Icon::CloseForm, name, crate::i18n::tr("Close"), true, false).clicked()
    })
    .inner
}
