//! The menu bar, and the small things only it starts.

use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::keys::{Action, Keys};
use egui::Ui;

pub(super) mod canvas;
mod edit;
mod file;
pub(super) mod help;
mod model;
#[cfg(test)]
mod tests;
mod toolpaths;
mod view;

/// How wide the right-click menu's rows are, so their keys line up on the right.
const MENU_WIDTH: f32 = 300.0;
/// How far above the window's bottom edge a menu's list stops, in points.
const MENU_EDGE: f32 = 8.0;

impl App {
    /// The menus, in order.
    pub(super) fn main_menus(&mut self, ui: &mut Ui, work: bool) {
        scrolling_menu(ui, tr("File"), |ui| self.file_menu(ui, work));
        // With no job open: the tools and post processors, kept for every job.
        if !work {
            scrolling_menu(ui, tr("Toolpaths"), |ui| {
                if entry(ui, "Tool Database...", true, None) {
                    self.machining.tool_list.open_tool_list(&self.work.doc, None);
                }
                if entry(ui, "Install Post Processor...", true, None) {
                    if let Some(files) = crate::platform::FileDialog::new().add_filter(tr("Post processor"), &["pp"]).pick_files() {
                        self.machining.machine_files.report_loaded_posts(&mut self.work.notices, files);
                    }
                }
            });
        }
        if work {
            scrolling_menu(ui, tr("Edit"), |ui| self.edit_menu(ui));
            scrolling_menu(ui, tr("Model"), |ui| self.model_menu(ui));
            scrolling_menu(ui, tr("Toolpaths"), |ui| self.toolpaths_menu(ui));
            scrolling_menu(ui, tr("View"), |ui| self.view_menu(ui));
        }
        scrolling_menu(ui, tr("Help"), |ui| help::help_menu(&mut self.help, &mut self.work.notices, ui));
    }
}

/// A menu, or a menu inside one: its entries scroll when they are taller than the room the window
/// leaves below the menu's top, as on a small screen or one scaled up. A menu low down gets half the
/// window at least, and is moved up to show it.
pub(in crate::ui) fn scrolling_menu<R>(ui: &mut Ui, title: &str, entries: impl FnOnce(&mut Ui) -> R) {
    ui.menu_button(title, |ui| {
        let window = ui.ctx().content_rect();
        let room = (window.bottom() - MENU_EDGE - ui.next_widget_position().y).max(window.height() / 2.0);
        // A menu starts at the size of the one before (a guess, the first time): it is given the room
        // first, so the list can grow to it.
        ui.set_max_height(room);
        egui::ScrollArea::vertical().max_height(room).show(ui, entries);
    });
}

pub(super) fn pictured_row(ui: &mut Ui, icon: Icon, label: &'static str, key: &str, enabled: bool) -> bool {
    let font = egui::FontId::proportional(13.0);
    let colour = if enabled { crate::ui::theme::TEXT() } else { crate::ui::theme::MUTED() };
    let words = ui.painter().layout_no_wrap(label.to_string(), font.clone(), colour);
    let shortcut = ui.painter().layout_no_wrap(key.to_string(), egui::FontId::proportional(11.5), crate::ui::theme::MUTED());
    let width = (30.0 + words.size().x + 24.0 + shortcut.size().x + 8.0).max(MENU_WIDTH);
    let (r, resp) = ui.allocate_exact_size(egui::vec2(width, 24.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    if enabled && resp.hovered() {
        ui.painter().rect_filled(r, 5.0, crate::ui::theme::BUTTON_HOVER());
    }
    crate::ui::icons::paint(ui.painter(), egui::Rect::from_min_size(r.min + egui::vec2(6.0, 4.0), egui::vec2(16.0, 16.0)), icon, enabled);
    ui.painter().galley(egui::pos2(r.min.x + 30.0, r.center().y - words.size().y / 2.0), words, colour);
    ui.painter().galley(
        egui::pos2(r.max.x - 8.0 - shortcut.size().x, r.center().y - shortcut.size().y / 2.0),
        shortcut,
        crate::ui::theme::MUTED(),
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    if resp.clicked() {
        crate::ui::crash::note(label);
        ui.close();
        true
    } else {
        false
    }
}

/// An entry that does something, its key (if it has one) written on the right of its line, as
/// menus show them (the person asked for it).
/// A key's text may go on with a hint on the next lines: the key goes on the line, the hint shows
/// when the pointer rests on the entry.
fn entry(ui: &mut Ui, label: &'static str, enabled: bool, key: Option<String>) -> bool {
    let key = key.unwrap_or_default();
    let (key, hint) = key.split_once('\n').map_or((key.as_str(), ""), |(k, h)| (k, h));
    let button = if key.is_empty() { egui::Button::new(tr(label)) } else { egui::Button::new(tr(label)).shortcut_text(key) };
    let response = ui.add_enabled(enabled, button);
    // Named by its words alone: the key written on its line isn't part of its name.
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tr(label)));
    let response = if hint.is_empty() { response } else { response.on_hover_text(hint).on_disabled_hover_text(hint) };
    if response.clicked() {
        crate::ui::crash::note(label);
        ui.close();
        true
    } else {
        false
    }
}

/// A row of the right-click menu: its picture, its words, and its key on the right. Picked, it
/// counts as its key pressed (`forced_action`), so it does exactly what the key does.
fn action_row(ui: &mut Ui, keys: &Keys, icon: Icon, action: Action, enabled: bool) -> bool {
    let key = if keys.get(action).is_some() { keys.text(action) } else { String::new() };
    pictured_row(ui, icon, crate::ui::keys::action_name(action), &key, enabled)
}

/// An entry that Burin doesn't do yet. It stays in its place, greyed.
fn later(ui: &mut Ui, label: &'static str) {
    ui.add_enabled(false, egui::Button::new(tr(label))).on_disabled_hover_text(tr("Not in this version"));
}
