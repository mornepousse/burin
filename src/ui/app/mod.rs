//! The program's state: `App`, and the objects it is made of, each in the file named after it. What
//! else it is made of lives in the files re-exported here, so every path through `crate::ui::app`
//! keeps working.

pub(super) use crate::ui::app_state::*;
pub(super) use crate::ui::form_types::*;
pub(super) use crate::ui::settings_io::*;
// Nothing names these through `crate::ui::app` in the program today (the tests do); they stay so that
// every path that once worked still does.
#[allow(unused_imports)]
pub(super) use crate::ui::drawing::selection_edit::*;
#[allow(unused_imports)]
pub(super) use crate::ui::files::project_io::*;

pub(super) use clipboard::Clipboard;
pub(super) use drawing_board::DrawingBoard;
pub(super) use machining::Machining;
pub(super) use model3d::Model3d;
pub(super) use notices::Notices;
pub(super) use project_files::ProjectFiles;
pub(super) use selection::Selection;
pub(super) use shape_forms::ShapeForms;
pub(super) use shape_windows::ShapeWindows;
pub(super) use work::Work;

mod clipboard;
mod drawing_board;
mod machining;
mod model3d;
mod notices;
mod project_files;
mod selection;
mod shape_forms;
mod shape_windows;
mod work;

/// The program running. Each part of it is an object of its own below; what `App` does itself is
/// what needs several of them: a whole frame, menus, keys, opening and closing a project.
pub(super) struct App {
    /// The project being worked on, what is chosen in it, and what Burin has to say.
    pub work: Work,
    /// The 2D view, the tool in hand and the form on the left.
    pub drawing: DrawingBoard,
    /// The shapes copied, and the computer's clipboard.
    pub clipboard: Clipboard,
    /// What the forms that make and change shapes remember.
    pub shape_forms: ShapeForms,
    /// The windows about shapes.
    pub shape_windows: ShapeWindows,
    /// The 3D view, shaping and sculpting, the preview of the carving.
    pub model3d: Model3d,
    /// The toolpaths' panel, tools, machines, working toolpaths out.
    pub machining: Machining,
    /// Opening, saving, printing; templates, backups, recovery.
    pub files: ProjectFiles,
    /// The panel sections folded away, by title.
    pub folded: Vec<String>,
    pub screen: Screen,
    pub left_tab: LeftTab,
    pub left_open: bool,
    /// The workspace showing.
    pub persona: Persona,
    /// How wide the side panels are.
    pub side_panels: crate::ui::side_panels::SidePanels,
    /// What the two panels held last frame, to switch workspace when that changes.
    pub persona_seen: (u8, u8),
    /// The command search (Ctrl+K).
    pub palette: crate::ui::palette::PaletteState,
    pub view3d: bool,
    /// Both views shown at once, and how.
    pub tiled: Option<Tiling>,
    /// What the views show of toolpaths, the block and the model.
    pub shown: crate::ui::model::viewprefs::ShownState,
    pub about_open: bool,

    // 2D view

    // Model and preview
    /// The keyboard shortcuts in use, and the window that changes them.
    pub keys: crate::ui::keys::Keys,
    /// The preferences window, and changing a shortcut in it.
    pub prefs: crate::ui::keys::PrefsState,
    pub support_open: bool,
    pub help_open: bool,
    pub help_page: usize,
    /// Telling the author something: the form, and where what it makes goes.
    pub report: crate::ui::feedback::ReportState,
    /// The reports of Burin stopping by itself, and the window that lists them.
    pub crashes: crate::ui::crash::CrashState,
    pub view_rect: egui::Rect,
}

impl Default for App {
    fn default() -> Self {
        App {
            work: Work::default(),
            drawing: DrawingBoard::default(),
            clipboard: Clipboard::default(),
            shape_forms: ShapeForms::default(),
            shape_windows: ShapeWindows::default(),
            model3d: Model3d::default(),
            machining: Machining::default(),
            files: ProjectFiles::default(),
            folded: load_folded(),
            screen: Screen::Start,
            left_tab: LeftTab::Drawing,
            left_open: true,
            // The tests see both sides at once, as most were written that way.
            persona: if cfg!(test) { Persona::Both } else { Persona::Design },
            persona_seen: (0, 0),
            side_panels: crate::ui::side_panels::SidePanels::load(),
            palette: Default::default(),
            view3d: false,
            tiled: None,
            shown: Default::default(),
            about_open: false,
            keys: crate::ui::keys::load(),
            prefs: Default::default(),
            support_open: false,
            help_open: false,
            help_page: 0,
            report: Default::default(),
            crashes: Default::default(),
            view_rect: egui::Rect::NOTHING,
        }
    }
}
