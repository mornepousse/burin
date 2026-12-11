//! `WindowLayout`: what shows where in the window.

use super::{load_folded, LeftTab, Persona, Screen, Tiling};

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
    pub side_panels: crate::ui::side_panels::SidePanels,
    /// The panel sections folded away, by title.
    pub folded: Vec<String>,
    /// The 3D view shows, rather than the drawing.
    pub view3d: bool,
    /// Both views shown at once, and how.
    pub tiled: Option<Tiling>,
    /// Where the view is in the window.
    pub view_rect: egui::Rect,
    /// What the views show of toolpaths, the block and the model.
    pub shown: crate::ui::model::viewprefs::ShownState,
}

impl Default for WindowLayout {
    fn default() -> Self {
        WindowLayout {
            screen: Screen::Start,
            // The tests see both sides at once, as most were written that way.
            persona: if cfg!(test) { Persona::Both } else { Persona::Design },
            persona_seen: (0, 0),
            left_tab: LeftTab::Drawing,
            left_open: true,
            side_panels: crate::ui::side_panels::SidePanels::load(),
            folded: load_folded(),
            view3d: false,
            tiled: None,
            view_rect: egui::Rect::NOTHING,
            shown: Default::default(),
        }
    }
}
