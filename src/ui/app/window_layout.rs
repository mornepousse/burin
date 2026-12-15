//! `WindowLayout`: what shows where in the window.

use super::{load_folded, LeftTab, Persona, Screen, Tiling};
use crate::ui::model::viewprefs::{ShownState, ViewPrefs};
use crate::ui::side_panels::SidePanels;

/// What shows where in the window: which screen, which workspace, which panels are open and how wide,
/// whether the drawing or the 3D view is seen, and what the views show. It knows no other part.
pub(in crate::ui) struct WindowLayout {
    /// The start screen, or the project.
    pub screen: Screen,
    /// The workspace showing.
    pub persona: Persona,
    /// What the two panels held last frame, to switch workspace when that changes.
    pub persona_seen: (u8, u8),
    /// The tab of the left panel.
    pub left_tab: LeftTab,
    /// The left panel is open.
    pub left_open: bool,
    /// How wide the side panels are.
    pub side_panels: SidePanels,
    /// The panel sections folded away, by title.
    pub folded: Vec<String>,
    /// The 3D view shows, rather than the drawing.
    pub view3d: bool,
    /// Both views shown at once, and how.
    pub tiled: Option<Tiling>,
    /// Where the view is in the window.
    pub view_rect: egui::Rect,
    /// What the views show of toolpaths, the block and the model.
    pub shown: ShownState,
    /// The picture at the foot of the left panel, once it has been drawn.
    pub ornament: Option<egui::TextureHandle>,
}

impl Default for WindowLayout {
    fn default() -> Self {
        WindowLayout {
            screen: Screen::Start,
            // The tests see both sides at once, as most were written that way.
            persona: Persona::Design,
            persona_seen: (0, 0),
            left_tab: LeftTab::Drawing,
            left_open: true,
            side_panels: SidePanels::load(),
            folded: load_folded(),
            view3d: false,
            tiled: None,
            view_rect: egui::Rect::NOTHING,
            shown: Default::default(),
            ornament: None,
        }
    }
}

impl WindowLayout {
    /// Whether the drawing is worked on in the view in use: the 2D one, or the 3D one when asked for.
    pub(in crate::ui) fn drawing_here(&self) -> bool {
        !self.view3d || self.shown.drawing3d
    }

    /// Goes to a view the drawing can be worked on in.
    pub(in crate::ui) fn show_drawing(&mut self) {
        if !self.drawing_here() {
            self.view3d = false;
        }
    }

    /// Where the windows that open at the top left of the view go: just right of the left panel, so
    /// they never cover it (their left edge, top).
    pub(in crate::ui) fn beside_left_panel(&self, ctx: &egui::Context) -> egui::Pos2 {
        let view = self.view_rect;
        if view.is_positive() && view.is_finite() {
            view.left_top() + egui::vec2(12.0, 10.0)
        } else {
            ctx.content_rect().left_top() + egui::vec2(330.0, 90.0)
        }
    }

    /// The 3D view's choices that are kept between sessions.
    pub(in crate::ui) fn view_prefs(&self) -> ViewPrefs {
        ViewPrefs {
            draw_origin: self.shown.origin,
            draw_block: self.shown.block,
            shaded_background: self.shown.shaded_background,
            flat: self.shown.flat,
            drawing3d: self.shown.drawing3d,
            live_help: self.shown.live_help,
        }
    }
}
