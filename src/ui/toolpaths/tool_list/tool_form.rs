//! The form of one tool in the tool list: its name, kind, size, cutting numbers and its rates for each material.

use crate::cam::toolpath::{self, Tool};
use crate::model3d::relief::ToolKind;
use crate::ui::icons::Icon;
use crate::ui::theme;
use crate::ui::toolpaths::op_cards::rate_fields;
use crate::ui::{bold, count_box, labelled, number};
use egui::{vec2, RichText, Sense, TextEdit, Ui};

/// The form of the chosen tool, on the right.
pub(super) fn tool_form(ui: &mut Ui, t: &mut Tool, chosen: &mut usize, machine: Option<&str>) {
    let unit = if t.metric { "mm" } else { crate::i18n::tr("inches") };
    tool_head(ui, t, unit);
    tool_kind_and_notes(ui, t);
    tool_size(ui, t);
    tool_cuts(ui, t, unit);
    tool_material(ui, t, chosen, machine);
    tool_number(ui, t);
}

/// The name of a tool, the bit drawn from the side, and the pattern its name can follow.
fn tool_head(ui: &mut Ui, t: &mut Tool, unit: &str) {
    // Burin's own layout: the bit drawn from the side with its sizes, its kind as
    // pictured choices, then plain headings with their icons.
    ui.horizontal(|ui| {
        bit_side_view(ui, t, unit);
        ui.vertical(|ui| {
            crate::ui::icon_caps(ui, Icon::Tools, crate::i18n::tr("The tool"));
            // Named from its pattern when it has one, kept up to date; else typed.
            if let Some(name) = t.name_from_pattern() {
                t.name = name;
            }
            let typed = t.name_format.trim().is_empty();
            ui.add_enabled(typed, TextEdit::singleline(&mut t.name).desired_width(f32::INFINITY).font(egui::FontId::proportional(14.0)));
        });
    });
    egui::CollapsingHeader::new(crate::i18n::tr("Name from a pattern"))
        .id_salt("tool-name-pattern")
        .default_open(!t.name_format.is_empty())
        .show(ui, |ui| {
            ui.add(TextEdit::singleline(&mut t.name_format).desired_width(theme::TOOL_TEXT_W).hint_text("{kind} {dia} {unit} {maker}"));
            ui.label(
                RichText::new(crate::i18n::tr("Fields: {kind} {dia} {unit} {angle} {number} {flute_length}, and the tool's own below."))
                    .size(11.0)
                    .color(theme::MUTED()),
            );
            ui.add(
                TextEdit::multiline(&mut t.name_values)
                    .desired_rows(2)
                    .desired_width(theme::TOOL_TEXT_W)
                    .hint_text(crate::i18n::tr("maker = ...\ncoating = ..."))
                    .font(egui::TextStyle::Monospace),
            );
        });
}

/// Its kind as pictured choices, its notes and the addresses in them.
fn tool_kind_and_notes(ui: &mut Ui, t: &mut Tool) {
    let kinds = [ToolKind::EndMill, ToolKind::BallNose, ToolKind::VBit, ToolKind::Engraving, ToolKind::Drill];
    let pics = [
        crate::ui::Pic::BitEndMill,
        crate::ui::Pic::BitBallNose,
        crate::ui::Pic::BitV,
        crate::ui::Pic::BitEngraving,
        crate::ui::Pic::BitDrill,
    ];
    let at = kinds.iter().position(|k| *k == t.kind).unwrap_or(0);
    let options: Vec<(Option<crate::ui::Pic>, &str)> = kinds.iter().zip(pics).map(|(k, p)| (Some(p), kind_name(*k))).collect();
    if let Some(k) = crate::ui::pictured_pills(ui, &options, at) {
        t.kind = kinds[k];
    }
    ui.add(TextEdit::multiline(&mut t.notes).desired_rows(2).desired_width(theme::TOOL_TEXT_W).hint_text(crate::i18n::tr("Notes")));
    // Web addresses in the notes (where the tool was bought, its data sheet) open in the browser.
    for link in web_links(&t.notes) {
        ui.hyperlink_to(RichText::new(&link).size(11.5), &link);
    }
}

/// The web addresses in a text: words starting with http:// or https://, without the punctuation
/// that ends a sentence.
pub(crate) fn web_links(text: &str) -> Vec<String> {
    text.split_whitespace()
        .filter(|w| w.starts_with("http://") || w.starts_with("https://"))
        .map(|w| w.trim_end_matches(['.', ',', ';', ':', ')', '!', '?']).to_string())
        .filter(|w| w.len() > 10)
        .collect()
}

/// Its diameter, unit and angle.
fn tool_size(ui: &mut Ui, t: &mut Tool) {
    ui.add_space(theme::GAP_GROUP);
    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Its size"));
    ui.horizontal(|ui| {
        labelled(ui, crate::i18n::tr("Diameter"), theme::LABEL_TOOL_FORM, &mut t.dia, theme::FIELD_TOOL_FORM, "");
        let before = t.metric;
        egui::ComboBox::from_id_salt("tool_unit")
            .selected_text(if t.metric { "mm" } else { crate::i18n::tr("inches") })
            .width(70.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut t.metric, false, crate::i18n::tr("inches"));
                ui.selectable_value(&mut t.metric, true, "mm");
            });
        if before != t.metric {
            let wanted = t.metric;
            t.metric = before;
            *t = t.in_units(wanted);
        }
    });
    if matches!(t.kind, ToolKind::VBit | ToolKind::Engraving) {
        labelled(
            ui,
            crate::i18n::tr("Included Angle"),
            theme::LABEL_TOOL_FORM,
            &mut t.angle,
            theme::FIELD_TOOL_FORM,
            crate::i18n::tr("degrees"),
        );
    }
}

/// How it cuts and how fast: depths, stepover, spindle speed and feed rates.
fn tool_cuts(ui: &mut Ui, t: &mut Tool, unit: &str) {
    ui.add_space(theme::GAP_GROUP);
    crate::ui::icon_caps(ui, Icon::TpProfile, crate::i18n::tr("How it cuts"));
    labelled(ui, crate::i18n::tr("Pass Depth"), theme::LABEL_TOOL_FORM, &mut t.pass_depth, theme::FIELD_TOOL_FORM, unit);
    labelled(ui, crate::i18n::tr("Flute Length"), theme::LABEL_TOOL_FORM, &mut t.flute_length, theme::FIELD_TOOL_FORM, unit);
    ui.label(RichText::new(crate::i18n::tr("How deep it can cut. 0 if not known.")).size(11.5).color(theme::MUTED()));
    ui.horizontal(|ui| {
        let mut across = t.dia * t.stepover;
        if labelled(ui, crate::i18n::tr("Stepover"), theme::LABEL_TOOL_FORM, &mut across, theme::FIELD_TOOL_FORM, unit) && t.dia > 0.0 {
            t.stepover = (across / t.dia).clamp(0.005, 1.0);
        }
        let mut percent = t.stepover * 100.0;
        if number(ui, &mut percent, 50.0) {
            t.stepover = (percent / 100.0).clamp(0.005, 1.0);
        }
        ui.label("%");
    });
    ui.add_space(theme::GAP_GROUP);
    crate::ui::icon_caps(ui, Icon::Clock, crate::i18n::tr("How fast"));
    labelled(ui, crate::i18n::tr("Spindle Speed"), theme::LABEL_TOOL_FORM, &mut t.rpm, theme::FIELD_TOOL_FORM, crate::i18n::tr("rpm"));
    rate_fields(ui, t, unit, theme::LABEL_TOOL_FORM, theme::FIELD_TOOL_FORM);
}

/// The material being cut: starting points, and the tool's own rates for it, kept and brought back.
fn tool_material(ui: &mut Ui, t: &mut Tool, chosen: &mut usize, machine: Option<&str>) {
    // The material being cut (the job's): starting points from it and the tool's
    // size, and the tool's own rates for it, kept and brought back.
    let memory = egui::Id::unique("rates-material");
    let before = *chosen;
    let mut flutes: u32 = ui.data(|d| d.get_temp(memory.with("flutes"))).unwrap_or(2);
    material_choice(ui, t, chosen, &mut flutes);
    let material = crate::cam::rates::MATERIALS[*chosen];
    // Kept for the machine in use alone, when asked.
    let mut on_machine: bool = ui.data(|d| d.get_temp(memory.with("on-machine"))).unwrap_or(false);
    if *chosen != before {
        crate::cam::rates::use_for(t, material, machine);
    }
    if let Some(name) = machine {
        ui.checkbox(&mut on_machine, tf!("Only on {}", name)).on_hover_text(crate::i18n::tr(
            "The rates kept are this machine's own: the other machines go on with those kept for any machine.",
        ));
    }
    let only_on = machine.filter(|_| on_machine);
    kept_rates(ui, t, material, only_on);
    ui.data_mut(|d| {
        d.insert_temp(memory.with("flutes"), flutes);
        d.insert_temp(memory.with("on-machine"), on_machine);
    });
}

/// The material, the number of flutes, and the button that suggests rates from them.
fn material_choice(ui: &mut Ui, t: &mut Tool, chosen: &mut usize, flutes: &mut u32) {
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("rates-material").selected_text(crate::cam::rates::MATERIALS[*chosen].name()).width(130.0).show_ui(
            ui,
            |ui| {
                for (i, m) in crate::cam::rates::MATERIALS.iter().enumerate() {
                    let own = if t.for_materials.iter().any(|r| r.material == m.key()) {
                        format!("{} ✓", m.name())
                    } else {
                        m.name().to_string()
                    };
                    ui.selectable_value(chosen, i, own);
                }
            },
        );
        let mut many = *flutes as usize;
        if count_box(ui, &mut many, 30.0) {
            *flutes = many.clamp(1, 6) as u32;
        }
        ui.label(crate::i18n::tr(" flutes").trim());
        let tooltip = crate::i18n::tr(
            "Feed, plunge and pass depth from the usual chip load for this material and \
                size. Starting points: your tool maker's figures come first.",
        );
        if ui.button(crate::i18n::tr("Suggest")).on_hover_text(tooltip).clicked() {
            *t = crate::cam::rates::suggest(t, crate::cam::rates::MATERIALS[*chosen], *flutes);
        }
    });
}

/// Keeping the rates as this tool's own for the material, and the materials it has some for.
fn kept_rates(ui: &mut Ui, t: &mut Tool, material: crate::cam::rates::Material, only_on: Option<&str>) {
    ui.horizontal_wrapped(|ui| {
        let tooltip = crate::i18n::tr(
            "These rates become this tool's own for this material: choosing the \
                material again, or this tool while cutting it, brings them back.",
        );
        if ui.button(tf!("Keep for {}", material.name())).on_hover_text(tooltip).clicked() {
            crate::cam::rates::keep_for(t, material, only_on);
        }
        let kept: Vec<String> = t
            .for_materials
            .iter()
            .filter_map(|r| {
                let name = crate::cam::rates::Material::from_key(&r.material)?.name();
                Some(if r.machine.is_empty() { name.to_string() } else { format!("{name} ({})", r.machine) })
            })
            .collect();
        if !kept.is_empty() {
            ui.label(RichText::new(tf!("Kept for: {}", kept.join(", "))).size(11.5).color(theme::MUTED()));
        }
    });
}

/// The tool's number.
fn tool_number(ui: &mut Ui, t: &mut Tool) {
    ui.add_space(theme::GAP_GROUP);
    ui.horizontal(|ui| {
        bold(ui, crate::i18n::tr("Tool Number"));
        let mut n = t.number as usize;
        if count_box(ui, &mut n, 50.0) {
            t.number = n as u32;
        }
    });
}

/// The bit seen from the side, as big as the room allows, with its diameter across the cutting
/// end and the angle of a V or engraving bit.
fn bit_side_view(ui: &mut Ui, t: &Tool, unit: &str) {
    let (area, _) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
    let p = ui.painter_at(area);
    p.rect_filled(area, 8.0, theme::CARD());
    let pic = match t.kind {
        ToolKind::EndMill => crate::ui::Pic::BitEndMill,
        ToolKind::BallNose => crate::ui::Pic::BitBallNose,
        ToolKind::VBit => crate::ui::Pic::BitV,
        ToolKind::Engraving => crate::ui::Pic::BitEngraving,
        ToolKind::Drill => crate::ui::Pic::BitDrill,
    };
    let square = egui::Rect::from_min_size(area.min + vec2(18.0, 6.0), vec2(60.0, 60.0));
    crate::ui::draw_pic(&p, square, pic, theme::ACCENT);
    p.text(
        area.center_bottom() - vec2(0.0, 18.0),
        egui::Align2::CENTER_CENTER,
        format!("Ø {} {unit}", toolpath::trim(t.dia)),
        egui::FontId::proportional(11.0),
        theme::TEXT(),
    );
    if matches!(t.kind, ToolKind::VBit | ToolKind::Engraving) {
        p.text(
            area.center_bottom() - vec2(0.0, 6.0),
            egui::Align2::CENTER_CENTER,
            format!("{}°", toolpath::trim(t.angle)),
            egui::FontId::proportional(11.0),
            theme::MUTED(),
        );
    }
}

fn kind_name(k: ToolKind) -> &'static str {
    match k {
        ToolKind::EndMill => crate::i18n::tr("End Mill"),
        ToolKind::BallNose => crate::i18n::tr("Ball Nose"),
        ToolKind::VBit => crate::i18n::tr("V-Bit"),
        ToolKind::Engraving => crate::i18n::tr("Engraving"),
        ToolKind::Drill => crate::i18n::tr_in("tool", "Drill"),
    }
}
