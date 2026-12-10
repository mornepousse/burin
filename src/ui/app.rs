//! The program's state: `App` and its starting values. What it is made of lives in the files
//! re-exported here, so every path through `crate::app` keeps working.

use crate::geom::{Path, P};
use crate::relief::{self, Grid, Sim};
use crate::toolpath::{self};
use std::path::PathBuf;

pub use crate::app_state::*;
pub use crate::doc::*;
pub use crate::form_types::*;
pub use crate::settings_io::*;
pub use crate::toolpath_ops::*;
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
