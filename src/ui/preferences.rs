//! The preferences window.

use crate::ui::icons::{self, Icon};
use crate::ui::keys::Shortcut;
use crate::ui::theme::{self, ACCENT, CARD, LINE, MUTED, TEXT};
use crate::ui::*;
use egui::{pos2, vec2, Align2, Color32, FontId, Frame, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

impl App {
    /// Choosing the language and the keys. The list waits for a key while one is being changed.
    pub(super) fn preferences_window(&mut self, ctx: &egui::Context) {
        if !self.help.prefs.open {
            return;
        }
        self.take_pressed_key(ctx);
        let mut open = true;
        // Burin's own layout: the language and look as pictures to pick, then the keys grouped
        // under their icons, each key drawn as a key cap.
        egui::Window::new(crate::i18n::tr("Preferences"))
            .id(egui::Id::unique("preferences"))
            .open(&mut open)
            .collapsible(false)
            .default_width(480.0)
            .default_height(680.0)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| self.preferences_body(ui));
        if !open {
            self.help.prefs.open = false;
            self.help.prefs.waiting = None;
            self.help.prefs.note.clear();
        }
    }

    /// The key pressed while a shortcut waits for its new one: taken, refused with a note, or cancelled.
    fn take_pressed_key(&mut self, ctx: &egui::Context) {
        if let Some(action) = self.help.prefs.waiting {
            if let Some(key) = ctx.input(Shortcut::pressed_now) {
                if key.key == egui::Key::Escape {
                    self.help.prefs.waiting = None;
                    self.help.prefs.note.clear();
                } else if crate::ui::keys::reserved(key.key) {
                    self.help.prefs.note = tf!("{} can't be changed: it already has its own use.", key.text());
                } else if let Some(other) = self.help.keys.taken_by(key, action) {
                    self.help.prefs.note = tf!("{} is already used by: {}", key.text(), crate::ui::keys::action_name(other));
                } else {
                    self.help.keys.set(action, Some(key));
                    self.help.prefs.waiting = None;
                    self.help.prefs.note.clear();
                    crate::ui::keys::save(self.help.keys);
                }
            }
        }
    }

    /// What the window holds, from top to bottom.
    fn preferences_body(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 6.0;
        self.language_and_look(ui);
        if crate::ui::update::available() {
            ui.separator();
            let mut look = crate::ui::update::state().choice == Some(true);
            if ui.checkbox(&mut look, crate::i18n::tr("Look for a new version each time Burin starts")).changed() {
                crate::ui::update::set_choice(look, ui.ctx());
            }
        }
        if !crate::platform::WEB {
            ui.separator();
            egui::CollapsingHeader::new(RichText::new(crate::i18n::tr("Folders of the file boxes")).strong().size(13.5))
                .id_salt("folders")
                .default_open(cfg!(test))
                .show(ui, |ui| self.folder_choices(ui));
        }
        ui.separator();
        self.shortcut_finder(ui);
        let filter = self.help.prefs.filter.trim().to_lowercase();
        egui::ScrollArea::vertical()
            .max_height(ui.available_height() - 74.0)
            .auto_shrink([false, false])
            .show(ui, |ui| self.shortcut_sections(ui, &filter));
        ui.separator();
        ui.label(RichText::new(crate::i18n::tr("These keys can't be changed: the arrows move the selection, Escape cancels, Enter finishes a line, and Space starts a new one.")).size(11.5).color(MUTED()));
        if worded_button(ui, true, Icon::Undo, crate::i18n::tr("Restore Default Keys")).clicked() {
            self.help.keys = crate::ui::keys::Keys::default();
            self.help.prefs.waiting = None;
            self.help.prefs.note.clear();
            crate::ui::keys::save(self.help.keys);
        }
    }

    /// The language and the look, side by side, as pictures to pick.
    fn language_and_look(&mut self, ui: &mut Ui) {
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            heading(ui, Icon::Text, crate::i18n::tr("Language"));
            let langs: Vec<crate::i18n::Lang> = crate::i18n::Lang::all().collect();
            let names: Vec<&str> = langs.iter().map(|l| l.name()).collect();
            let at = langs.iter().position(|l| *l == crate::i18n::language()).unwrap_or(0);
            if let Some(k) = pills(ui, &names, at) {
                if langs[k] != crate::i18n::language() {
                    crate::set_language(langs[k]);
                    crate::ui::keys::save(self.help.keys);
                }
            }
            let ui = &mut cols[1];
            // The dark look, or the light "workshop" one: warm paper, wood and ink.
            heading(ui, Icon::Eye, crate::i18n::tr("Look"));
            ui.horizontal(|ui| {
                let light = theme::light();
                for (on, name) in [(false, crate::i18n::tr("Dark")), (true, crate::i18n::tr("Light (workshop)"))] {
                    if look_tile(ui, on, name, light == on).clicked() && light != on {
                        theme::set_light(on);
                        theme::save_look();
                        setup_style(ui.ctx());
                    }
                }
            });
        });
    }

    /// The shortcuts' heading, the box that finds a command, and the note about the key just pressed.
    fn shortcut_finder(&mut self, ui: &mut Ui) {
        heading(ui, Icon::Edit, crate::i18n::tr("Keyboard Shortcuts"));
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
            icons::paint(ui.painter(), r, Icon::ZoomSel, true);
            ui.add(
                egui::TextEdit::singleline(&mut self.help.prefs.filter).hint_text(crate::i18n::tr("Find a command")).desired_width(200.0),
            );
        });
        ui.label(
            RichText::new(crate::i18n::tr("Click a key to change it, then press the new one. Escape cancels.")).size(11.5).color(MUTED()),
        );
        if !self.help.prefs.note.is_empty() {
            ui.label(RichText::new(self.help.prefs.note.as_str()).color(theme::ERROR));
        }
    }

    /// The shortcuts whose command holds `filter`, grouped under their sections.
    fn shortcut_sections(&mut self, ui: &mut Ui, filter: &str) {
        for (section, actions) in crate::ui::keys::SECTIONS {
            let shown: Vec<_> = actions
                .iter()
                .copied()
                .filter(|a| filter.is_empty() || crate::ui::keys::action_name(*a).to_lowercase().contains(filter))
                .collect();
            if shown.is_empty() {
                continue;
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                icons::paint(ui.painter(), r, section_icon(section), true);
                small_caps(ui, crate::i18n::tr(section));
            });
            Frame::new().fill(CARD()).corner_radius(6).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 2.0;
                for action in shown {
                    ui.horizontal(|ui| self.shortcut_row(ui, action));
                }
            });
        }
    }

    /// One command with its key, drawn as a key cap to click, and the bin that removes it.
    fn shortcut_row(&mut self, ui: &mut Ui, action: crate::ui::keys::Action) {
        let name_width = (ui.available_width() - 160.0).max(80.0);
        ui.allocate_ui_with_layout(vec2(name_width, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(name_width);
            ui.add(egui::Label::new(crate::ui::keys::action_name(action)).truncate());
        });
        let waiting = self.help.prefs.waiting == Some(action);
        let text = if waiting { crate::i18n::tr("Press a key...").to_string() } else { self.help.keys.text(action) };
        if key_cap(ui, &text, waiting).clicked() {
            self.help.prefs.waiting = (!waiting).then_some(action);
            self.help.prefs.note.clear();
        }
        let has = self.help.keys.get(action).is_some();
        let (r, response) = ui.allocate_exact_size(vec2(20.0, 20.0), if has { Sense::click() } else { Sense::hover() });
        if has {
            icons::paint(ui.painter(), r.shrink(2.0), Icon::Trash, response.hovered());
        }
        label_widget(&response, crate::i18n::tr("Remove this key"));
        if response.on_hover_text(crate::i18n::tr("Remove this key")).clicked() && has {
            self.help.keys.set(action, None);
            self.help.prefs.waiting = None;
            self.help.prefs.note.clear();
            crate::ui::keys::save(self.help.keys);
        }
    }
}

/// A heading of the window: an icon and a title in bold.
fn heading(ui: &mut Ui, icon: Icon, text: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
        icons::paint(ui.painter(), r, icon, true);
        ui.label(RichText::new(text).strong().size(13.5));
    });
}

/// A key drawn as a key cap: a raised top over a darker edge.
fn key_cap(ui: &mut Ui, text: &str, waiting: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(128.0, 22.0), Sense::click());
    let p = ui.painter();
    let edge = if waiting { ACCENT } else { LINE() };
    if text.is_empty() {
        p.rect_stroke(r.shrink(1.0), 5.0, Stroke::new(1.0, LINE()), StrokeKind::Inside);
        p.text(r.center(), Align2::CENTER_CENTER, "–", FontId::proportional(12.0), MUTED());
    } else {
        p.rect_filled(r, 5.0, edge);
        let top = Rect::from_min_max(r.min, r.max - vec2(0.0, 3.0));
        p.rect(
            top,
            5.0,
            if waiting {
                theme::ACCENT_SOFT()
            } else if resp.hovered() {
                theme::BUTTON_HOVER()
            } else {
                theme::BUTTON()
            },
            Stroke::new(1.0, edge),
            StrokeKind::Inside,
        );
        p.text(top.center(), Align2::CENTER_CENTER, text, FontId::proportional(12.0), TEXT());
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    resp
}

/// A small drawing of the window in the dark or light look, to pick by its look.
fn look_tile(ui: &mut Ui, light: bool, name: &str, chosen: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(96.0, 74.0), Sense::click());
    let p = ui.painter();
    let shot = Rect::from_min_size(r.min + vec2(4.0, 4.0), vec2(r.width() - 8.0, 48.0));
    let (ground, panel, sheet, text) = if light {
        (
            Color32::from_rgb(244, 236, 220),
            Color32::from_rgb(230, 218, 196),
            Color32::from_rgb(255, 252, 245),
            Color32::from_rgb(70, 60, 50),
        )
    } else {
        (Color32::from_rgb(30, 36, 44), Color32::from_rgb(40, 47, 57), Color32::from_rgb(250, 248, 244), Color32::from_rgb(220, 224, 230))
    };
    if chosen {
        p.rect(r, 8.0, theme::ACCENT_SOFT(), Stroke::new(1.5, ACCENT), StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(r, 8.0, theme::BUTTON_HOVER());
    }
    p.rect(shot, 4.0, ground, Stroke::new(1.0, LINE()), StrokeKind::Inside);
    p.rect_filled(Rect::from_min_size(shot.min, vec2(shot.width(), 7.0)), 3.0, panel);
    p.circle_filled(shot.min + vec2(6.0, 3.5), 2.0, ACCENT);
    let side = Rect::from_min_size(shot.min + vec2(2.0, 9.0), vec2(22.0, shot.height() - 11.0));
    p.rect_filled(side, 2.0, panel);
    for k in 0..3 {
        let y = side.top() + 6.0 + k as f32 * 9.0;
        p.line_segment([pos2(side.left() + 4.0, y), pos2(side.right() - 4.0, y)], Stroke::new(1.5, text));
    }
    let page = Rect::from_min_max(pos2(side.right() + 5.0, side.top() + 2.0), shot.max - vec2(5.0, 4.0));
    p.rect_filled(page, 1.0, sheet);
    p.circle_stroke(page.center(), 8.0, Stroke::new(1.2, ACCENT));
    let colour = if chosen { TEXT() } else { MUTED() };
    p.text(pos2(r.center().x, r.bottom() - 10.0), Align2::CENTER_CENTER, name, FontId::proportional(11.5), colour);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, name));
    resp
}
