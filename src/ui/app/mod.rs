//! The program's state: `App`, and the objects it is made of, each in the file named after it. What
//! else it is made of lives in the files re-exported here, so every path through `crate::ui::app`
//! keeps working.

use crate::project::{DrawForm, DrawKind, Vector};
use std::path::PathBuf;

pub(super) use crate::ui::app_state::*;
pub(super) use crate::ui::form_types::*;
pub(super) use crate::ui::settings_io::*;
// Nothing names these through `crate::ui::app` in the program today (the tests do); they stay so that
// every path that once worked still does.
#[allow(unused_imports)]
pub(super) use crate::ui::drawing::selection_edit::*;
#[allow(unused_imports)]
pub(super) use crate::ui::files::project_io::*;

pub(super) use drawing_board::DrawingBoard;
pub(super) use notices::Notices;
pub(super) use selection::Selection;
pub(super) use work::Work;

mod drawing_board;
mod notices;
mod selection;
mod work;

/// The program running. Each part of it is an object of its own below; what `App` does itself is
/// what needs several of them: a whole frame, menus, keys, opening and closing a project.
pub(super) struct App {
    /// The project being worked on, what is chosen in it, and what Burin has to say.
    pub work: Work,
    /// The 2D view, the tool in hand and the form on the left.
    pub drawing: DrawingBoard,
    pub recent: Vec<PathBuf>,
    /// The panel sections folded away, by title.
    pub folded: Vec<String>,
    pub screen: Screen,
    pub left_tab: LeftTab,
    pub right: RightMode,
    pub left_open: bool,
    pub right_open: bool,
    /// The workspace showing.
    pub persona: Persona,
    /// How wide the side panels are.
    pub side_panels: crate::ui::side_panels::SidePanels,
    /// What the two panels held last frame, to switch workspace when that changes.
    pub persona_seen: (u8, u8),
    /// The command search (Ctrl+K).
    pub palette: crate::ui::palette::PaletteState,
    pub project_templates: crate::ui::files::projtemplates::TemplateState,
    /// The text on a curve whose change, still going on, is already a step of undo.
    pub curve_text_kept: Option<u64>,
    pub shape_handles: crate::ui::model::shapeform::ShapeHandles,
    pub replace_below: Option<crate::ui::model::replacebelow::ReplaceBelow>,
    /// The selection's card: an edit under way (one step to undo), and whether width and height go together.
    pub inspector_editing: bool,
    pub inspector_keep_ratio: bool,
    /// Recent projects' small drawings for the start screen, read once each.
    pub thumbs: std::collections::HashMap<PathBuf, Option<crate::ui::thumbs::Thumb>>,
    pub view3d: bool,
    /// Both views shown at once, and how.
    pub tiled: Option<Tiling>,
    /// The last drawing form opened, which Space opens again.
    pub last_draw: Option<DrawKind>,
    pub clipboard: Vec<Vector>,
    /// Text for the computer's clipboard, put there at the end of the frame (`ui/mod.rs`): the copied
    /// shapes as an SVG drawing. Without text there, the window library drops Ctrl+V altogether.
    pub clipboard_out: Option<String>,
    /// What Burin last put on the computer's clipboard, to tell its own copy from another program's.
    pub clipboard_sent: Option<String>,
    /// The tool list's window, and choosing a tool in it.
    pub tool_list: ToolListState,
    /// The post processors: the formats machine files are written in.
    pub posts: PostsState,
    /// The CNC machines kept on this computer.
    pub machines: crate::ui::toolpaths::machines::MachinesState,
    /// How machine files are written.
    pub output: OutputState,
    /// The toolpath list: groups folded away, names being typed, a toolpath being dropped.
    pub tp_list: ToolpathListState,
    /// What the views show of toolpaths, the block and the model.
    pub shown: crate::ui::model::viewprefs::ShownState,
    /// The clipart tab: its folders, and what is in the one chosen.
    pub clipart: ClipartState,
    /// The toolpaths being worked out, while the progress bar is up.
    pub recalc: Option<crate::ui::toolpaths::recalc::Running>,
    /// Files chosen in the web version waiting to be opened, and whether the note saying so has
    /// been shown: the browser has one thread, so it opens them on the frame after the note.
    pub web_opening: Vec<PathBuf>,
    /// Frames the note has been drawn: a window shows on its second.
    pub web_opening_shown: u8,
    /// The parts being built into a SolidCraft design, in the background.
    pub solidcraft_job: Option<std::sync::mpsc::Receiver<Result<PathBuf, String>>>,
    /// A form's Apply that takes a while (an offset): frames left to show "working" before it runs,
    /// so the window says so first (the web version can't draw while it works).
    pub busy_apply: Option<u8>,
    /// Working on one thread, as in a browser: long work waits until its progress is on screen.
    pub one_thread: bool,
    /// Work toolpaths out away from the window. The tests want each result at once.
    pub background_recalc: bool,
    /// New jobs start in millimetres. The tests' numbers are written in inches, so they ask for that.
    pub metric_by_default: bool,
    /// The toolpaths whose shapes or material have changed since they were calculated.
    pub stale: crate::ui::toolpaths::recalc::StaleState,
    /// The Copy with Variables window, while open.
    pub var_copy: Option<crate::ui::drawing::varcopy::VarCopyForm>,
    /// The Missing Fonts window, while open.
    pub missing_fonts: Option<crate::ui::drawing::missingfonts::MissingFonts>,
    pub about_open: bool,
    pub time_open: bool,
    /// The no-go zones' window.
    pub no_go_open: bool,
    /// The windows that work on toolpaths already made: merging, copying, templates.
    pub tp_tools: crate::ui::toolpaths::templates::ToolpathToolsState,
    pub show_advanced: bool,
    /// Waiting for an answer about unsaved work before doing this.
    pub leave: Option<Leave>,

    // 2D view
    /// Radius or Diameter, as last chosen in a circle's form: kept from one circle to the next
    /// (the person's report).
    pub circle_use_dia: bool,
    /// Each kind of shape's form as last left: its sizes and choices come back the next time (the
    /// person: what is kept for circles, for every shape).
    pub draw_memory: Vec<DrawForm>,

    // Model and preview
    /// The carving preview: the carved block, the animation and how it looks.
    pub carve: CarveState,
    /// Sculpting a component, while its form is open.
    pub sculpt: Option<crate::ui::model::sculpt::Sculpt>,
    pub save_preview: Option<PathBuf>,
    pub cam: crate::ui::model::view3d::Camera,
    /// The 3D view's pictures: the last one, the one being made, and how long they take.
    pub surface: crate::ui::model::view3d::SurfaceState,
    /// The keyboard shortcuts in use, and the window that changes them.
    pub keys: crate::ui::keys::Keys,
    /// The preferences window, and changing a shortcut in it.
    pub prefs: crate::ui::keys::PrefsState,
    pub support_open: bool,
    pub help_open: bool,
    /// The 3D model tools' windows, and what each was last set to.
    pub model_tools: crate::ui::model::modeltools::ModelToolsState,
    /// For the screen of known states: the text form's font list opens at once.
    pub open_font_list: Option<String>,
    pub variables_form: Option<crate::ui::variables::VariablesForm>,
    pub print_setup_open: bool,
    /// Kept for the session.
    pub print_setup: crate::ui::files::printing::PrintSetup,
    pub help_page: usize,
    /// Telling the author something: the form, and where what it makes goes.
    pub report: crate::ui::feedback::ReportState,
    /// The reports of Burin stopping by itself, and the window that lists them.
    pub crashes: crate::ui::crash::CrashState,
    /// Where reports and the copy of unsaved work are kept. None in tests and pictures.
    pub data_dir: Option<PathBuf>,
    /// The copy of unsaved work, kept in case Burin stops by itself.
    pub unsaved: crate::ui::files::recovery::RecoveryState,
    pub notes_open: bool,
    /// Earlier versions kept beside each project, and the window that lists them.
    pub backup_settings: crate::ui::files::backups::Settings,
    pub backups_open: bool,
    /// The look over the toolpaths before cutting.
    pub checks: crate::ui::toolpaths::checks::ChecksState,
    /// The Fit Curves window.
    pub curve_fit: crate::ui::drawing::curvefit::CurveFitState,
    /// What there is to say of the files just imported.
    pub import_notice: crate::ui::files::import_notice::ImportNotice,
    /// The codes: their list, their pictures.
    pub codes: crate::ui::drawing::codes::CodesState,
    /// The Plates from Data window, when open.
    pub plates: Option<crate::ui::drawing::plates::PlatesForm>,
    /// The spelling of the text being set.
    pub spelling: crate::ui::drawing::spellcheck::Spelling,
    /// Writing the machine file from a toolpath's cut on, after a stop.
    pub resume: crate::ui::toolpaths::checks::ResumeState,
    pub recent_wanted: Option<PathBuf>,
    /// The picture on the first screen, once it has been shown.
    pub start_logo: Option<(bool, egui::TextureHandle)>,
    /// The one piece the save form is for, if not all of them.
    pub save_piece: Option<u64>,
    /// Whether calculating a toolpath shows it in the 3D view at once.
    pub auto_open_3d: bool,
    pub view_rect: egui::Rect,
}

impl Default for App {
    fn default() -> Self {
        App {
            work: Work::default(),
            drawing: DrawingBoard::default(),
            leave: None,
            recent: load_recent(),
            folded: load_folded(),
            screen: Screen::Start,
            left_tab: LeftTab::Drawing,
            right: RightMode::List,
            left_open: true,
            right_open: false,
            // The tests see both sides at once, as most were written that way.
            persona: if cfg!(test) { Persona::Both } else { Persona::Design },
            persona_seen: (0, 0),
            side_panels: crate::ui::side_panels::SidePanels::load(),
            palette: Default::default(),
            project_templates: Default::default(),
            curve_text_kept: None,
            shape_handles: Default::default(),
            replace_below: None,
            inspector_editing: false,
            inspector_keep_ratio: true,
            thumbs: std::collections::HashMap::new(),
            view3d: false,
            tiled: None,
            last_draw: None,
            clipboard: Vec::new(),
            clipboard_out: None,
            clipboard_sent: None,
            tool_list: Default::default(),
            posts: Default::default(),
            machines: Default::default(),
            output: Default::default(),
            tp_list: Default::default(),
            shown: Default::default(),
            clipart: Default::default(),
            recalc: None,
            web_opening: Vec::new(),
            web_opening_shown: 0,
            solidcraft_job: None,
            busy_apply: None,
            one_thread: crate::platform::WEB,
            background_recalc: !cfg!(test),
            metric_by_default: !cfg!(test),
            stale: Default::default(),
            var_copy: None,
            missing_fonts: None,
            about_open: false,
            time_open: false,
            no_go_open: false,
            tp_tools: Default::default(),
            show_advanced: true,
            circle_use_dia: false,
            draw_memory: Vec::new(),
            carve: Default::default(),
            sculpt: None,
            save_preview: None,
            cam: crate::ui::model::view3d::Camera::default(),
            surface: Default::default(),
            keys: crate::ui::keys::load(),
            prefs: Default::default(),
            support_open: false,
            help_open: false,
            model_tools: Default::default(),
            open_font_list: None,
            variables_form: None,
            print_setup_open: false,
            print_setup: Default::default(),
            help_page: 0,
            report: Default::default(),
            crashes: Default::default(),
            data_dir: None,
            unsaved: Default::default(),
            notes_open: false,
            backup_settings: crate::ui::files::backups::load_settings(),
            backups_open: false,
            checks: Default::default(),
            curve_fit: Default::default(),
            import_notice: Default::default(),
            plates: None,
            codes: Default::default(),
            spelling: Default::default(),
            resume: Default::default(),
            recent_wanted: None,
            start_logo: None,
            save_piece: None,
            auto_open_3d: true,
            view_rect: egui::Rect::NOTHING,
        }
    }
}
