//! The sketch form: what to click next, the dimension tool, the relations as tiles, line types.

use super::{relation_icon, RulesState};
use crate::project::constraints::{DimMode, Kind, RELATIONS};
use crate::project::{Doc, Elem};
use crate::ui::app::*;
use crate::ui::icons::{self, Icon};
use crate::ui::{explain, icon_caps, pic_button, pictured_pills, theme, worded_button, Pic};
use egui::{vec2, Color32};

impl RulesState {
    /// Switches the picked and selected shapes between normal and construction geometry.
    pub(in crate::ui) fn set_construction(&self, work: &mut Work, on: bool) {
        let mut ids: Vec<u64> = self.picks.iter().map(|e| e.vector()).collect();
        ids.extend(work.selection.shapes.iter().copied());
        if ids.is_empty() {
            work.notices.status = crate::i18n::tr("Pick the shapes to change first.").into();
            return;
        }
        work.checkpoint();
        let mut n = 0;
        for v in work.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id())) {
            v.construction = on;
            n += 1;
        }
        work.notices.status = if on {
            tn!(
                n,
                "{n} shape is now construction: it guides the drawing but is never cut.",
                "{n} shapes are now construction: they guide the drawing but are never cut."
            )
        } else {
            tn!(n, "{n} shape is now normal.", "{n} shapes are now normal.")
        };
    }

    /// The form with the dimension tool, line types, relations, and the rules in the drawing.
    /// Burin's own layout: what to click next drawn large at the top, then Measure, Keep in
    /// place (the relations as tiles with their pictures), the rules list, and line kinds.
    pub(in crate::ui::drawing) fn constraint_form(&mut self, work: &mut Work, ui: &mut egui::Ui, f: &mut XformForm) {
        ui.spacing_mut().item_spacing.y = 6.0;
        self.rules_legend(&work.doc, ui);
        self.rules_prompt(ui, f);
        ui.separator();
        self.smart_dimension_tool(ui, f);
        ui.separator();
        self.relation_tiles(work, ui, f);
        // The rules already made are listed in their own window, beside the drawing.
        ui.separator();
        self.rules_list_row(&work.doc, ui);
        ui.separator();
        self.line_type_row(work, ui);
    }

    /// What the definition of the drawing is, and what the colours of the lines mean.
    fn rules_legend(&self, doc: &Doc, ui: &mut egui::Ui) {
        if let Some((text, colour)) = self.definition_text(doc) {
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(10.0, 16.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, colour);
                ui.colored_label(colour, text);
            });
            // What the lines' colours on the drawing mean: one text that wraps, a coloured dash each.
            let mut key = egui::text::LayoutJob::default();
            for (colour, words) in [
                (Color32::from_rgb(70, 130, 230), crate::i18n::tr("blue: can still move")),
                (theme::TEXT(), crate::i18n::tr("own colour: held in place")),
                (Color32::from_rgb(220, 70, 60), crate::i18n::tr("red: rules disagree")),
            ] {
                key.append("— ", 0.0, egui::TextFormat { font_id: egui::FontId::proportional(11.0), color: colour, ..Default::default() });
                key.append(
                    words,
                    0.0,
                    egui::TextFormat { font_id: egui::FontId::proportional(11.0), color: theme::MUTED(), ..Default::default() },
                );
                key.append("   ", 0.0, egui::TextFormat::default());
            }
            key.wrap.max_width = ui.available_width();
            ui.add(egui::Label::new(key).wrap());
        }
    }

    /// What to do next, drawn large where it can't be missed, or the note on what went wrong.
    fn rules_prompt(&self, ui: &mut egui::Ui, f: &XformForm) {
        let prompt = match (f.smart, f.constraint) {
            (true, _) if self.picks.is_empty() => {
                crate::i18n::tr("Click a line or a circle, or two things to measure between.").to_string()
            }
            (true, _) => crate::i18n::tr("Click empty sheet for this one, or a second thing.").to_string(),
            (false, Some(kind)) => kind.prompt().to_string(),
            _ if self.picks.is_empty() => {
                crate::i18n::tr("Click things on the sheet, or drag them to see what can still move. The rules that fit stay lit.")
                    .to_string()
            }
            _ => tn!(
                self.picks.len(),
                "{} picked. Choose a rule, or click empty sheet to start over.",
                "{} picked. Choose a rule, or click empty sheet to start over.",
                self.picks.len()
            ),
        };
        let pic = match (f.smart, f.constraint) {
            (true, _) => match f.dim_mode {
                DimMode::Horizontal => Pic::DimHorizontal,
                DimMode::Vertical => Pic::DimVertical,
                _ => Pic::DimAlong,
            },
            (false, Some(kind)) => Pic::Icon(relation_icon(kind)),
            _ => Pic::Icon(Icon::Select),
        };
        match self.note.clone() {
            Some(note) => {
                egui::Frame::new().fill(Color32::from_rgb(92, 44, 40)).corner_radius(6).inner_margin(egui::Margin::symmetric(7, 5)).show(
                    ui,
                    |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(egui::RichText::new(note).size(12.0));
                    },
                );
            }
            None => explain(ui, pic, &prompt),
        }
    }

    /// The Measure part: the Smart Dimension button and how it measures.
    fn smart_dimension_tool(&mut self, ui: &mut egui::Ui, f: &mut XformForm) {
        icon_caps(ui, Icon::RDimension, crate::i18n::tr("Measure"));
        {
            let wide = ui.available_width();
            let (r, response) = ui.allocate_exact_size(vec2(wide, 28.0), egui::Sense::click());
            let fill = if f.smart {
                theme::ACCENT_SOFT()
            } else if response.hovered() {
                theme::BUTTON_HOVER()
            } else {
                theme::BUTTON()
            };
            ui.painter().rect(
                r,
                6.0,
                fill,
                egui::Stroke::new(1.0, if f.smart { theme::ACCENT } else { Color32::TRANSPARENT }),
                egui::StrokeKind::Inside,
            );
            icons::paint(ui.painter(), egui::Rect::from_min_size(r.min + vec2(7.0, 6.0), vec2(16.0, 16.0)), Icon::Dimension, true);
            ui.painter().text(
                egui::pos2(r.min.x + 30.0, r.center().y),
                egui::Align2::LEFT_CENTER,
                crate::i18n::tr("Smart Dimension"),
                egui::FontId::proportional(12.5),
                theme::TEXT(),
            );
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, f.smart, crate::i18n::tr("Smart Dimension")));
            if response
                .on_hover_text(crate::i18n::tr(
                    "Line: length. Circle: diameter. Two points: distance. Two lines: angle, or their gap Up or Across.",
                ))
                .clicked()
            {
                f.smart = !f.smart;
                f.constraint = None;
                self.picks.clear();
                self.note = None;
            }
            if f.smart {
                let at = match f.dim_mode {
                    DimMode::Vertical => 1,
                    DimMode::Horizontal => 2,
                    _ => 0,
                };
                if let Some(k) = pictured_pills(
                    ui,
                    &[
                        (Some(Pic::DimAlong), crate::i18n::tr("Along")),
                        (Some(Pic::DimVertical), crate::i18n::tr("Up")),
                        (Some(Pic::DimHorizontal), crate::i18n::tr("Across")),
                    ],
                    at,
                ) {
                    f.dim_mode = [DimMode::Smart, DimMode::Vertical, DimMode::Horizontal][k];
                }
            }
        }
    }

    /// The relations as tiles with their pictures: a click picks one to draw, or applies it to what is picked.
    fn relation_tiles(&mut self, work: &mut Work, ui: &mut egui::Ui, f: &mut XformForm) {
        let mut apply: Option<(Kind, Vec<Elem>)> = None;
        icon_caps(ui, Icon::Constraint, crate::i18n::tr("Keep in place"));
        {
            let half = ((ui.available_width() - 4.0) / 2.0).floor();
            let kinds: Vec<Kind> = RELATIONS.into_iter().chain([Kind::Angle]).collect();
            for pair in kinds.chunks(2) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for kind in pair {
                        if let Some(items) = self.relation_tile(ui, f, *kind, half) {
                            apply = Some((*kind, items));
                        }
                    }
                });
            }
            if f.constraint.is_some() && worded_button(ui, true, Icon::Select, crate::i18n::tr("Stop this relation")).clicked() {
                f.constraint = None;
                self.picks.clear();
            }
        }
        if let Some((kind, items)) = apply {
            self.picks.clear();
            // An angle is a value: its box opens to type it.
            if self.add_constraint(work, kind, &items) && kind.has_value() && work.doc.constraints.last().is_some_and(|c| !c.driven) {
                let i = work.doc.constraints.len() - 1;
                self.dim.open_dimension(work, i);
                self.dim.just_made = true;
            }
        }
    }

    /// One relation's tile, `half` wide. A click on it chooses the relation to draw; when what is
    /// picked already fits it, the click gives those elements back, to make the rule at once.
    fn relation_tile(&mut self, ui: &mut egui::Ui, f: &mut XformForm, kind: Kind, half: f32) -> Option<Vec<Elem>> {
        let fits = kind.arrange(&self.picks);
        let usable = self.picks.is_empty() || fits.is_some();
        let chosen = f.constraint == Some(kind);
        let (r, response) = ui.allocate_exact_size(vec2(half, 26.0), if usable { egui::Sense::click() } else { egui::Sense::hover() });
        let fill = if chosen {
            theme::ACCENT_SOFT()
        } else if usable && response.hovered() {
            theme::BUTTON_HOVER()
        } else {
            theme::BUTTON()
        };
        ui.painter().rect(
            r,
            6.0,
            fill,
            egui::Stroke::new(1.0, if chosen { theme::ACCENT } else { Color32::TRANSPARENT }),
            egui::StrokeKind::Inside,
        );
        icons::paint(ui.painter(), egui::Rect::from_min_size(r.min + vec2(5.0, 5.0), vec2(16.0, 16.0)), relation_icon(kind), usable);
        let colour = if usable { theme::TEXT() } else { theme::MUTED() };
        // A long name gets a smaller letter rather than a second line.
        let mut size = 12.0;
        let mut text = ui.painter().layout_no_wrap(kind.name().to_string(), egui::FontId::proportional(size), colour);
        while text.size().x > half - 29.0 && size > 9.0 {
            size -= 0.5;
            text = ui.painter().layout_no_wrap(kind.name().to_string(), egui::FontId::proportional(size), colour);
        }
        ui.painter().galley(egui::pos2(r.min.x + 25.0, r.center().y - text.size().y / 2.0), text, colour);
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, usable, chosen, kind.name()));
        let response = response.on_hover_text(kind.prompt());
        if response.clicked() {
            self.note = None;
            match fits {
                Some(items) if !self.picks.is_empty() => return Some(items),
                _ => {
                    f.constraint = Some(kind);
                    f.smart = false;
                    self.picks.clear();
                }
            }
        }
        None
    }

    /// The button for the list of rules, the eye that shows them on the sheet, and the warning when they disagree.
    fn rules_list_row(&mut self, doc: &Doc, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let count = doc.constraints.iter().filter(|c| c.kind != Kind::Keep).count();
            let label = tf!("Rules in this drawing ({})...", count);
            if worded_button(ui, true, Icon::Validate, &label)
                .on_hover_text(crate::i18n::tr("The list of the rules made: what each ties, their values, and removing them."))
                .clicked()
            {
                self.open = !self.open;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let icon = if self.shown { Icon::Eye } else { Icon::EyeOff };
                let (r, response) = ui.allocate_exact_size(vec2(22.0, 20.0), egui::Sense::click());
                icons::paint(ui.painter(), r.shrink(2.0), icon, true);
                crate::ui::label_widget(&response, crate::i18n::tr("Show the rules on the sheet"));
                if response.on_hover_text(crate::i18n::tr("Show the rules on the sheet")).clicked() {
                    self.shown = !self.shown;
                }
            });
        });
        if self.conflict {
            ui.colored_label(theme::ERROR, crate::i18n::tr("These rules can't all be met."));
        }
    }

    /// The line kinds, and drawing new shapes as construction.
    fn line_type_row(&self, work: &mut Work, ui: &mut egui::Ui) {
        icon_caps(ui, Icon::RConstruction, crate::i18n::tr("Line Type"));
        let some = !self.picks.is_empty() || !work.selection.shapes.is_empty();
        ui.horizontal(|ui| {
            ui.add_enabled_ui(some, |ui| {
                if pic_button(ui, Pic::LineSolid, crate::i18n::tr("Normal")).clicked() {
                    self.set_construction(work, false);
                }
                if pic_button(ui, Pic::LineDashed, crate::i18n::tr("Construction"))
                    .on_hover_text(crate::i18n::tr("Construction lines guide the drawing and are never cut."))
                    .clicked()
                {
                    self.set_construction(work, true);
                }
            });
        });
        ui.checkbox(&mut work.doc.new_construction, crate::i18n::tr("Draw new shapes as construction"));
    }
}
