//! The menu bar, the quick actions row, the status bar and the update notice.

use crate::cam::toolpath;
use crate::project::{Doc, Job};
use crate::ui::files::file_actions;
use crate::ui::icons::{self, Icon};
use crate::ui::sheets;
use crate::ui::theme::{self, ACCENT, CARD, LINE, MUTED, TEXT};
use crate::ui::*;
use egui::{pos2, vec2, Align2, Color32, FontId, Frame, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

/// The room one icon button of the quick actions row takes, in points.
const ICON_ROOM: f32 = 29.0;
/// The room a divider between two groups of the quick actions row takes, in points.
const DIVIDER_ROOM: f32 = 15.0;

impl Clipboard {
    /// Cut, Copy, Paste and Select all.
    fn clipboard_buttons(&mut self, work: &mut Work, ui: &mut Ui, some: bool) {
        if icon_button(ui, Icon::Cut, crate::i18n::tr("Cut"), some, false).clicked() {
            self.copy_selected(work);
            work.delete_selected();
        }
        if icon_button(ui, Icon::Copy, crate::i18n::tr("Copy"), some, false).clicked() {
            self.copy_selected(work);
        }
        if icon_button(ui, Icon::Paste, crate::i18n::tr("Paste"), self.held() > 0, false).clicked() {
            self.paste(work);
        }
        if icon_button(ui, Icon::SelectAll, crate::i18n::tr("Select all"), true, false).clicked() {
            work.select_all();
        }
    }
}

impl WindowLayout {
    /// The line at the bottom: what was last done, or what the program is busy with (`busy`), and
    /// where the pointer is.
    pub(super) fn status_bar(&self, work: &Work, drawing: &DrawingBoard, busy: Option<&str>, ui: &Ui) {
        let rect = ui.max_rect();
        let p = ui.painter();
        let font = FontId::proportional(12.0);
        // The status message gives way to the sketch state when the window is narrow.
        let state_width = drawing
            .rules
            .definition_text(&work.doc)
            .map_or(0.0, |(text, colour)| p.layout_no_wrap(text, font.clone(), colour).size().x + 18.0);
        let status_end = (rect.right() - 546.0 - state_width).max(rect.left() + 40.0);
        let status_area = Rect::from_min_max(rect.min, pos2(status_end, rect.bottom()));
        status_line(ui, status_area, &work.notices.status, busy, font.clone());
        let x = rect.right() - 540.0;
        let y = rect.right() - 358.0;
        // The grid's spacing where the size of the selection would go: one or the other.
        if drawing.view2d.grid && !self.view3d && work.selected_bbox().is_none() {
            let unit = work.doc.job.unit();
            p.text(
                pos2(y, rect.center().y),
                Align2::LEFT_CENTER,
                tf!("Grid {} {unit}", toolpath::trim(drawing.view2d.grid_steps().0)),
                font.clone(),
                MUTED(),
            );
        }
        if let Some((text, colour)) = drawing.rules.definition_text(&work.doc) {
            p.text(pos2(x - 12.0, rect.center().y), Align2::RIGHT_CENTER, text, font.clone(), colour);
        }
        let line = Stroke::new(1.0, LINE());
        p.line_segment([pos2(x - 6.0, rect.top()), pos2(x - 6.0, rect.bottom())], line);
        p.line_segment([pos2(y - 6.0, rect.top()), pos2(y - 6.0, rect.bottom())], line);
        if self.drawing_here() {
            if let Some(cursor) = drawing.view2d.cursor {
                let zero = work.doc.job.origin();
                p.text(
                    pos2(x, rect.center().y),
                    Align2::LEFT_CENTER,
                    tf!("X: {}  Y: {}", format!("{:.4}", cursor[0] - zero[0]), format!("{:.4}", cursor[1] - zero[1])),
                    font.clone(),
                    TEXT(),
                );
            }
        }
        if let Some((lo, hi)) = work.selected_bbox() {
            let layer = work
                .doc
                .vectors
                .iter()
                .find(|v| work.selection.shapes.contains(&v.id()))
                .and_then(|v| work.doc.layers.get(v.layer))
                .map_or("", |l| l.name.as_str());
            p.text(
                pos2(y, rect.center().y),
                Align2::LEFT_CENTER,
                tf!("W: {}  H: {}  Layer: {layer}", toolpath::trim(hi[0] - lo[0]), toolpath::trim(hi[1] - lo[1])),
                font,
                TEXT(),
            );
        }
    }
}

impl App {
    pub(super) fn menu_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let w = &mut ui.visuals_mut().widgets;
            w.inactive.bg_stroke = Stroke::NONE;
            w.inactive.weak_bg_fill = Color32::TRANSPARENT;
            let work = self.layout.screen == Screen::Work;
            ui.add_space(2.0);
            bold_sized(ui, "Burin", 14.0, ACCENT);
            ui.add_space(4.0);
            if work && self.layout.persona != Persona::Both {
                self.layout.persona_switch(&mut self.drawing, &mut self.machining, ui);
                ui.add_space(6.0);
            }
            self.main_menus(ui, work);
            if work {
                self.quick_actions(ui);
            }
        });
    }

    /// What is wanted from anywhere: the file, undo, the clipboard, and the job itself.
    fn quick_actions(&mut self, ui: &mut Ui) {
        let some = !self.work.selection.shapes.is_empty();
        // The job's size stays on the far right, however little room is left.
        let job = self.work.doc.job.clone();
        let text = format!(
            "{} \u{d7} {} \u{d7} {} {}",
            toolpath::trim(job.width()),
            toolpath::trim(job.height()),
            toolpath::trim(job.thickness()),
            job.unit()
        );
        let galley = ui.painter().layout_no_wrap(text, FontId::proportional(12.5), TEXT());
        let chip_width = galley.size().x + 44.0;
        let (sheet_chip, compact, sheet_width) = sheet_chip_room(&self.work.doc, ui, chip_width);
        ui.add_space(6.0);
        divider(ui);
        ui.spacing_mut().item_spacing.x = 1.0;
        self.file_and_undo_buttons(ui);
        // Everything from here on is also in the menus, so it can give way on a narrow window.
        let room = ui.available_width() - chip_width - sheet_width - 12.0;
        if room >= 4.0 * ICON_ROOM + DIVIDER_ROOM {
            divider(ui);
            self.clipboard.clipboard_buttons(&mut self.work, ui, some);
        }
        if room >= 6.0 * ICON_ROOM + 2.0 * DIVIDER_ROOM {
            divider(ui);
            self.import_export_buttons(ui);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(6.0);
            self.job_chip(ui, &galley, chip_width, &job);
            if sheet_chip {
                self.sheet_chip(ui, compact);
            }
        });
    }

    /// New, Open and Save, then Undo and Redo.
    fn file_and_undo_buttons(&mut self, ui: &mut Ui) {
        let actions: [(Icon, &str, bool); 3] = [
            (Icon::New, crate::i18n::tr("New"), true),
            (Icon::Open, crate::i18n::tr("Open"), true),
            (Icon::Save, crate::i18n::tr("Save"), true),
        ];
        for (icon, tip, on) in actions {
            if icon_button(ui, icon, tip, on, false).clicked() {
                match icon {
                    Icon::New => self.leave_for(Leave::New),
                    Icon::Open => self.leave_for(Leave::Open),
                    _ => self.files.dialog_save(&mut self.work, false),
                }
            }
        }
        divider(ui);
        if icon_button(ui, Icon::Undo, crate::i18n::tr("Undo"), !self.work.undo.is_empty(), false).clicked() {
            self.do_undo();
        }
        if icon_button(ui, Icon::Redo, crate::i18n::tr("Redo"), !self.work.redo.is_empty(), false).clicked() {
            self.do_redo();
        }
    }

    /// Import and Export.
    fn import_export_buttons(&mut self, ui: &mut Ui) {
        if icon_button(ui, Icon::Import, crate::i18n::tr("Import a file: drawing, picture or 3D model"), true, false).clicked() {
            self.dialog_import();
        }
        if icon_button(ui, Icon::Export, crate::i18n::tr("Export shapes"), true, false).clicked() {
            file_actions::dialog_export(&mut self.work);
        }
    }

    /// The job's size as a chip that opens the job setup.
    fn job_chip(&mut self, ui: &mut Ui, galley: &std::sync::Arc<egui::Galley>, chip_width: f32, job: &Job) {
        let (rect, resp) = ui.allocate_exact_size(vec2(chip_width, 24.0), Sense::click());
        let lit = resp.hovered();
        ui.painter().rect(rect, 12.0, if lit { theme::BUTTON_HOVER() } else { theme::CARD() }, Stroke::NONE, StrokeKind::Inside);
        icons::paint(ui.painter(), Rect::from_center_size(rect.left_center() + vec2(15.0, 0.0), vec2(20.0, 20.0)), Icon::JobSetup, true);
        ui.painter().galley(pos2(rect.left() + 29.0, rect.center().y - galley.size().y / 2.0), galley.clone(), TEXT());
        label_widget(&resp, crate::i18n::tr("Stock & origin..."));
        let tip = tf!("Stock & origin: change the size, thickness, units and origin.\nOrigin: {}", job.datum.label());
        if resp.on_hover_text(tip).clicked() {
            self.open_job_setup();
        }
    }
}

/// A thin upright line between groups of buttons.
fn divider(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(9.0, 22.0), Sense::hover());
    ui.painter().line_segment([r.center_top(), r.center_bottom()], Stroke::new(1.0, LINE()));
}

/// Under the version on the start page: once, whether to look for new versions at start
/// (Burin asks nothing of anyone without a yes); then, when one is out, a link to it.
pub(super) fn update_notice(ui: &mut Ui, width: f32) {
    if !crate::ui::update::available() {
        return;
    }
    crate::ui::update::start(ui.ctx());
    let state = crate::ui::update::state();
    if let Some((version, page)) = state.newer.as_ref().filter(|(v, _)| crate::ui::update::can_install(v)) {
        ui.add_space(8.0);
        ui.vertical_centered(|ui| install_notice(ui, version, page, &state.install));
    } else if let Some((version, page)) = &state.newer {
        ui.add_space(8.0);
        ui.vertical_centered(|ui| {
            let text = tf!("Burin {} is out: download it", version);
            let button = egui::Button::new(RichText::new(text).strong().size(13.0).color(Color32::WHITE))
                .fill(theme::ACCENT)
                .corner_radius(14.0)
                .min_size(vec2(0.0, 28.0));
            let response = ui.add(button);
            if response.clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(page.clone()));
            }
            label_widget(&response, crate::i18n::tr("Opens the new version's page, with what's new and the files to download."));
            response.on_hover_text(crate::i18n::tr("Opens the new version's page, with what's new and the files to download."));
        });
    } else if state.choice.is_none() {
        ui.add_space(8.0);
        Frame::new().fill(CARD()).corner_radius(8).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.label(RichText::new(crate::i18n::tr("Look for a new version each time Burin starts?")).size(12.5));
            ui.label(RichText::new(crate::i18n::tr("Burin then only asks the project's page on GitHub for the latest version's number; nothing about you or your work is sent.")).size(11.0).color(theme::MUTED()));
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::tr("Yes")).clicked() {
                    crate::ui::update::set_choice(true, ui.ctx());
                }
                if ui.button(crate::i18n::tr("No")).clicked() {
                    crate::ui::update::set_choice(false, ui.ctx());
                }
            });
        });
    }
}

/// A newer version this copy can put in place of itself: the button that does it, how it goes, and
/// the page of what's new.
fn install_notice(ui: &mut Ui, version: &str, page: &str, install: &crate::ui::update::Install) {
    use crate::ui::update::Install;
    match install {
        Install::Idle | Install::Failed(_) => {
            let text = tf!("Update to Burin {}", version);
            let button = egui::Button::new(RichText::new(text).strong().size(13.0).color(Color32::WHITE))
                .fill(theme::ACCENT)
                .corner_radius(14.0)
                .min_size(vec2(0.0, 28.0));
            let response = ui.add(button);
            let hint =
                crate::i18n::tr("Downloads it, checks it was signed by the project, and puts it in place of this one for the next start.");
            label_widget(&response, hint);
            if response.on_hover_text(hint).clicked() {
                crate::ui::update::start_install(version, ui.ctx());
            }
        }
        Install::Busy => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tf!("Downloading Burin {}...", version));
            });
        }
        Install::Done(done) => {
            ui.label(
                RichText::new(tf!("Burin {} is in place: it opens the next time you start Burin.", done)).strong().color(theme::ACCENT),
            );
        }
    }
    if let Install::Failed(why) = install {
        ui.label(RichText::new(why).size(11.5).color(theme::ERROR));
    }
    if ui.link(crate::i18n::tr("What's new")).clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(page.to_string()));
    }
}

/// The sheet chip beside the job's, as wide as the sheet's name; only its number when room is short.
/// Too narrow even for that, it gives way: the tabs under the view still show the sheets.
/// Returns whether it shows, whether with its number only, and its width.
fn sheet_chip_room(doc: &Doc, ui: &Ui, chip_width: f32) -> (bool, bool, f32) {
    let width_of = |compact: bool| {
        ui.painter().layout_no_wrap(sheets::sheet_chip_label(doc, compact), FontId::proportional(12.5), TEXT()).size().x + 52.0
    };
    let spare = ui.available_width() - chip_width - (5.0 * 29.0 + 2.0 * 15.0 + 20.0);
    let (full_width, small_width) = (width_of(false), width_of(true));
    if spare >= full_width {
        (true, false, full_width)
    } else if spare >= small_width {
        (true, true, small_width)
    } else {
        (false, true, 0.0)
    }
}

/// The left of the bottom line: what was last done, or with a turning wheel what the program is busy
/// with, so that a wait doesn't look like a freeze.
fn status_line(ui: &Ui, area: Rect, status: &str, busy: Option<&str>, font: FontId) {
    let painter = ui.painter().with_clip_rect(area);
    let middle = area.left_center();
    match busy {
        Some(what) => {
            let side = 14.0;
            let wheel = Rect::from_center_size(middle + vec2(2.0 + side / 2.0, 0.0), vec2(side, side));
            egui::Spinner::new().size(side).color(ACCENT).paint_at(ui, wheel);
            painter.text(middle + vec2(side + 8.0, 0.0), Align2::LEFT_CENTER, what, font, ACCENT);
        }
        None => {
            painter.text(middle + vec2(2.0, 0.0), Align2::LEFT_CENTER, status, font, TEXT());
        }
    }
}
