//! The program's state: `App` and its starting values. What it is made of lives in the files
//! re-exported here, so every path through `crate::ui::app` keeps working.

use crate::geom::{Path, P};
use crate::model3d::relief::Grid;
use crate::project::{Doc, DrawForm, DrawKind, Vector};
use std::path::PathBuf;

pub(super) use crate::ui::app_state::*;
pub(super) use crate::ui::form_types::*;
pub(super) use crate::ui::settings_io::*;
pub(super) use crate::ui::toolpaths::toolpath_ops::*;
// Nothing names these through `crate::ui::app` in the program today (the tests do); they stay so that
// every path that once worked still does.
#[allow(unused_imports)]
pub(super) use crate::ui::drawing::selection_edit::*;
#[allow(unused_imports)]
pub(super) use crate::ui::files::project_io::*;

pub(super) struct App {
    pub doc: Doc,
    pub undo: crate::project::History,
    pub redo: crate::project::History,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub recent: Vec<PathBuf>,
    /// The panel sections folded away, by title.
    pub folded: Vec<String>,
    pub screen: Screen,
    pub left_tab: LeftTab,
    pub left: LeftForm,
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
    pub tool: Tool2,
    /// The line tool: what is typed at the pointer, and the points pulled into bends.
    pub line_tool: crate::ui::drawing::linetool::LineTool,
    pub selected: Vec<u64>,
    pub clipboard: Vec<Vector>,
    /// Text for the computer's clipboard, put there at the end of the frame (`ui/mod.rs`): the copied
    /// shapes as an SVG drawing. Without text there, the window library drops Ctrl+V altogether.
    pub clipboard_out: Option<String>,
    /// What Burin last put on the computer's clipboard, to tell its own copy from another program's.
    pub clipboard_sent: Option<String>,
    pub selected_tp: Option<usize>,
    pub selected_comp: Option<usize>,
    pub status: String,
    /// The tool list's window, and choosing a tool in it.
    pub tool_list: ToolListState,
    /// The post processors: the formats machine files are written in.
    pub posts: PostsState,
    /// The CNC machines kept on this computer.
    pub machines: crate::ui::toolpaths::machines::MachinesState,
    /// How machine files are written.
    pub output: OutputState,
    /// The 2D view: where it looks, its grid, and what the pointer does and catches on.
    pub view2d: crate::ui::drawing::canvas::View2dState,
    /// The toolpath list: groups folded away, names being typed, a toolpath being dropped.
    pub tp_list: ToolpathListState,
    /// What the views show of toolpaths, the block and the model.
    pub shown: crate::ui::model::viewprefs::ShownState,
    pub issues: Vec<crate::ui::drawing::types::Issue>,
    /// The clipart tab: its folders, and what is in the one chosen.
    pub clipart: ClipartState,
    /// The drawing's rules: which are shown, pointed at or broken, and the shapes they fix.
    pub rules: crate::ui::drawing::constraints::RulesState,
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
    /// The texture lines the open Create Vector Texture form would make, kept while its settings
    /// and the shapes stay the same.
    pub wave_preview: Option<(String, Vec<Path>)>,
    /// Working on one thread, as in a browser: long work waits until its progress is on screen.
    pub one_thread: bool,
    /// Work toolpaths out away from the window. The tests want each result at once.
    pub background_recalc: bool,
    /// New jobs start in millimetres. The tests' numbers are written in inches, so they ask for that.
    pub metric_by_default: bool,
    /// An arrow key is moving the selection: one step of undo, and toolpaths wait for the end.
    pub nudging: bool,
    /// The toolpaths whose shapes or material have changed since they were calculated.
    pub stale: crate::ui::toolpaths::recalc::StaleState,
    /// The selection whose resizing handles are showing, after a click on what was already selected.
    pub handles_on: Option<Vec<u64>>,
    /// Moving a shape of a piece leaves the rest of the piece where it is.
    pub adjust_piece: bool,
    /// The dimension being typed, and the one the right-click menu is about.
    pub dim: crate::ui::drawing::constraints::DimEdit,
    /// The Copy with Variables window, while open.
    pub var_copy: Option<crate::ui::drawing::varcopy::VarCopyForm>,
    /// The Missing Fonts window, while open.
    pub missing_fonts: Option<crate::ui::drawing::missingfonts::MissingFonts>,
    /// The ends the last trim made: which shape, where, and what cut them.
    pub trim_ends: Vec<crate::project::constraints::TrimEnd>,
    pub trim_stroke: Option<crate::ui::drawing::canvas::TrimStroke>,
    /// The pictures placed on the job: their pixels, and the one being traced.
    pub pictures: crate::ui::drawing::bitmap::PicturesState,
    pub envelope: Option<crate::ui::drawing::distort::Envelope>,
    pub about_open: bool,
    pub time_open: bool,
    /// The no-go zones' window.
    pub no_go_open: bool,
    /// The windows that work on toolpaths already made: merging, copying, templates.
    pub tp_tools: crate::ui::toolpaths::templates::ToolpathToolsState,
    pub show_advanced: bool,
    pub message: Option<String>,
    /// Waiting for an answer about unsaved work before doing this.
    pub leave: Option<Leave>,

    // 2D view
    /// The measure tool: what it measures and what it has been given.
    pub measure: crate::ui::drawing::measure::MeasureState,
    /// Radius or Diameter, as last chosen in a circle's form: kept from one circle to the next
    /// (the person's report).
    pub circle_use_dia: bool,
    /// Each kind of shape's form as last left: its sizes and choices come back the next time (the
    /// person: what is kept for circles, for every shape).
    pub draw_memory: Vec<DrawForm>,

    // Model and preview
    pub model: Option<Grid>,
    pub model_dirty: bool,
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
    /// The guide whose window is open.
    pub guide_form: Option<usize>,
    /// The guide the right-click menu is about.
    pub menu_guide: Option<usize>,
    /// Where the selection turns about, once moved away from its middle.
    /// Where each selection turns about, once moved away from its middle: by the shapes chosen
    /// (in order of their ids), so each shape or set of shapes keeps its own.
    pub rotate_centres: std::collections::HashMap<Vec<u64>, P>,
    /// The rotation centre, once moved, stays where it was put: for the next clicks and for
    /// other shapes chosen, until put back in the middle.
    pub keep_rotate_centre: bool,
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
    /// The pencil: the line being drawn and how it is kept.
    pub pencil: crate::ui::drawing::pencil::PencilState,
    /// The spelling of the text being set.
    pub spelling: crate::ui::drawing::spellcheck::Spelling,
    /// The curve points picked with the node tool: (shape, anchor).
    pub picked_nodes: Vec<(u64, usize)>,
    /// Writing the machine file from a toolpath's cut on, after a stop.
    pub resume: crate::ui::toolpaths::checks::ResumeState,
    /// A value typed while dragging, made exact with Enter.
    pub typed: String,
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
            doc: Doc::default(),
            undo: Default::default(),
            redo: Default::default(),
            path: None,
            dirty: false,
            leave: None,
            recent: load_recent(),
            folded: load_folded(),
            screen: Screen::Start,
            left_tab: LeftTab::Drawing,
            left: LeftForm::None,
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
            tool: Tool2::Select,
            line_tool: Default::default(),
            selected: Vec::new(),
            clipboard: Vec::new(),
            clipboard_out: None,
            clipboard_sent: None,
            selected_tp: None,
            selected_comp: None,
            status: crate::i18n::tr("Ready").into(),
            tool_list: Default::default(),
            posts: Default::default(),
            machines: Default::default(),
            output: Default::default(),
            view2d: Default::default(),
            tp_list: Default::default(),
            shown: Default::default(),
            issues: Vec::new(),
            clipart: Default::default(),
            rules: Default::default(),
            recalc: None,
            web_opening: Vec::new(),
            web_opening_shown: 0,
            solidcraft_job: None,
            busy_apply: None,
            wave_preview: None,
            one_thread: crate::platform::WEB,
            background_recalc: !cfg!(test),
            metric_by_default: !cfg!(test),
            nudging: false,
            stale: Default::default(),
            handles_on: None,
            adjust_piece: false,
            dim: Default::default(),
            var_copy: None,
            missing_fonts: None,
            trim_ends: Vec::new(),
            trim_stroke: None,
            pictures: Default::default(),
            envelope: None,
            about_open: false,
            time_open: false,
            no_go_open: false,
            tp_tools: Default::default(),
            show_advanced: true,
            message: None,
            measure: Default::default(),
            circle_use_dia: false,
            draw_memory: Vec::new(),
            model: None,
            model_dirty: false,
            carve: Default::default(),
            sculpt: None,
            save_preview: None,
            cam: crate::ui::model::view3d::Camera::default(),
            surface: Default::default(),
            keys: crate::ui::keys::load(),
            prefs: Default::default(),
            guide_form: None,
            menu_guide: None,
            rotate_centres: Default::default(),
            keep_rotate_centre: false,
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
            pencil: Default::default(),
            spelling: Default::default(),
            picked_nodes: Vec::new(),
            resume: Default::default(),
            typed: String::new(),
            recent_wanted: None,
            start_logo: None,
            save_piece: None,
            auto_open_3d: true,
            view_rect: egui::Rect::NOTHING,
        }
    }
}
