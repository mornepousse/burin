//! `DrawingCheck`: the search for repeated points, duplicated lines and crossings, its form, and the fix for the first.

use crate::project::shapes::{issues, Issue, IssueKind};
use crate::project::Vector;
use crate::ui::app::*;
use crate::ui::drawing::constraints::RulesState;
use crate::ui::icons::Icon;
use crate::ui::{card, draw_pic, explain, theme, worded_button, Pic};
use egui::{vec2, RichText, Sense, Ui};

/// What the search for trouble in the shapes has found.
#[derive(Default)]
pub(in crate::ui) struct DrawingCheck {
    issues: Vec<Issue>,
}

impl DrawingCheck {
    /// What was found, the last time it was looked for.
    pub(in crate::ui) fn found(&self) -> &[Issue] {
        &self.issues
    }

    /// How many of a kind were found.
    fn count(&self, kind: IssueKind) -> usize {
        self.issues.iter().filter(|i| i.kind == kind).count()
    }

    /// Forgets what was found.
    pub(in crate::ui) fn clear(&mut self) {
        self.issues.clear();
    }

    /// Looks for repeated points, duplicated lines and crossings.
    pub(in crate::ui) fn validate(&mut self, work: &mut Work) {
        let scope: Vec<&Vector> = if work.selection.shapes.is_empty() {
            work.doc.vectors.iter().filter(|v| work.doc.sight().shows(v)).collect()
        } else {
            work.chosen_vectors().collect()
        };
        let issues = issues(&scope, work.doc.job.width().max(work.doc.job.height()) * 1e-5);
        work.notices.status = tn!(issues.len(), "Found {} issue.", "Found {} issues.", issues.len());
        self.issues = issues;
    }

    pub(in crate::ui) fn fix_zero_length(&mut self, work: &mut Work, rules: &mut RulesState) {
        rules.keep(work, drop_repeated_points);
        self.issues.retain(|i| i.kind != IssueKind::ZeroLength);
    }

    /// The settings of Xform::Validate.
    pub(in crate::ui::drawing) fn xform_validate(
        &mut self,
        work: &mut Work,
        rules: &mut RulesState,
        ui: &mut Ui,
        apply_label: &mut Option<&'static str>,
    ) {
        *apply_label = None;
        let zero = self.count(IssueKind::ZeroLength);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            explain(
                ui,
                Pic::Icon(Icon::Validate),
                crate::i18n::tr("Looks for what would trouble a toolpath. With nothing selected, it looks at every visible shape."),
            );
            for (name, what, colour, kind, pic) in [
                (
                    crate::i18n::tr("Zero-length"),
                    crate::i18n::tr("a span with no length"),
                    theme::RAPID,
                    IssueKind::ZeroLength,
                    Pic::IssueZero,
                ),
                (
                    crate::i18n::tr("Overlaps"),
                    crate::i18n::tr("lines lying on each other"),
                    theme::WARNING,
                    IssueKind::Overlap,
                    Pic::IssueOverlap,
                ),
                (
                    crate::i18n::tr("Intersections"),
                    crate::i18n::tr("a shape crossing itself or another"),
                    theme::CUT,
                    IssueKind::Intersection,
                    Pic::IssueCross,
                ),
            ] {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                    ui.painter().rect_filled(r, 6.0, theme::CARD());
                    draw_pic(ui.painter(), r.shrink(4.0), pic, colour);
                    let n = self.count(kind);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new(format!("{name}: {n}")).strong());
                        ui.label(RichText::new(what).size(11.0).color(theme::MUTED()));
                    });
                });
            }
            if worded_button(ui, true, Icon::Validate, crate::i18n::tr("Look for problems")).clicked() {
                self.validate(work);
            }
            if worded_button(ui, zero > 0, Icon::Delete, crate::i18n::tr("Remove the spans with no length")).clicked() {
                self.fix_zero_length(work, rules);
            }
        });
    }
}

fn drop_repeated_points(work: &mut Work) {
    work.checkpoint();
    work.doc.vectors.drop_repeated_points(&work.doc.job);
}
