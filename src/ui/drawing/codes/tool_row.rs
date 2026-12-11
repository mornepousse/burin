//! Making a code as large as the tool that cuts it needs.

use super::{note, short};
use crate::cam::toolpath::Tool;
use crate::codes::{Code, CodeShape, CodeSize};
use crate::i18n::tr;
use crate::model3d::relief::ToolKind;
use crate::project::{DrawForm, Units};
use crate::ui::icons::Icon;
use crate::ui::theme::MUTED;
use crate::ui::*;
use egui::Ui;

/// How much wider than the tool the narrowest place of the code is made.
const ROOM: f64 = 1.05;

impl App {
    /// The flat tool that is to cut the code, and the button that makes the code fit it.
    pub(super) fn tool_row(&mut self, ui: &mut Ui, f: &mut DrawForm) {
        ui.add_space(4.0);
        icon_caps(ui, Icon::Tools, tr("Tool"));
        let metric = self.work.doc.job.units == Units::Mm;
        let tools: Vec<Tool> = self
            .work
            .doc
            .tools
            .iter()
            .filter(|t| matches!(t.kind, ToolKind::EndMill | ToolKind::Drill))
            .map(|t| t.in_units(metric))
            .collect();
        let is = |tool: &Tool, dia: f64| (tool.dia - dia).abs() < crate::geom::NEAR;
        let named = |t: &Tool| if t.name.is_empty() { t.label() } else { t.name.clone() };
        let shown = f
            .code_tool
            .map_or_else(|| tr("Choose a tool").to_string(), |dia| tools.iter().find(|t| is(t, dia)).map_or_else(|| short(dia), named));
        egui::ComboBox::from_id_salt("code-tool").selected_text(shown).width(ui.available_width() - 8.0).truncate().show_ui(ui, |ui| {
            for tool in &tools {
                if ui.selectable_label(f.code_tool.is_some_and(|dia| is(tool, dia)), named(tool)).clicked() {
                    f.code_tool = Some(tool.dia);
                }
            }
        });
        let Some(diameter) = f.code_tool else { return };
        let fits = worded_button(ui, true, Icon::Measure, tr("Make it fit the tool"))
            .on_hover_text(tr("The code is made just large enough for the tool to get everywhere in it."));
        if fits.clicked() && fit(&mut f.code, diameter) {
            f.formulas.remove("code_width");
            f.formulas.remove("code_module");
        }
        if f.code.kind.shape() == CodeShape::Dots {
            note(ui, tr("This code is made of separate dots: a drill makes them quickly, one hole each."), MUTED());
        }
    }
}

/// Makes the code as small as this tool can cut it. False when there is no code.
fn fit(code: &mut Code, diameter: f64) -> bool {
    let Ok(symbol) = code.symbol() else { return false };
    code.look.size = CodeSize::Module(symbol.module_for_tool(diameter, &code.look) * ROOM);
    true
}
