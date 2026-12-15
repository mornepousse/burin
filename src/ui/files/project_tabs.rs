//! Several projects open at once, one tab each: keeping the one on the screen when another comes,
//! going from one to another, closing one, and the row of tabs under the menus.

use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::theme;
use egui::{RichText, Ui};
use std::sync::Arc;

/// What was clicked in the row of tabs.
pub(in crate::ui) enum TabClick {
    /// This tab's project comes on the screen.
    Show(usize),
    /// This tab's cross: its project is closed, once asked about.
    Close(usize),
    /// « + »: another project is opened beside these.
    OpenAnother,
}

impl ProjectFiles {
    /// Before another project takes the screen: the one there goes in its tab, as it is, changes
    /// and undo included. A blank project is simply replaced.
    pub(in crate::ui) fn keep_in_a_tab(&mut self, work: &mut Work) {
        if !worth_a_tab(work) {
            return;
        }
        let leaving = Parked { work: std::mem::take(work), came_from: self.came_from.take() };
        self.open.park_for_another(leaving);
    }

    /// Brings the project of this tab on the screen, the one there going back in its own tab.
    /// False when it was already there.
    pub(in crate::ui) fn bring_tab(&mut self, tab: usize, work: &mut Work) -> bool {
        let leaving = Box::new(Parked { work: std::mem::take(work), came_from: self.came_from.take() });
        let (coming, came) = match self.open.swap(tab, leaving) {
            Ok(coming) => (coming, true),
            Err(back) => (back, false),
        };
        *work = coming.work;
        self.came_from = coming.came_from;
        came
    }

    /// Drops the tab on the screen; the one beside it comes. False when it was the last.
    pub(in crate::ui) fn drop_tab_here(&mut self, work: &mut Work) -> bool {
        let Some(coming) = self.open.close_here() else { return false };
        *work = coming.work;
        self.came_from = coming.came_from;
        true
    }

    /// The row of tabs, one per open project: a click brings it, its cross closes it, a dot says
    /// it has changes not saved, and « + » opens another.
    pub(in crate::ui) fn tab_row(&self, work: &Work, ui: &mut Ui) -> Option<TabClick> {
        let mut click = None;
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for tab in 0..self.open.count() {
                let here = tab == self.open.here();
                let (name, unsaved) = match (here, self.open.parked(tab)) {
                    (true, _) => (tab_name(work, self.came_from.as_deref()), work.has_unsaved_work()),
                    (false, Some(p)) => (tab_name(&p.work, p.came_from.as_deref()), p.work.has_unsaved_work()),
                    (false, None) => continue,
                };
                let words = if unsaved { format!("{name} •") } else { name };
                let text =
                    if here { RichText::new(words).strong().color(theme::TEXT()) } else { RichText::new(words).color(theme::MUTED()) };
                if ui.selectable_label(here, text).on_hover_text(tr("Show this project")).clicked() && !here {
                    click = Some(TabClick::Show(tab));
                }
                if ui.small_button("×").on_hover_text(tr("Close this project")).clicked() {
                    click = Some(TabClick::Close(tab));
                }
                ui.add_space(8.0);
            }
            if ui.small_button("+").on_hover_text(tr("Open another project beside these")).clicked() {
                click = Some(TabClick::OpenAnother);
            }
        });
        click
    }
}

impl App {
    /// Another tab's project is on the screen: what was worked out or open for the one before is
    /// dropped; the project keeps its changes, its undo and its file.
    pub(in crate::ui) fn after_tab_change(&mut self) {
        self.work.selection.handles_on = None;
        self.work.model_dirty = true;
        self.shape_windows.missing_fonts = None;
        self.machining.stale.ask = false;
        self.machining.recalc = None;
        self.files.import_notice.clear();
        self.model3d.view.surface.job = None;
        self.model3d.view.carve.sim = None;
        self.model3d.view.carve.undo = None;
        self.model3d.view.carve.anim = Anim::default();
        self.drawing.in_hand.form = LeftForm::None;
        self.drawing.in_hand.tool = Tool2::Select;
        self.drawing.view2d.camera.auto_fit = true;
        self.drawing.view2d.camera.rect = egui::Rect::NOTHING;
        self.drawing.measure.line = None;
        self.drawing.distort.envelope = None;
        self.drawing.pictures.trace_preview = Arc::new(Vec::new());
        self.drawing.pictures.active = 0;
        self.model3d.view.bump_surface();
        self.layout.screen = Screen::Work;
    }
}

/// Whether a project is worth a tab of its own when another is opened: it has a file, changes,
/// or something in it.
fn worth_a_tab(work: &Work) -> bool {
    let d = &work.doc;
    work.path.is_some()
        || work.dirty
        || !(d.vectors.is_empty() && d.toolpaths.is_empty() && d.components.is_empty() && d.bitmaps.is_empty())
}

/// The name a tab shows: the project's file name, the file it came from, or "New project".
fn tab_name(work: &Work, came_from: Option<&str>) -> String {
    let named = work.path.as_deref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned());
    named.or_else(|| came_from.map(str::to_string)).unwrap_or_else(|| tr("New project").to_string())
}
