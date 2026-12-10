//! The program's state: `App` and its starting values. What it is made of lives in the files
//! re-exported here, so every path through `crate::app` keeps working.

use crate::geom::{Path, P};
use crate::relief::{self, Grid, Sim};
use crate::toolpath::{self, blank_op, default_tools, Move, Op, OpKind, Tool};
use std::path::PathBuf;
use std::sync::Arc;

pub use crate::app_state::*;
pub use crate::doc::*;
pub use crate::form_types::*;
pub use crate::settings_io::*;
// Nothing names these through `crate::app` in the program today (the tests do); they stay so that
// every path that once worked still does.
#[allow(unused_imports)]
pub(crate) use crate::project_io::*;
#[allow(unused_imports)]
pub use crate::selection_edit::*;

pub struct App {
    pub doc: Doc,
    pub undo: crate::history::History,
    pub redo: crate::history::History,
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
    /// What the two panels held last frame, to switch workspace when that changes.
    pub persona_seen: (u8, u8),
    /// The command search (Ctrl+K).
    pub palette: crate::palette::PaletteState,
    pub project_templates: crate::projtemplates::TemplateState,
    /// The text on a curve whose change, still going on, is already a step of undo.
    pub curve_text_kept: Option<u64>,
    pub shape_handles: crate::shapeform::ShapeHandles,
    pub replace_below: Option<crate::replacebelow::ReplaceBelow>,
    /// The selection's card: an edit under way (one step to undo), and whether width and height go together.
    pub inspector_editing: bool,
    pub inspector_keep_ratio: bool,
    /// Recent projects' small drawings for the start screen, read once each.
    pub thumbs: std::collections::HashMap<PathBuf, Option<crate::thumbs::Thumb>>,
    pub view3d: bool,
    /// Both views shown at once, and how.
    pub tiled: Option<Tiling>,
    /// The last drawing form opened, which Space opens again.
    pub last_draw: Option<DrawKind>,
    pub tool: Tool2,
    /// The line tool: what is typed at the pointer, and the points pulled into bends.
    pub line_tool: crate::linetool::LineTool,
    pub selected: Vec<u64>,
    pub clipboard: Vec<Vector>,
    /// Text for the computer's clipboard, put there at the end of the frame (`ui.rs`): the copied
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
    pub machines: crate::machines::MachinesState,
    /// How machine files are written.
    pub output: OutputState,
    /// The 2D view: where it looks, its grid, and what the pointer does and catches on.
    pub view2d: crate::canvas::View2dState,
    /// The toolpath list: groups folded away, names being typed, a toolpath being dropped.
    pub tp_list: ToolpathListState,
    /// What the views show of toolpaths, the block and the model.
    pub shown: crate::viewprefs::ShownState,
    pub issues: Vec<crate::edit::Issue>,
    /// The clipart tab: its folders, and what is in the one chosen.
    pub clipart: ClipartState,
    /// The drawing's rules: which are shown, pointed at or broken, and the shapes they fix.
    pub rules: crate::constraints::RulesState,
    /// The toolpaths being worked out, while the progress bar is up.
    pub recalc: Option<crate::recalc::Running>,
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
    pub stale: crate::recalc::StaleState,
    /// The selection whose resizing handles are showing, after a click on what was already selected.
    pub handles_on: Option<Vec<u64>>,
    /// Moving a shape of a piece leaves the rest of the piece where it is.
    pub adjust_piece: bool,
    /// The dimension being typed, and the one the right-click menu is about.
    pub dim: crate::constraints::DimEdit,
    /// The Copy with Variables window, while open.
    pub var_copy: Option<crate::varcopy::VarCopyForm>,
    /// The ends the last trim made: which shape, where, and what cut them.
    pub trim_ends: Vec<(u64, P, crate::constraints::Elem)>,
    pub trim_stroke: Option<crate::canvas::TrimStroke>,
    /// The pictures placed on the job: their pixels, and the one being traced.
    pub pictures: crate::bitmap::PicturesState,
    pub envelope: Option<crate::distort::Envelope>,
    pub about_open: bool,
    pub time_open: bool,
    /// The no-go zones' window.
    pub no_go_open: bool,
    /// The windows that work on toolpaths already made: merging, copying, templates.
    pub tp_tools: crate::templates::ToolpathToolsState,
    pub show_advanced: bool,
    pub message: Option<String>,
    /// Waiting for an answer about unsaved work before doing this.
    pub leave: Option<Leave>,

    // 2D view
    /// The measure tool: what it measures and what it has been given.
    pub measure: crate::measure::MeasureState,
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
    pub sculpt: Option<crate::sculpt::Sculpt>,
    pub save_preview: Option<PathBuf>,
    pub cam: crate::view3d::Camera,
    /// The 3D view's pictures: the last one, the one being made, and how long they take.
    pub surface: crate::view3d::SurfaceState,
    /// The keyboard shortcuts in use, and the window that changes them.
    pub keys: crate::keys::Keys,
    /// The preferences window, and changing a shortcut in it.
    pub prefs: crate::keys::PrefsState,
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
    pub model_tools: crate::modeltools::ModelToolsState,
    /// For the screen of known states: the text form's font list opens at once.
    pub open_font_list: Option<String>,
    pub variables_form: Option<crate::variables::VariablesForm>,
    pub print_setup_open: bool,
    /// Kept for the session.
    pub print_setup: crate::printing::PrintSetup,
    pub help_page: usize,
    /// Telling the author something: the form, and where what it makes goes.
    pub report: crate::feedback::ReportState,
    /// The reports of Burin stopping by itself, and the window that lists them.
    pub crashes: crate::crash::CrashState,
    /// Where reports and the copy of unsaved work are kept. None in tests and pictures.
    pub data_dir: Option<PathBuf>,
    /// The copy of unsaved work, kept in case Burin stops by itself.
    pub unsaved: crate::recovery::RecoveryState,
    pub notes_open: bool,
    /// Earlier versions kept beside each project, and the window that lists them.
    pub backup_settings: crate::backups::Settings,
    pub backups_open: bool,
    /// The look over the toolpaths before cutting.
    pub checks: crate::checks::ChecksState,
    /// The Fit Curves window.
    pub curve_fit: crate::curvefit::CurveFitState,
    /// The Plates from Data window, when open.
    pub plates: Option<crate::plates::PlatesForm>,
    /// The pencil: the line being drawn and how it is kept.
    pub pencil: crate::pencil::PencilState,
    /// The spelling of the text being set.
    pub spelling: crate::spellcheck::Spelling,
    /// The curve points picked with the node tool: (shape, anchor).
    pub picked_nodes: Vec<(u64, usize)>,
    /// Writing the machine file from a toolpath's cut on, after a stop.
    pub resume: crate::checks::ResumeState,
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

/// What would drop the project on screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Leave {
    Close,
    New,
    Open,
    /// Back to the first screen, with the window still open.
    ToStart,
    /// To the project in `recent_wanted`.
    Recent,
    /// To a new project from the template in `project_templates`.
    Template,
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
            cam: crate::view3d::Camera::default(),
            surface: Default::default(),
            keys: crate::keys::load(),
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
            backup_settings: crate::backups::load_settings(),
            backups_open: false,
            checks: Default::default(),
            curve_fit: Default::default(),
            plates: None,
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

impl App {
    pub fn start_op(&mut self, kind: OpKind) {
        let n = self.doc.toolpaths.iter().filter(|t| t.op.kind == kind).count() + 1;
        let name = format!("{} {n}", kind.base_name());
        let metric = self.doc.job.units == Units::Mm;
        let wanted = match kind {
            OpKind::VCarve | OpKind::Prism | OpKind::Chamfer | OpKind::Photo => relief::ToolKind::VBit,
            OpKind::Engrave => relief::ToolKind::Engraving,
            OpKind::Finish3D | OpKind::Texture | OpKind::Moulding | OpKind::Flute => relief::ToolKind::BallNose,
            OpKind::Drill => relief::ToolKind::Drill,
            _ => relief::ToolKind::EndMill,
        };
        let size = |t: &Tool| {
            let inch = t.in_units(false).dia;
            match kind {
                OpKind::Profile | OpKind::Rough3D | OpKind::Drill | OpKind::VCarve | OpKind::Prism | OpKind::Photo => {
                    (inch - 0.25).abs().min((inch - 1.25).abs() * if kind == OpKind::VCarve || kind == OpKind::Prism { 1.0 } else { 9.0 })
                }
                OpKind::Texture => (inch - 0.25).abs(),
                _ => (inch - 0.125).abs(),
            }
        };
        let tool = self
            .doc
            .tools
            .iter()
            .filter(|t| t.kind == wanted)
            .min_by(|a, b| {
                let score = |t: &Tool| size(t) + if t.metric == metric { 0.0 } else { 100.0 };
                score(a).total_cmp(&score(b))
            })
            .or(self.doc.tools.first())
            .map(|t| t.in_units(metric))
            .unwrap_or_else(|| default_tools()[0].in_units(metric));
        let depth = match kind {
            OpKind::VCarve | OpKind::Flute => self.doc.job.thickness * 0.2,
            OpKind::Engrave => 0.0,
            // Grooves about 2 mm deep at the darkest: fine enough to draw a picture.
            OpKind::Photo => {
                if metric {
                    2.0
                } else {
                    0.08
                }
            }
            OpKind::Pocket => self.doc.job.thickness * 0.5,
            _ => self.doc.job.thickness,
        };
        let mut op = blank_op(kind, name, tool, depth, Vec::new());
        if kind == OpKind::Photo {
            op.photo = self.photo_source(self.pictures.active);
            // With no picture placed, the 3D model is there to carve.
            if op.photo.is_none() && !self.doc.components.is_empty() {
                op.photo = Some(self.photo_of_model());
            }
        }
        self.tp_list.placing_tabs = false;
        self.right = RightMode::Op { op: Box::new(op), editing: None, tab: 0, error: None };
        self.right_open = true;
    }

    pub fn edit_toolpath(&mut self) {
        let Some(i) = self.selected_tp else {
            self.status = crate::i18n::tr("Select a toolpath to edit.").into();
            return;
        };
        if self.doc.toolpaths[i].op.imported {
            self.message = Some(
                crate::i18n::tr("This toolpath was read from another program's file: it can't be edited or calculated again here.").into(),
            );
            return;
        }
        if self.doc.toolpaths[i].op.merged {
            self.message = Some(
                crate::i18n::tr(
                    "A merged toolpath can't be edited or calculated again. Change the toolpaths it was made from and merge them again.",
                )
                .into(),
            );
            return;
        }
        let op = self.doc.toolpaths[i].op.clone();
        // Its shapes are selected again, unless it works from the 3D model.
        if !op.kind.uses_model() {
            let mut chosen: Vec<u64> = Vec::new();
            for top in op.source.iter().filter_map(|id| self.doc.top_of(*id)) {
                if !chosen.contains(&top) {
                    chosen.push(top);
                }
            }
            self.selected = chosen;
        }
        self.tp_list.placing_tabs = false;
        self.right = RightMode::Op { op: Box::new(op), editing: Some(i), tab: 0, error: None };
        self.right_open = true;
    }

    /// The shapes a path should use, in the order that matters to it.
    pub(crate) fn op_paths(&self, op: &Op) -> Vec<Path> {
        let cut_ids: Vec<u64> = self.cut_ids();
        let by_click = || -> Vec<Path> {
            cut_ids.iter().filter_map(|id| self.doc.vectors.iter().find(|v| v.id == *id)).flat_map(|v| v.paths.iter().cloned()).collect()
        };
        let by_drawing =
            || -> Vec<Path> { self.doc.vectors.iter().filter(|v| cut_ids.contains(&v.id)).flat_map(|v| v.paths.iter().cloned()).collect() };
        match op.kind {
            OpKind::Rough3D | OpKind::Finish3D => match op.boundary {
                toolpath::Boundary::Model => {
                    self.doc.components.iter().filter(|c| self.doc.is_in_model(c)).flat_map(|c| c.paths.iter().cloned()).collect()
                }
                toolpath::Boundary::Selected => by_click(),
                toolpath::Boundary::Material => Vec::new(),
            },
            _ if op.kind == OpKind::Moulding || op.order == toolpath::Order::AsDrawn => by_click(),
            _ => by_drawing(),
        }
    }

    /// The selected shapes that can be cut: construction geometry is left out.
    pub fn cut_ids(&self) -> Vec<u64> {
        self.selected.iter().copied().filter(|id| self.doc.vectors.iter().any(|v| v.id == *id && !v.construction)).collect()
    }

    /// Calculates at once, for what has more to do right after it.
    pub fn calculate_op(&mut self) {
        self.start_calculate(false);
    }

    /// The form's Calculate button, with the progress bar when it takes a while.
    pub fn calculate_from_form(&mut self) {
        self.start_calculate(self.background_recalc);
    }

    fn start_calculate(&mut self, background: bool) {
        if self.recalc.is_some() {
            return;
        }
        self.refresh_model();
        let RightMode::Op { op, editing, tab, .. } = &self.right else { return };
        let (mut op, editing, tab) = (op.clone(), *editing, *tab);
        // Shapes chosen by filter are chosen afresh.
        if let Some(filter) = op.selector.clone() {
            self.selected = self.filter_ids(&filter, op.tool.dia);
        }
        let paths = self.op_paths(&op);
        let model_based = op.kind.uses_model();
        if !paths.is_empty() || editing.is_none() || model_based {
            op.tab_spots = toolpath::carry_tabs(&op.paths, &paths, &op.tab_spots);
            op.paths = paths;
            // Remember which shapes these were, so the path can follow them when they change.
            op.source = if model_based { Vec::new() } else { self.cut_ids() };
        }
        // Larger tools clear the area first, each in a path of its own: the largest wherever it
        // reaches, each smaller one only where the one before it couldn't, and the toolpath's own
        // tool last, only where the smallest of them couldn't.
        let chain =
            if matches!(op.kind, OpKind::Pocket | OpKind::VCarve) || op.kind.uses_model() { op.clearing_chain() } else { Vec::new() };
        let clear_ops: Vec<toolpath::Op> = chain
            .iter()
            .enumerate()
            .map(|(k, tool)| {
                let mut first = (*op).clone();
                first.clearance_tool = None;
                first.more_clearance.clear();
                first.name = if op.kind.uses_model() {
                    tf!("{} [Tool {}: {}]", op.name, k + 1, tool.name)
                } else if chain.len() == 1 {
                    tf!("{} [Clear: {}]", op.name, tool.name)
                } else {
                    tf!("{} [Clear {}: {}]", op.name, k + 1, tool.name)
                };
                if op.kind == OpKind::VCarve {
                    let half = (op.tool.angle.to_radians() / 2.0).tan();
                    first.kind = OpKind::Pocket;
                    first.start_depth = op.start_depth;
                    first.cut_depth = op.start_depth + op.flat_depth;
                    first.allowance = op.flat_depth * half;
                }
                if k > 0 {
                    first.rest_only = true;
                    first.clearance_tool = Some(chain[k - 1].clone());
                }
                first.tool = tool.clone();
                first
            })
            .collect();
        let mut main = (*op).clone();
        if !clear_ops.is_empty() && (op.kind == OpKind::Pocket || op.kind.uses_model()) {
            main.rest_only = true;
        }
        let tasks: Vec<crate::recalc::Task> = clear_ops.into_iter().chain(std::iter::once(main)).enumerate().collect();
        self.run_tasks(tasks, crate::recalc::Finish::Calculate { form: op, editing, tab }, background);
    }

    /// Puts newly calculated toolpaths in the list and shows them.
    pub(crate) fn keep_calculated(&mut self, results: Vec<(Op, Arc<Vec<Move>>)>, editing: Option<usize>) {
        self.checkpoint();
        let mut index = editing.unwrap_or(self.doc.toolpaths.len());
        if let Some(i) = editing {
            let old = self.doc.toolpaths.remove(i);
            // Its clearing toolpaths, just above it, are made again with it: the old ones go.
            // Named in either language: the one shown now, or English from a file made in it.
            let shown = tf!("{} [Clear]", old.op.name);
            // "Name [Tool" in the language shown: the text up to the step's number.
            let full = tf!("{} [Tool {}: {}]", old.op.name, 1, "\u{1}");
            let tools = full.rfind(" 1").map_or(String::new(), |at| full[..at].to_string());
            let prefixes =
                [shown.trim_end_matches(']').to_string(), format!("{} [Clear", old.op.name), tools, format!("{} [Tool", old.op.name)];
            let clearing = |name: &str| prefixes.iter().any(|p| name.starts_with(p.as_str()));
            while index > 0 && clearing(&self.doc.toolpaths[index - 1].op.name) && self.doc.toolpaths[index - 1].sheet == old.sheet {
                self.doc.toolpaths.remove(index - 1);
                index -= 1;
            }
        }
        for (o, moves) in results {
            let n = self.doc.toolpaths.len();
            let color = TOOLPATH_COLOURS[n % TOOLPATH_COLOURS.len()];
            self.doc.toolpaths.insert(
                index,
                Toolpath {
                    group: None,
                    op: o,
                    visible: true,
                    color,
                    moves,
                    kept_moves: None,
                    kept_steps: None,
                    face: self.doc.active_face,
                    sheet: self.doc.active_sheet,
                },
            );
            index += 1;
        }
        self.selected_tp = Some(index - 1);
        self.right = RightMode::Preview;
        self.view3d = self.auto_open_3d;
        self.status = crate::i18n::tr("Ready").into();
    }

    pub fn recalculate_all(&mut self) {
        self.recalculate(true);
    }

    /// `warn` tells of toolpaths that go through the material; opening a file doesn't need that yet.
    pub(crate) fn recalculate(&mut self, warn: bool) {
        if self.recalc.is_some() {
            return;
        }
        self.stale.all = false;
        self.refresh_model();
        let mut tasks = self.follow_tasks();
        let (mut unchanged, mut no_shapes) = (0, 0);
        // A toolpath is worked out with its own sheet's material: on a sheet whose material isn't
        // the one showing, it waits until its sheet is shown.
        let own_material: Vec<bool> = self.doc.toolpaths.iter().map(|t| self.doc.same_material(t.sheet as usize)).collect();
        for (i, tp) in self.doc.toolpaths.iter_mut().enumerate() {
            if tasks.iter().any(|(at, _)| *at == i) || !own_material[i] {
                continue;
            }
            // Moves from another program's file stay exactly as they came.
            match &tp.kept_moves {
                Some(kept) => {
                    tp.moves = kept.clone();
                    if tp.op.merged || tp.op.imported {
                        continue;
                    }
                    if tp.op.source.is_empty() {
                        no_shapes += 1;
                    } else {
                        unchanged += 1;
                    }
                }
                // A template's toolpath with no shapes yet waits for them to be chosen.
                None if tp.op.paths.is_empty() && !tp.op.kind.uses_model() && tp.op.kind != OpKind::Photo => no_shapes += 1,
                None => tasks.push((i, tp.op.clone())),
            }
        }
        tasks.sort_by_key(|(at, _)| *at);
        // Nothing made yet: say so in a box.
        if warn && self.doc.toolpaths.is_empty() {
            self.message = Some(
                crate::i18n::tr("No toolpaths to recalculate.\n\nYou can only recalculate toolpaths which have already been created.")
                    .into(),
            );
            return;
        }
        let queued = tasks.iter().map(|(_, op)| op.name.clone()).collect();
        self.run_tasks(tasks, crate::recalc::Finish::All { unchanged, no_shapes, warn, queued }, self.background_recalc);
    }

    pub fn duplicate_toolpath(&mut self) {
        let Some(i) = self.selected_tp else { return };
        self.checkpoint();
        let mut copy = self.doc.toolpaths[i].clone();
        copy.op.name += crate::i18n::tr(" copy");
        self.doc.toolpaths.insert(i + 1, copy);
        self.selected_tp = Some(i + 1);
    }

    pub fn delete_toolpath(&mut self) {
        let Some(i) = self.selected_tp else { return };
        self.checkpoint();
        self.doc.toolpaths.remove(i);
        self.selected_tp = (!self.doc.toolpaths.is_empty()).then(|| i.min(self.doc.toolpaths.len() - 1));
    }

    pub fn is_planetcnc(&self) -> bool {
        toolpath::POSTS.get(self.posts.index).is_some_and(|p| p.0 == crate::planetcnc::NAME)
    }

    /// After the material's settings were accepted: whether what they changed affects the toolpaths.
    /// If so asks about working them out again; otherwise only looks at how deep they go.
    pub fn material_accepted(&mut self, before: &Doc) {
        let sizes = |d: &Doc| (d.job.width, d.job.height, d.job.thickness, d.job.z_on_bed);
        let heights = |d: &Doc| serde_json::to_string(&d.machine).ok();
        let changed = sizes(before) != sizes(&self.doc) || heights(before) != heights(&self.doc);
        if self.doc.toolpaths.is_empty() {
            return;
        }
        if changed {
            self.stale.ask = true;
        } else {
            let all: Vec<usize> = (0..self.doc.toolpaths.len()).collect();
            self.warn_if_too_deep(&all);
        }
    }

    /// Why this machine file must not be written: it would cut something other than what's on screen.
    pub fn output_problem(&mut self, only: Option<usize>) -> Option<String> {
        if self.stale.all {
            return Some(
                crate::i18n::tr("The material's settings have changed since the toolpaths were calculated.\n\nUse Recalculate, then save.")
                    .into(),
            );
        }
        let behind: Vec<usize> = self.follow_tasks().into_iter().map(|(i, _)| i).collect();
        let (two, face) = (self.doc.job.two_sided, self.doc.active_face);
        let chosen = |i: usize, t: &Toolpath| only.map_or(t.visible && (!two || t.face == face), |o| o == i);
        let shapes = self.doc.current_paths();
        let mut old: Vec<&str> = Vec::new();
        for (i, t) in self.doc.toolpaths.iter().enumerate().filter(|(i, t)| chosen(*i, t)) {
            let gone = !t.op.source.is_empty() && !t.op.source.iter().any(|id| shapes.contains_key(id));
            if gone || behind.contains(&i) {
                old.push(&t.op.name);
            }
        }
        if !old.is_empty() {
            return Some(tf!(
                "These toolpaths no longer match their shapes, so the file would cut the old ones:\n\n{}\n\nUse Recalculate, or edit them to choose their shapes again, then save.",
                old.join("\n")
            ));
        }
        let empty: Vec<&str> = self
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| chosen(*i, t) && t.moves.is_empty())
            .map(|(_, t)| t.op.name.as_str())
            .collect();
        if !empty.is_empty() {
            return Some(tf!("These toolpaths have no moves, so there's nothing to write for them:\n\n{}\n\nUse Recalculate, or edit them to choose their shapes again, then save.", empty.join("\n")));
        }
        let tools: Vec<&toolpath::Tool> =
            self.doc.toolpaths.iter().enumerate().filter(|(i, t)| chosen(*i, t)).map(|(_, t)| &t.op.tool).collect();
        self.tool_change_problem(&tools)
    }

    /// When the post processor can't change tool and these need more than one.
    pub(crate) fn tool_change_problem(&self, tools: &[&toolpath::Tool]) -> Option<String> {
        let def = self.post_def(self.posts.index)?;
        if def.can_change_tool() {
            return None;
        }
        let first = tools.first()?;
        let other = tools.iter().find(|t| !t.same_cutter(first))?;
        Some(tf!(
            "This post processor can't change tool, and these toolpaths use more than one:\n\n{}\n{}\n\nThe machine would cut them all with the first. Untick \"Output all visible toolpaths to one file\" and save each tool's toolpaths separately.",
            first.name, other.name
        ))
    }

    #[cfg(test)]
    pub(crate) fn keep_for_test(&mut self, op: toolpath::Op, moves: Vec<Move>) {
        self.keep_calculated(vec![(op, Arc::new(moves))], None);
    }

    pub fn gcode_text(&self, only: Option<usize>) -> Option<String> {
        self.gcode_text_named(only, "toolpaths")
    }

    /// The machine file's text. `file_name` is what a post processor file can print in it.
    pub fn gcode_text_named(&self, only: Option<usize>, file_name: &str) -> Option<String> {
        let chosen: Vec<&Toolpath> = self
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| only.map_or(t.visible && self.doc.toolpath_on_side(t), |o| o == *i))
            .map(|(_, t)| t)
            .collect();
        // Starting again after a stop: the toolpaths before go, and that one starts from its cut.
        if let Some((from, cut)) = self.resume.from {
            let started = self.doc.toolpaths.get(from).map(|t| {
                let mut t = t.clone();
                t.moves = std::sync::Arc::new(toolpath::moves_from_cut(&t.moves, cut, self.doc.machine_on_job(), t.op.tool.metric));
                t.kept_steps = None;
                t
            });
            let mut list: Vec<&Toolpath> = Vec::new();
            for (i, t) in self
                .doc
                .toolpaths
                .iter()
                .enumerate()
                .filter(|(i, t)| (only.map_or(t.visible && self.doc.toolpath_on_side(t), |o| o == *i) || *i == from) && *i >= from)
            {
                if i == from {
                    list.push(started.as_ref()?);
                } else {
                    list.push(t);
                }
            }
            return self.gcode_from(&list, file_name);
        }
        self.gcode_from(&chosen, file_name)
    }

    /// Shows another sheet; what was chosen on the one before is let go.
    pub fn show_sheet(&mut self, sheet: usize) {
        let sheet = sheet.min(self.doc.sheet_count() - 1) as u8;
        if sheet != self.doc.active_sheet {
            // The view stays put: the sheet shown is where it was drawn greyed.
            let shift = self.doc.sheet_shift(sheet as usize);
            self.view2d.origin.x += shift as f32 * self.view2d.scale;
            self.doc.keep_active_job();
            self.doc.active_sheet = sheet;
            self.doc.job = self.doc.sheet_jobs[sheet as usize].clone();
            self.selected.clear();
            self.selected_comp = None;
            self.selected_tp = self.doc.toolpaths.iter().position(|t| self.doc.toolpath_on_side(t));
            self.reset_preview();
            // The 3D view shows this sheet's board and cuts.
            self.model_dirty = true;
            self.carve.sim = None;
            self.bump_surface();
        }
    }

    /// Adds a sheet of the job's size after the others and shows it, naming it
    /// "Sheet %d".
    pub fn add_sheet(&mut self) {
        if self.doc.sheet_count() >= u8::MAX as usize {
            return;
        }
        self.checkpoint();
        // The new sheet starts with the material and origin of the one showing.
        self.doc.keep_active_job();
        self.doc.extra_sheets += 1;
        self.doc.sheet_jobs.push(self.doc.job.clone());
        self.show_sheet(self.doc.sheet_count() - 1);
        // A view that follows the sheets takes in the new one too.
        if self.view2d.auto_fit {
            self.view2d.rect = egui::Rect::NOTHING;
        }
        self.dirty = true;
    }

    /// Removes the sheet showing, with its shapes and toolpaths; the sheets after it move up one.
    pub fn delete_sheet(&mut self) {
        if self.doc.sheet_count() < 2 {
            return;
        }
        self.checkpoint();
        let gone = self.doc.active_sheet;
        self.doc.keep_active_job();
        self.doc.sheet_jobs.remove(gone as usize);
        if (gone as usize) < self.doc.sheet_names.len() {
            self.doc.sheet_names.remove(gone as usize);
        }
        self.doc.vectors.retain(|v| v.sheet != gone);
        self.doc.toolpaths.retain(|t| t.sheet != gone);
        for v in &mut self.doc.vectors {
            if v.sheet > gone {
                v.sheet -= 1;
            }
        }
        for t in &mut self.doc.toolpaths {
            if t.sheet > gone {
                t.sheet -= 1;
            }
        }
        self.doc.extra_sheets -= 1;
        self.doc.active_sheet = gone.min(self.doc.extra_sheets);
        self.doc.job = self.doc.sheet_jobs[self.doc.active_sheet as usize].clone();
        self.selected.clear();
        self.reset_preview();
        if self.view2d.auto_fit {
            self.view2d.rect = egui::Rect::NOTHING;
        }
        self.dirty = true;
    }

    /// Moves the chosen shapes to another sheet, keeping where they are on it.
    pub fn move_selected_to_sheet(&mut self, sheet: usize) {
        if self.selected.is_empty() || sheet >= self.doc.sheet_count() || sheet == self.doc.active_sheet as usize {
            return;
        }
        self.checkpoint();
        let chosen = self.selected.clone();
        for v in self.doc.vectors.iter_mut().filter(|v| chosen.contains(&v.id)) {
            v.sheet = sheet as u8;
        }
        self.selected.clear();
        self.dirty = true;
    }

    /// Moves toolpath `i` to another sheet, out of its group (a group stays on its sheet). On a
    /// sheet whose material differs its moves are behind: Recalculate works them out there.
    pub(crate) fn move_toolpath_to_sheet(&mut self, i: usize, sheet: usize) {
        if i >= self.doc.toolpaths.len() || sheet >= self.doc.sheet_count() || self.doc.toolpaths[i].sheet as usize == sheet {
            return;
        }
        self.checkpoint();
        let from = self.doc.toolpaths[i].sheet as usize;
        let t = &mut self.doc.toolpaths[i];
        t.sheet = sheet as u8;
        t.group = None;
        let name = t.op.name.clone();
        let same = serde_json::to_string(self.doc.sheet_job(from)).ok() == serde_json::to_string(self.doc.sheet_job(sheet)).ok();
        self.selected_tp = None;
        self.status = if same {
            tf!("{} moved to {}.", name, self.doc.sheet_name(sheet))
        } else {
            tf!("{} moved to {}, whose material differs: recalculate it there before saving.", name, self.doc.sheet_name(sheet))
        };
        self.dirty = true;
    }

    /// Moves toolpath `i` to the other face of a two-sided job, out of its group. Each face is
    /// drawn as seen from its own side, so the moves stay where they are on the screen.
    pub(crate) fn move_toolpath_to_other_face(&mut self, i: usize) {
        if i >= self.doc.toolpaths.len() || !self.doc.job.two_sided {
            return;
        }
        self.checkpoint();
        let t = &mut self.doc.toolpaths[i];
        t.face = 1 - t.face.min(1);
        t.group = None;
        let (name, face) = (t.op.name.clone(), t.face);
        self.selected_tp = None;
        self.status = if face == 0 { tf!("{} moved to the top face.", name) } else { tf!("{} moved to the bottom face.", name) };
        self.dirty = true;
    }

    /// A toolpath's machining time, counting the slower corners when they're asked for.
    pub(crate) fn toolpath_seconds(&self, t: &Toolpath, rapid: f64) -> f64 {
        // Fast moves go round the no-go zones, as the machine does.
        let round = self.moves_round_zones(&t.moves, t.op.tool.dia);
        let moves = toolpath::working_moves(&round);
        // The moves are in the job's units: the tool's rates too.
        let tool = &t.op.tool.in_units(self.doc.job.units == Units::Mm);
        // The machine in use: its own fast moves, fastest cut and acceleration, in the job's units.
        if let Some((rapid, max_feed, accel)) = self.machine_rates() {
            let seconds = if self.output.corner_slow && t.kept_steps.is_none() {
                let (split, slow) = toolpath::slow_corners(moves, tool.dia, self.output.corner_share, toolpath::CORNER_REACH);
                toolpath::estimate_moving(&split, tool, rapid, max_feed, accel, t.op.dwell, Some(&slow))
            } else {
                toolpath::estimate_moving(moves, tool, rapid, max_feed, accel, t.op.dwell, None)
            };
            return seconds;
        }
        if self.output.corner_slow && t.kept_steps.is_none() {
            let (split, slow) = toolpath::slow_corners(moves, tool.dia, self.output.corner_share, toolpath::CORNER_REACH);
            return toolpath::estimate_with(&split, tool, rapid, t.op.dwell, Some(&slow));
        }
        toolpath::estimate_seconds(moves, tool, rapid, t.op.dwell)
    }

    /// The fast moves' rate for the usual estimate, in the job's units a minute.
    pub(crate) fn usual_rapid(&self) -> f64 {
        if self.doc.job.units == Units::Inches {
            toolpath::RAPID_RATE_MM / 25.4
        } else {
            toolpath::RAPID_RATE_MM
        }
    }

    /// The machine in use's fast moves and fastest cut (a minute) and its acceleration (a second
    /// squared), in the job's units; None without a machine, or one whose fast moves aren't given.
    pub(crate) fn machine_rates(&self) -> Option<(f64, f64, f64)> {
        let m = self.machine_in_use().filter(|m| m.rapid > 0.0)?;
        let k = if self.doc.job.units == Units::Inches { 1.0 / 25.4 } else { 1.0 };
        Some((m.rapid * k, m.max_feed * k, m.accel * k))
    }

    /// How the machine file places a point of the job: less the origin, raised by `z_shift`, times
    /// the scale, as every writer does.
    pub(crate) fn output_space(&self) -> (P, f64, f64) {
        let j = &self.doc.job;
        let job_metric = j.units == Units::Mm;
        let scale = if let Some(def) = self.post_def(self.posts.index) {
            match (job_metric, def.metric.unwrap_or(job_metric)) {
                (true, false) => 1.0 / 25.4,
                (false, true) => 25.4,
                _ => 1.0,
            }
        } else if self.is_planetcnc() {
            if job_metric {
                1.0
            } else {
                25.4
            }
        } else {
            let (_, _, metric) = toolpath::POSTS[self.posts.index.min(toolpath::POSTS.len() - 1)];
            match (job_metric, metric) {
                (true, false) => 1.0 / 25.4,
                (false, true) => 25.4,
                _ => 1.0,
            }
        };
        (j.origin(), if j.z_on_bed { j.thickness } else { 0.0 }, scale)
    }

    /// The machine file's text for these toolpaths.
    pub(crate) fn gcode_from(&self, chosen: &[&Toolpath], file_name: &str) -> Option<String> {
        if chosen.is_empty() {
            return None;
        }
        // Groups to optimise go in the file in their shortest order (not when starting again
        // from a cut, which follows the toolpaths as they are).
        let optimised = if self.resume.from.is_none() { self.optimized_for_output(chosen) } else { None };
        let refs: Vec<&Toolpath> = match &optimised {
            Some(list) => list.iter().collect(),
            None => chosen.to_vec(),
        };
        let chosen = refs.as_slice();
        let machine = self.doc.machine_on_job();
        // A post processor file sends the machine home itself, in its header and footer if it wants to.
        let own_format = self.posts.index < toolpath::POSTS.len();
        let routes: Vec<(Vec<Move>, Option<Vec<crate::arcs::Step>>)> = chosen
            .iter()
            .enumerate()
            .map(|(k, t)| {
                toolpath::route_in_file(
                    &t.moves,
                    t.kept_steps.as_ref().map(|s| s.as_slice()),
                    machine.home,
                    own_format && k == 0,
                    own_format && k + 1 == chosen.len(),
                )
            })
            .collect();
        // Fast moves go round the no-go zones: within each toolpath, and from one toolpath to the
        // next, clear of the larger of the two tools. Paths kept as exact arcs stay as they are.
        let mut routes = routes;
        if !self.doc.no_go.is_empty() {
            for k in 0..routes.len() {
                if routes[k].1.is_some() {
                    continue;
                }
                let dia = chosen[k].op.tool.dia.max(if k > 0 { chosen[k - 1].op.tool.dia } else { 0.0 });
                let loops = self.zone_loops(dia);
                let mut moves = crate::nogo::detour(&routes[k].0, &loops);
                if let (Some(prev), Some(first)) = (k.checked_sub(1).and_then(|j| routes[j].0.last().copied()), moves.first().copied()) {
                    if first.rapid {
                        let z = prev.p[2].max(first.p[2]);
                        let link: Vec<Move> = crate::nogo::way_round([prev.p[0], prev.p[1]], [first.p[0], first.p[1]], &loops)
                            .into_iter()
                            .map(|q| Move { p: [q[0], q[1], z], rapid: true, join: false })
                            .collect();
                        moves.splice(0..0, link);
                    }
                }
                routes[k].0 = moves;
            }
        }
        // Slower near tight corners, when asked: the moves there are split off first. Paths that
        // keep exact arcs from another program's file stay as they are.
        type Route = (Vec<Move>, Option<Vec<crate::arcs::Step>>, Option<toolpath::SlowMoves>);
        let routes: Vec<Route> = chosen
            .iter()
            .zip(routes)
            .map(|(t, (moves, steps))| match (self.output.corner_slow, &steps) {
                (true, None) => {
                    let (moves, slow) = toolpath::slow_corners(&moves, t.op.tool.dia, self.output.corner_share, toolpath::CORNER_REACH);
                    (moves, None, Some(slow))
                }
                _ => (moves, steps, None),
            })
            .collect();
        let items: Vec<toolpath::PostPath> = chosen
            .iter()
            .zip(&routes)
            .map(|(t, (moves, steps, slow))| toolpath::PostPath {
                name: t.op.name.as_str(),
                tool: &t.op.tool,
                moves: moves.as_slice(),
                dwell: t.op.dwell,
                steps: steps.as_deref(),
                notes: t.op.notes.as_str(),
                slow: slow.as_ref(),
            })
            .collect();
        let j = &self.doc.job;
        if let Some(def) = self.post_def(self.posts.index) {
            let job_metric = j.units == Units::Mm;
            let scale = match (job_metric, def.metric.unwrap_or(job_metric)) {
                (true, false) => 1.0 / 25.4,
                (false, true) => 25.4,
                _ => 1.0,
            };
            let (date, time) = crate::postp::now_strings();
            let info = crate::postp::PostJob {
                origin: j.origin(),
                z_shift: if j.z_on_bed { j.thickness } else { 0.0 },
                scale,
                metric: def.metric.unwrap_or(job_metric),
                blend: (self.output.blend && self.post_takes_blend()).then_some(if def.metric.unwrap_or(job_metric) {
                    self.output.blend_mm
                } else {
                    self.output.blend_mm / 25.4
                }),
                size: [j.width, j.height, j.thickness],
                home: machine.home,
                safe_z: machine.safe_z,
                file_name,
                notes: &self.doc.notes,
                date,
                time,
            };
            let tol = if job_metric { 0.012 } else { 0.0005 };
            return Some(crate::postp::render(def, &items, &info, self.output.arcs.then_some(tol)));
        }
        if self.is_planetcnc() {
            let scale = if j.units == Units::Mm { 1.0 } else { 25.4 };
            let (date, time) = crate::postp::now_strings();
            // This file never visits the home position, not even at its start and end.
            let planet: Vec<(Vec<Move>, Option<toolpath::SlowMoves>)> = chosen
                .iter()
                .map(|t| match (self.output.corner_slow, &t.kept_steps) {
                    (true, None) => {
                        let (moves, slow) =
                            toolpath::slow_corners(&t.moves, t.op.tool.dia, self.output.corner_share, toolpath::CORNER_REACH);
                        (moves, Some(slow))
                    }
                    _ => (t.moves.to_vec(), None),
                })
                .collect();
            let items: Vec<toolpath::PostPath> = chosen
                .iter()
                .zip(&planet)
                .map(|(t, (moves, slow))| toolpath::PostPath {
                    name: t.op.name.as_str(),
                    tool: &t.op.tool,
                    moves: moves.as_slice(),
                    dwell: t.op.dwell,
                    steps: t.kept_steps.as_ref().map(|s| s.as_slice()),
                    notes: t.op.notes.as_str(),
                    slow: slow.as_ref(),
                })
                .collect();
            let info = crate::planetcnc::PlanetJob {
                name: file_name,
                created: format!("{date} {time}"),
                material: [j.width * scale, j.height * scale, j.thickness * scale],
                origin: j.origin(),
                z_shift: if j.z_on_bed { j.thickness } else { 0.0 },
                scale,
                arcs: self.output.arcs.then_some(if j.units == Units::Mm { 0.012 } else { 0.0005 }),
            };
            return Some(crate::planetcnc::gcode(&items, &info));
        }
        let (_, _, metric) = toolpath::POSTS[self.posts.index.min(toolpath::POSTS.len() - 1)];
        let scale = match (j.units == Units::Mm, metric) {
            (true, false) => 1.0 / 25.4,
            (false, true) => 25.4,
            _ => 1.0,
        };
        Some(toolpath::gcode(
            &items,
            &toolpath::PostSettings {
                inches: !metric,
                origin: j.origin(),
                z_shift: if j.z_on_bed { j.thickness } else { 0.0 },
                scale,
                arcs: self.output.arcs.then_some(if j.units == Units::Mm { 0.012 } else { 0.0005 }),
                blend: (self.output.blend && self.post_takes_blend()).then_some(if metric {
                    self.output.blend_mm
                } else {
                    self.output.blend_mm / 25.4
                }),
            },
        ))
    }

    // ----- Carve preview -----

    pub fn preview(&mut self, queue: Vec<usize>) {
        if queue.is_empty() {
            self.status = crate::i18n::tr("Create a toolpath first.").into();
            return;
        }
        // A toolpath made before the material got thinner would go through it now.
        self.warn_if_too_deep(&queue);
        self.surface.preview_started = Some(crate::platform::Instant::now());
        self.surface.preview_seconds = None;
        self.carve.undo = self.carve.sim.clone();
        self.ensure_sim();
        // Optimised groups carve in the order the machine file cuts them.
        let chosen: Vec<&Toolpath> = queue.iter().filter_map(|i| self.doc.toolpaths.get(*i)).collect();
        let staged: Vec<(usize, Toolpath)> = self
            .optimized_with_origin(&chosen)
            .map(|list| list.into_iter().map(|(o, t)| (queue.get(o).copied().unwrap_or(o), t)).collect())
            .unwrap_or_default();
        let queue = if staged.is_empty() { queue } else { (0..staged.len()).collect() };
        self.carve.anim = Anim { queue, at: 0, step: 0, playing: true, tool_at: None, rush: false, staged };
        self.view3d = true;
        if !self.carve.animate {
            self.rush_preview();
        }
    }

    /// How many points the carve preview uses: fine enough for the job's smallest tool to look like
    /// itself, however big the sheet, up to what a modest computer can hold.
    pub(crate) fn sim_points(&self) -> usize {
        use crate::relief::ToolKind;
        let j = &self.doc.job;
        let finest = self
            .doc
            .toolpaths
            .iter()
            .map(|t| {
                let tool = &t.op.tool;
                // A V-bit's point is far finer than its width.
                let per_tool = if matches!(tool.kind, ToolKind::VBit | ToolKind::Engraving) { 32.0 } else { 8.0 };
                tool.dia / per_tool
            })
            .filter(|c| *c > 0.0)
            .fold(f64::MAX, f64::min);
        let wanted = if finest == f64::MAX { 0.0 } else { j.width * j.height / (finest * finest) };
        (wanted.ceil() as usize).clamp(1_000_000, self.surface.quality.most_points())
    }

    fn ensure_sim(&mut self) {
        if self.carve.sim.is_none() {
            let points = self.sim_points();
            let j = &self.doc.job;
            let sim = Sim::new(j.width, j.height, j.thickness, points);
            self.carve.tag = vec![255; sim.grid.data.len()];
            self.carve.sim = Some(sim);
        }
    }

    /// Chooses how much the 3D view may use, and remembers it for next time. A carve already made
    /// keeps its points until it's reset; only its picture changes.
    pub fn set_quality3d(&mut self, quality: Quality3d) {
        self.surface.quality = quality;
        crate::settings::write("3d-quality.txt", quality.name());
    }

    pub fn reset_preview(&mut self) {
        self.carve.sim = None;
        self.carve.undo = None;
        self.carve.floor = None;
        self.carve.anim = Anim::default();
        self.bump_surface();
    }

    pub fn undo_preview(&mut self) {
        self.carve.sim = self.carve.undo.take();
        self.carve.anim = Anim::default();
        self.bump_surface();
    }

    pub fn rewind_preview(&mut self) {
        let queue = std::mem::take(&mut self.carve.anim.queue);
        let staged = std::mem::take(&mut self.carve.anim.staged);
        self.carve.sim = self.carve.undo.clone();
        self.carve.tag.clear();
        if let Some(s) = &self.carve.sim {
            self.carve.tag = vec![255; s.grid.data.len()];
        }
        self.ensure_sim();
        self.carve.anim = Anim { queue, at: 0, step: 0, playing: false, tool_at: None, rush: false, staged };
        self.bump_surface();
    }

    /// Goes to the end of the carve: at once for the tests, otherwise a little at each frame.
    pub fn rush_preview(&mut self) {
        if self.surface.in_background {
            self.carve.anim.playing = true;
            self.carve.anim.rush = true;
        } else {
            self.finish_preview();
        }
    }

    /// Carves only this share (0 to 1) of the moves of the preview just started, and stops there
    /// with the tool where it got to: for pictures of the carving under way (the website's).
    pub fn carve_share(&mut self, share: f64) {
        let total: usize =
            self.carve.anim.queue.iter().filter_map(|i| self.queued(*i)).map(|t| toolpath::working_moves(&t.moves).len()).sum();
        let target = ((total as f64) * share.clamp(0.0, 1.0)).round() as usize;
        self.carve.anim.playing = true;
        if target > 0 {
            self.advance_preview(target);
        }
        self.carve.anim.playing = false;
        self.bump_surface();
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// Carries the preview on to this share (0 to 1) of its moves, from wherever it is, and stops
    /// there with the tool shown: for a series of pictures of the carving under way.
    pub fn carve_to(&mut self, share: f64) {
        let counts: Vec<usize> =
            self.carve.anim.queue.iter().map(|i| self.queued(*i).map_or(0, |t| toolpath::working_moves(&t.moves).len())).collect();
        let total: usize = counts.iter().sum();
        let done: usize = counts.iter().take(self.carve.anim.at).sum::<usize>() + self.carve.anim.step;
        let target = ((total as f64) * share.clamp(0.0, 1.0)).round() as usize;
        if target > done {
            self.carve.anim.playing = true;
            self.advance_preview(target - done);
            self.carve.anim.playing = false;
            self.bump_surface();
        }
    }

    pub fn finish_preview(&mut self) {
        self.carve.anim.playing = true;
        while self.advance_preview(usize::MAX) {}
        self.bump_surface();
    }

    /// Preview All Sides: every toolpath, shown or not, the active side's first and
    /// then the other side's, and the active side is the one looked at afterwards. Here the active
    /// side's toolpaths carve as usual and the other side's carve a block of their own, as seen from
    /// that side. Turned over the way the job flips, wherever the two meet the material is gone, so
    /// what shows is the active side with every hole that goes right through.
    pub fn preview_all_sides(&mut self) {
        let face = self.doc.active_face;
        let top: Vec<usize> = (0..self.doc.toolpaths.len()).filter(|&i| self.doc.toolpaths[i].face == face).collect();
        let bottom: Vec<usize> = (0..self.doc.toolpaths.len()).filter(|&i| self.doc.toolpaths[i].face != face).collect();
        if top.is_empty() && bottom.is_empty() {
            self.status = crate::i18n::tr("Create a toolpath first.").into();
            return;
        }
        let points = self.sim_points();
        let j = self.doc.job.clone();
        let mut under = Sim::new(j.width, j.height, j.thickness, points);
        for &i in &bottom {
            let tp = &self.doc.toolpaths[i];
            let moves = toolpath::working_moves(&tp.moves);
            let tool = &tp.op.tool;
            let cutter = relief::Cutter::new(tool.kind, tool.dia, tool.angle, under.grid.cell);
            for w in moves.windows(2) {
                if !w[1].rapid && (w[0].p[2] < 0.0 || w[1].p[2] < 0.0) {
                    under.cut_move(&cutter, &mut [], w[0].p, w[1].p, 0);
                }
            }
        }
        self.carve.sim = None;
        self.carve.floor = Some(under);
        // The Multi-Sided View is turned on when this is done.
        self.carve.multi_sided = true;
        if top.is_empty() {
            self.ensure_sim();
            self.join_sides();
            self.view3d = true;
            self.bump_surface();
        } else {
            self.preview(top);
        }
    }

    /// Takes away the material wherever the bottom side's carve reaches up to the top side's.
    fn join_sides(&mut self) {
        let (Some(sim), Some(under)) = (self.carve.sim.as_mut(), self.carve.floor.as_ref()) else { return };
        let (w, h, around_y) = (self.doc.job.width, self.doc.job.height, self.doc.job.flip_around_y);
        let t = sim.thickness;
        let (nx, ny, cell) = (sim.grid.nx, sim.grid.ny, sim.grid.cell);
        for iy in 0..ny {
            for ix in 0..nx {
                let (x, y) = (ix as f64 * cell, iy as f64 * cell);
                // Where this spot is on the other side once the block is turned over (the same
                // either way: turning over twice puts everything back).
                let (bx, by) = if around_y { (w - x, y) } else { (x, h - y) };
                let floor = -t - under.grid.sample(bx, by);
                let i = iy * nx + ix;
                if under.grid.sample(bx, by) < -1e-4 && sim.grid.data[i] <= floor + 1e-4 {
                    sim.grid.data[i] = -t;
                    sim.walls[i] = relief::LEVEL;
                }
            }
        }
    }

    /// Cuts up to `budget` moves; returns true while more remain.
    pub fn advance_preview(&mut self, budget: usize) -> bool {
        if self.carve.sim.is_none() {
            return false;
        }
        let more = self.advance_cuts(budget);
        if !more && self.carve.floor.is_some() {
            self.join_sides();
        }
        more
    }

    fn advance_cuts(&mut self, budget: usize) -> bool {
        let Some(sim) = self.carve.sim.as_mut() else { return false };
        let mut left = budget;
        while left > 0 {
            let Some(&index) = self.carve.anim.queue.get(self.carve.anim.at) else {
                self.carve.anim.playing = false;
                self.carve.anim.tool_at = None;
                return false;
            };
            let origin =
                if self.carve.anim.staged.is_empty() { index } else { self.carve.anim.staged.get(index).map_or(index, |(o, _)| *o) };
            let tp = if self.carve.anim.staged.is_empty() {
                self.doc.toolpaths.get(index)
            } else {
                self.carve.anim.staged.get(index).map(|(_, t)| t)
            };
            let Some(tp) = tp else {
                self.carve.anim.at += 1;
                continue;
            };
            let all_moves = tp.moves.clone();
            let moves = toolpath::working_moves(&all_moves);
            let tool = &tp.op.tool;
            let cutter = relief::Cutter::new(tool.kind, tool.dia, tool.angle, sim.grid.cell);
            let tag = origin.min(254) as u8;
            let end = self.carve.anim.step.saturating_add(left).min(moves.len());
            let from = self.carve.anim.step.max(1);
            for i in from..end {
                let (a, b) = (moves[i - 1], moves[i]);
                if !b.rapid && (a.p[2] < 0.0 || b.p[2] < 0.0) {
                    sim.cut_move(&cutter, &mut self.carve.tag, a.p, b.p, tag);
                }
            }
            left -= (end - self.carve.anim.step.min(end)).max(1).min(left);
            self.carve.anim.step = end;
            if end >= moves.len() {
                self.carve.anim.at += 1;
                self.carve.anim.step = 0;
                self.carve.anim.tool_at = None;
            } else {
                self.carve.anim.tool_at = Some((moves[end.saturating_sub(1)].p, origin));
                return true;
            }
        }
        self.carve.anim.at < self.carve.anim.queue.len()
    }
}

pub const TOOLPATH_COLOURS: [[u8; 3]; 6] = [[226, 92, 72], [72, 134, 226], [86, 176, 96], [226, 176, 62], [160, 96, 206], [62, 184, 190]];
