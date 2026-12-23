//! The grid's settings: whether it shows, whether the pointer snaps to it, and its spacing; in the
//! View menu and under the Grid button of the view's toolbar.

use super::View2dState;
use crate::i18n::tr;
use crate::project::Units;
use crate::ui::icons::{self, Icon};
use egui::{vec2, Sense, Ui};

/// The spacings offered in one click in a millimetre job, 0 being Auto (it follows the zoom)...
const QUICK_MM: [(f64, &str); 6] = [(0.0, ""), (0.1, "0.1 mm"), (0.5, "0.5 mm"), (1.0, "1 mm"), (5.0, "5 mm"), (10.0, "10 mm")];

/// ...and in an inch job.
const QUICK_INCH: [(f64, &str); 6] =
    [(0.0, ""), (1.0 / 64.0, "1/64 in"), (0.0625, "1/16 in"), (0.125, "1/8 in"), (0.25, "1/4 in"), (1.0, "1 in")];

/// The grid's spacing, typed in the job's `unit`; 0 follows the zoom.
pub(in crate::ui) fn grid_spacing_field(view2d: &mut View2dState, ui: &mut Ui, unit: &str) {
    ui.horizontal(|ui| {
        ui.label(tr("Grid Spacing")).on_hover_text(tr("0 follows the zoom."));
        crate::ui::number(ui, &mut view2d.grid_spacing, 50.0);
        view2d.grid_spacing = view2d.grid_spacing.max(0.0);
        ui.label(unit);
    });
}

/// What the Grid button of the view's toolbar opens: showing it, snapping to it, its spacing
/// typed or chosen in one click.
pub(in crate::ui) fn grid_menu(view2d: &mut View2dState, ui: &mut Ui, units: Units, unit: &str) {
    let row = |ui: &mut Ui, icon: Icon, label: &str, on: &mut bool| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            icons::paint(ui.painter(), r, icon, *on);
            ui.checkbox(on, label);
        });
    };
    row(ui, Icon::Grid, tr("Show Grid"), &mut view2d.grid);
    row(ui, Icon::Snap, tr("Snap to Grid"), &mut view2d.snap);
    ui.label(egui::RichText::new(tr("Hold Alt to move freely.")).size(11.5));
    ui.separator();
    grid_spacing_field(view2d, ui, unit);
    let quick = if units == Units::Mm { QUICK_MM } else { QUICK_INCH };
    ui.horizontal_wrapped(|ui| {
        for (value, label) in quick {
            let label = if value == 0.0 { tr("Auto") } else { label };
            if ui.selectable_label(view2d.grid_spacing == value, label).clicked() {
                view2d.grid_spacing = value;
            }
        }
    });
    ui.label(egui::RichText::new(tf!("Step now: {} {unit}", crate::cam::toolpath::trim(view2d.grid_steps().0))).size(11.5));
}
