//! Undo and redo, new, open and save a project (including reading a saved project file back into a document), the sample project, and the helpers that turn saved toolpaths back into this program's types.

use crate::arcs::Step;
use crate::cam::toolpath::{self, default_tools, Move, Op, OpKind, Tool};
use crate::geom::{self, Path, P};
use crate::model3d::relief::{self, Combine, Profile};
use crate::ui::app::*;
use std::path::PathBuf;
use std::sync::Arc;

/// For a start corner counted along the rows of the box, top to bottom, its place going round
/// the box from the top left (place numbers, no unit).
const ROUND_THE_BOX: [u8; 8] = [0, 1, 2, 7, 3, 6, 5, 4];

/// How much further than the tool's radius, allowance and lead a saved contour may run from its
/// shapes and still count as made from them. The contours seen made from other shapes ran 60 mm
/// and more from theirs.
const FOLLOW_SLACK: f64 = 2.0;

type Sides = Vec<([f64; 2], [f64; 2])>;

impl App {
    pub(crate) fn checkpoint(&mut self) {
        self.undo.keep(&mut self.doc);
        self.redo.clear();
        self.dirty = true;
    }

    pub(crate) fn do_undo(&mut self) {
        let was = self.doc.job.clone();
        if self.undo.back(&mut self.doc, &mut self.redo) {
            self.after_history();
            self.after_job_history(&was);
            self.status = crate::i18n::tr("Undid the last change").into();
        }
    }

    pub(crate) fn do_redo(&mut self) {
        let was = self.doc.job.clone();
        if self.redo.back(&mut self.doc, &mut self.undo) {
            self.after_history();
            self.after_job_history(&was);
            self.status = crate::i18n::tr("Redid the change").into();
        }
    }

    /// Undo or redo may have changed the sheet itself: fit the view to it again.
    fn after_job_history(&mut self, was: &Job) {
        let j = &self.doc.job;
        if (was.width, was.height, was.thickness, was.units) != (j.width, j.height, j.thickness, j.units) {
            self.view2d.auto_fit = true;
            self.view2d.rect = egui::Rect::NOTHING;
            self.carve.sim = None;
            self.bump_surface();
        }
    }

    fn after_history(&mut self) {
        self.rules.selected = None;
        self.rules.hover = None;
        self.rules.note = None;
        self.envelope = None;
        self.pictures.trace_preview = Arc::new(Vec::new());
        let ids: Vec<u64> = self.doc.vectors.iter().map(|v| v.id).collect();
        self.selected.retain(|s| ids.contains(s));
        self.model_dirty = true;
        self.selected_tp = self.selected_tp.filter(|i| *i < self.doc.toolpaths.len());
        self.selected_comp = self.selected_comp.filter(|i| *i < self.doc.components.len());
        self.dirty = true;
    }

    pub(crate) fn new_file(&mut self) {
        self.doc = Doc::default();
        // This computer's own tool list, when one is kept.
        if let Some((tools, groups)) = saved_tools() {
            (self.doc.tools, self.doc.tool_groups) = (tools, groups);
        }
        if self.metric_by_default {
            self.doc.set_units(Units::Mm);
            (self.doc.job.width, self.doc.job.height, self.doc.job.thickness) = (600.0, 400.0, 18.0);
        }
        // The material of the last new job.
        if let Some(saved) = saved_new_job() {
            if saved.units != self.doc.job.units {
                self.doc.set_units(saved.units);
            }
            saved.apply(&mut self.doc.job);
        }
        self.reset_state();
        self.screen = Screen::Work;
        self.left = LeftForm::Job { backup: None, first: true };
        self.status = crate::i18n::tr("Ready").into();
    }

    pub(crate) fn reset_state(&mut self) {
        self.handles_on = None;
        self.adjust_piece = false;
        self.stale.ask = false;
        self.stale.all = false;
        self.recalc = None;
        self.surface.job = None;
        self.undo.clear();
        self.redo.clear();
        self.selected.clear();
        self.selected_tp = None;
        self.selected_comp = None;
        self.carve.sim = None;
        self.carve.undo = None;
        self.carve.anim = Anim::default();
        self.model = None;
        self.model_dirty = true;
        self.view3d = false;
        self.right = RightMode::List;
        self.left_tab = LeftTab::Drawing;
        self.left = LeftForm::None;
        self.tool = Tool2::Select;
        // Fitted again even when the window hasn't changed size: another job opened in it.
        self.view2d.auto_fit = true;
        self.view2d.rect = egui::Rect::NOTHING;
        self.path = None;
        self.dirty = false;
        self.measure.line = None;
        self.envelope = None;
        self.pictures.trace_preview = Arc::new(Vec::new());
        self.pictures.active = 0;
        self.bump_surface();
    }

    /// The 3D view's choices that are kept between sessions.
    pub(crate) fn view_prefs(&self) -> crate::ui::model::viewprefs::ViewPrefs {
        crate::ui::model::viewprefs::ViewPrefs {
            draw_origin: self.shown.origin,
            draw_block: self.shown.block,
            shaded_background: self.shown.shaded_background,
            flat: self.shown.flat,
            drawing3d: self.shown.drawing3d,
            live_help: self.shown.live_help,
        }
    }

    pub(crate) fn bump_surface(&mut self) {
        self.surface.rev += 1;
    }

    pub(crate) fn save_to(&mut self, path: PathBuf) -> Result<(), String> {
        let text = self.doc.to_text()?;
        if crate::platform::WEB {
            // A download: the browser keeps it, and there's nothing on disk to back up or replace.
            crate::platform::write(&path, text).map_err(|e| tf!("Could not save {}: {e}", path.display()))?;
            self.status = tf!("Saved {}", path.display());
            self.path = Some(path);
            self.dirty = false;
            return Ok(());
        }
        // The version being replaced is kept first. If that fails, the save still goes ahead.
        let no_backup = self.backup_before_saving(&path, text.as_bytes());
        // Written beside it first: a full disk or a crash must not cost the copy already there.
        let beside = path.with_extension("burin-saving");
        let written = crate::platform::write(&beside, text).and_then(|()| std::fs::rename(&beside, &path));
        if let Err(e) = written {
            let _ = std::fs::remove_file(&beside);
            return Err(tf!("Could not save {}: {e}", path.display()));
        }
        self.status = tf!("Saved {}", path.display());
        if let Some(why) = no_backup {
            self.status = format!("{}. {why}", self.status);
        }
        self.remember(path.clone());
        self.path = Some(path);
        self.dirty = false;
        Ok(())
    }

    /// Starts a new job from a .crv3d project file: its material, layers, shapes and toolpaths.
    pub(crate) fn open_project(&mut self, path: &std::path::Path) -> Result<(), String> {
        let bytes = crate::platform::read(path).map_err(|e| tf!("Could not open {}: {e}", path.display()))?;
        let p = crate::model3d::crv3d::read(&bytes)?;
        let mut doc = Doc::default();
        let (w, h) = (p.max[0] - p.min[0], p.max[1] - p.min[1]);
        // Everything here counts from the sheet's bottom left corner.
        let shift = [-p.min[0], -p.min[1]];
        let j = &mut doc.job;
        j.units = Units::Mm;
        j.width = w;
        j.height = h;
        j.thickness = p.max[2] - p.min[2];
        // Zero at the bottom of the material means the machine bed.
        j.z_on_bed = p.max[2] > 0.0 && p.min[2] >= 0.0;
        // Cut from two sides, and turned over around which axis. A rotary job
        // opens as one side: Burin has no rotary jobs.
        j.two_sided = p.job_type == 1;
        j.flip_around_y = p.side_flip != 0;
        j.datum = match p.datum {
            1 => Datum::BottomRight,
            2 => Datum::TopRight,
            3 => Datum::TopLeft,
            4 => Datum::Centre,
            _ => Datum::BottomLeft,
        };
        // The machine's zero stays exactly where the file has it, even off the named spot.
        j.use_offset = false;
        let named = j.origin();
        let gap = [named[0] - shift[0], named[1] - shift[1]];
        if gap[0].abs() > crate::geom::NEAR || gap[1].abs() > crate::geom::NEAR {
            j.use_offset = true;
            j.offset = gap;
        }
        if !p.layers.is_empty() {
            doc.layers = p
                .layers
                .iter()
                .map(|l| {
                    let mut layer = Layer::named(&l.name);
                    // Black reads as the usual ink on the sheet.
                    if l.color != [0, 0, 0] {
                        layer.color = l.color;
                    }
                    layer
                })
                .collect();
        }
        let mut by_mark: std::collections::HashMap<[u8; 16], u64> = std::collections::HashMap::new();
        // The tabs put on each shape, by the shape's id.
        let mut tabs_of: std::collections::HashMap<u64, Vec<P>> = std::collections::HashMap::new();
        // Shapes with impossible numbers (a damaged file) are left out, and said so.
        let mut impossible = 0;
        for (i, (layer, outline)) in p.shapes.iter().enumerate() {
            let mut outline = outline.clone();
            for q in &mut outline.pts {
                *q = [q[0] + shift[0], q[1] + shift[1]];
            }
            if !crate::geom::sane(&outline.pts) {
                impossible += 1;
                continue;
            }
            doc.active_layer = *layer;
            // The letters of one text block share its mark: they stay one object.
            let same = p
                .marks
                .get(i)
                .filter(|m| p.texts.contains(m) && i > 0 && p.marks.get(i - 1) == Some(*m))
                .and_then(|m| by_mark.get(m).copied());
            if let Some(v) = same.and_then(|id| doc.vectors.iter_mut().find(|v| v.id == id)) {
                v.paths.push(outline);
                continue;
            }
            let id = doc.add_vector(vec![outline], Prim::Free);
            if let Some(mark) = p.marks.get(i) {
                by_mark.insert(*mark, id);
            }
            if let Some(spots) = p.tabs.get(i).filter(|t| !t.is_empty()) {
                tabs_of.insert(id, spots.iter().map(|q| [q[0] + shift[0], q[1] + shift[1]]).collect::<Vec<_>>());
            }
        }
        doc.active_layer = 0;
        // Heights in the file count from where its Z zero is; here they count from the top.
        let down = if doc.job.z_on_bed { doc.job.thickness } else { 0.0 };
        let palette = [[80, 150, 230], [230, 120, 70], [90, 190, 120], [200, 110, 200], [220, 190, 70], [90, 190, 200]];
        for (k, saved) in p.toolpaths.iter().enumerate() {
            // The file holds these at single precision: more decimals would only be noise.
            let tidy = |v: f64| (v * 10_000.0).round() / 10_000.0;
            let place = |q: [f64; 3]| [tidy(q[0] + shift[0]), tidy(q[1] + shift[1]), tidy(q[2] - down)];
            if k == 0 {
                doc.machine.safe_z = saved.safe_z - down;
                doc.machine.plunge_gap = saved.plunge_gap - down;
                // Kept from the zero, as the file's own moves are in the job's coordinates.
                let (home, zero) = (place(saved.home), doc.job.origin());
                doc.machine.home = [home[0] - zero[0], home[1] - zero[1], home[2]];
            }
            let tool = saved_tool(saved);
            let op_kind = saved_kind(&saved.kind);
            let sources: Vec<u64> = saved.sources.iter().filter_map(|m| by_mark.get(m).copied()).collect();
            let paths: Vec<Path> =
                sources.iter().filter_map(|id| doc.vectors.iter().find(|v| v.id == *id)).flat_map(|v| v.paths.iter().cloned()).collect();
            // The file counts its cut depth and passes from the start depth; here they count from the top.
            let mut op = toolpath::blank_op(op_kind, saved.name.clone(), tool, saved.start_depth + saved.cut_depth, paths);
            op.start_depth = saved.start_depth;
            op.passes = saved.passes.iter().map(|d| d + saved.start_depth).collect();
            op.allowance = saved.allowance;
            op.dwell = saved.dwell;
            op.notes = saved.notes.clone();
            // Only a toolpath that can be made again the same way follows its shapes. Others keep
            // their moves as saved: V-carves, and those made partly from shapes since removed.
            let can_follow = (saved.kind.starts_with("Profile") || saved.kind == "Pocket" || saved.kind == "Drill")
                && !saved.options.area_clear
                && !saved.options.special;
            let whole = !sources.is_empty() && sources.len() == saved.sources.len();
            op.tab_spots = sources.iter().filter_map(|id| tabs_of.get(id)).flatten().copied().collect();
            op.source = if can_follow && whole { sources } else { Vec::new() };
            saved_options(&mut op, &saved.options);
            if saved.kind.ends_with("Inside") {
                op.side = toolpath::Side::Inside;
            } else if saved.kind.ends_with("On") {
                op.side = toolpath::Side::On;
            }
            // Joins are marked on the file's own straight moves; the same start and end mark them here.
            let mut joins: std::collections::HashSet<([u64; 3], [u64; 3])> = std::collections::HashSet::new();
            let mut was: Option<[f64; 3]> = None;
            for step in &saved.steps {
                let end = match step {
                    crate::arcs::Step::Straight(m) => {
                        if let (true, Some(from)) = (m.join, was) {
                            joins.insert((from.map(f64::to_bits), m.p.map(f64::to_bits)));
                        }
                        m.p
                    }
                    crate::arcs::Step::Arc { end, .. } => *end,
                };
                was = Some(end);
            }
            let descents = fast_descents(&saved.moves, saved.plunge_gap);
            let moves: Vec<Move> = descents
                .iter()
                .enumerate()
                .map(|(i, &(q, rapid))| {
                    let join = !rapid && i > 0 && joins.contains(&(descents[i - 1].0.map(f64::to_bits), q.map(f64::to_bits)));
                    Move { p: place(q), rapid, join }
                })
                .collect();
            // A contour saved before its drawing changed: its moves cut shapes that aren't these.
            // Such moves are kept as they are, but with no shapes of
            // their own, so the toolpath shows as needing Recalculate.
            if saved.kind.starts_with("Profile")
                && !op.source.is_empty()
                && !kept_moves_follow(
                    &op.paths,
                    &moves,
                    op.tool.dia / 2.0 + op.allowance.abs() + if op.lead { op.lead_length() } else { 0.0 }.max(op.overcut) + FOLLOW_SLACK,
                )
            {
                op.paths = Vec::new();
            }
            let moves = Arc::new(moves);
            let steps: Vec<crate::arcs::Step> = fast_descent_steps(&saved.steps, saved.plunge_gap)
                .into_iter()
                .map(|s| match s {
                    crate::arcs::Step::Straight(m) => crate::arcs::Step::Straight(Move { p: place(m.p), rapid: m.rapid, join: m.join }),
                    crate::arcs::Step::Arc { end, centre, counter_clockwise } => {
                        let c = place([centre[0], centre[1], 0.0]);
                        crate::arcs::Step::Arc { end: place(end), centre: [c[0], c[1]], counter_clockwise }
                    }
                })
                .collect();
            doc.toolpaths.push(Toolpath {
                group: None,
                op,
                visible: true,
                kept_moves: Some(moves.clone()),
                kept_steps: Some(Arc::new(steps)),
                moves,
                color: palette[k % palette.len()],
                face: doc.active_face,
                sheet: doc.active_sheet,
            });
        }
        // A V-Carve made with a clearing tool is saved as two toolpaths of one calculation: its own
        // ("VCarveToolpath") and the clearing tool's ("AreaClearToolpath"), which are paired
        // again by the identifier they share when the V-Carve is edited. That
        // identifier isn't read here, so the pair is found by name: the clearing toolpath of the same
        // name. The V-Carve gets its clearing tool back, so a recalculation cuts the same rings.
        let base = doc.toolpaths.len() - p.toolpaths.len();
        for (k, saved) in p.toolpaths.iter().enumerate() {
            if !saved.kind.to_lowercase().contains("carve") {
                continue;
            }
            let partner = p
                .toolpaths
                .iter()
                .enumerate()
                .find(|(j, o)| *j != k && o.name == saved.name && o.kind.to_lowercase().contains("areaclear"));
            if let Some((j, _)) = partner {
                let tool = doc.toolpaths[base + j].op.tool.clone();
                let op = &mut doc.toolpaths[base + k].op;
                if op.clearance_tool.is_none() {
                    op.clearance_tool = Some(tool);
                }
                // The clearing toolpath clears the flat, which starts where the V reaches the flat
                // depth: as when Burin makes the pair, its pocket keeps that far off the shapes
                // (the plates' clearing rings lie 1.0 + the tool's radius in, a 90° V-bit at a 1 mm
                // flat).
                let (flat, half, carve_allowance) = (op.flat_depth, (op.tool.angle.to_radians() / 2.0).tan(), op.allowance);
                if flat > 0.0 && op.tool.angle >= toolpath::FLAT_TOOL_ANGLE {
                    let clear = &mut doc.toolpaths[base + j].op;
                    if clear.kind == OpKind::Pocket && clear.allowance.abs() < crate::geom::SAME {
                        clear.allowance = flat * half + carve_allowance;
                    }
                }
            }
        }
        // Last: toolpaths found their shapes by what each goes by, and still can inside a group.
        for group in &p.groups {
            if let Some(v) = saved_group(&mut doc, &by_mark, group) {
                doc.vectors.push(v);
            }
        }
        // Guide lines: straight up and down, across, or at an angle through their point.
        for g in &p.guides {
            let vertical = g.kind == 1 || g.direction[0].abs() < crate::geom::SAME;
            let across = g.kind == 2 || g.direction[1].abs() < crate::geom::SAME;
            let at = [g.point[0] + shift[0], g.point[1] + shift[1]];
            if vertical {
                doc.guides.push(crate::ui::drawing::types::Guide::straight(true, at[0]));
            } else if across {
                doc.guides.push(crate::ui::drawing::types::Guide::straight(false, at[1]));
            } else if g.direction[0].is_finite() && g.direction[1].is_finite() {
                let mut guide = crate::ui::drawing::types::Guide::straight(false, at[1]);
                guide.pivot = at[0];
                guide.set_angle(g.direction[1].atan2(g.direction[0]).to_degrees());
                doc.guides.push(guide);
            }
        }
        if !p.notes.is_empty() {
            doc.notes = p.notes.clone();
        }
        // The model's look: the nearest wood Burin has, or a solid colour close to the material's
        // (colours chosen for Burin).
        if let Some(look) = &p.look {
            let lower = look.to_lowercase();
            let wood = MATERIALS.iter().position(|m| lower.contains(&m.0.to_lowercase().split(' ').next().unwrap_or("").to_string()));
            let solid = if lower.contains("mdf") {
                Some([196, 160, 118])
            } else if lower.contains("granite") || lower.contains("black") {
                Some([46, 46, 50])
            } else if lower.contains("red") {
                Some([190, 44, 38])
            } else if lower.contains("white") {
                Some([236, 236, 232])
            } else {
                None
            };
            match (wood, solid) {
                (Some(w), _) => doc.job.material = Some(w),
                (None, Some(c)) => {
                    doc.job.material = None;
                    doc.job.solid = c;
                }
                _ => {}
            }
        }
        let (shapes, layers, toolpaths) = (p.shapes.len(), p.layers.len().max(1), p.toolpaths.len());
        self.doc = doc;
        self.reset_state();
        self.shown.guides = p.guides_shown;
        // The file's snap grid: shown or not, snapping or not, and its spacing.
        if let Some(g) = p.snap_grid {
            self.view2d.grid = g.visible;
            self.view2d.snap = g.snap;
            if g.spacing > 0.0 {
                self.view2d.grid_spacing = g.spacing;
            }
        }
        self.screen = Screen::Work;
        // A separate file from the one it came from: saving asks where. The original file is still
        // there, so nothing is lost by leaving until something here changes.
        self.path = None;
        self.dirty = false;
        self.status = tf!("{shapes} shapes on {layers} layers, {toolpaths} toolpaths.");
        if impossible > 0 {
            self.status = format!(
                "{} {}",
                self.status,
                tf!("{} shapes with impossible coordinates were left out (the file may be damaged).", impossible)
            );
        }
        if toolpaths > 0 {
            self.right_open = true;
            self.right = RightMode::List;
        }
        self.remember(path.to_path_buf());
        Ok(())
    }

    pub(crate) fn open_path(&mut self, path: PathBuf) -> Result<(), String> {
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("crv3d") || e.eq_ignore_ascii_case("crv")) {
            return self.open_project(&path);
        }
        let text = crate::platform::read_to_string(&path).map_err(|e| tf!("Could not open {}: {e}", path.display()))?;
        let mut doc = Doc::from_text(&text).map_err(|why| why.say(&path))?;
        let impossible = doc.leave_out_impossible();
        // Notes starting with a dot ask to be read each time the job is opened.
        self.notes_open = doc.notes.starts_with('.');
        self.doc = doc;
        self.reset_state();
        self.screen = Screen::Work;
        self.recalculate(false);
        self.status = tf!("Opened {}", path.display());
        if impossible > 0 {
            self.status = format!(
                "{} {}",
                self.status,
                tf!("{} shapes with impossible coordinates were left out (the file may be damaged).", impossible)
            );
        }
        self.remember(path.clone());
        self.path = Some(path);
        Ok(())
    }

    fn remember(&mut self, path: PathBuf) {
        self.recent.retain(|p| *p != path);
        self.recent.insert(0, path);
        self.recent.truncate(RECENT_FILES);
        let lines: Vec<String> = self.recent.iter().map(|p| p.display().to_string()).collect();
        crate::ui::settings::write("recent.txt", lines.join("\n"));
    }

    /// A small finished project: a plaque with raised shapes, ready to preview.
    pub(crate) fn load_sample(&mut self) {
        self.doc = Doc::default();
        self.reset_state();
        self.screen = Screen::Work;
        let border = self.doc.add_vector(
            vec![Path::closed(geom::rect([5.0, 5.0], 9.0, 9.0, 0.6))],
            Prim::Rect { c: [5.0, 5.0], w: 9.0, h: 9.0, corner: 0.6 },
        );
        let disc = self.doc.add_vector(vec![Path::closed(geom::circle([5.0, 6.0], 2.2))], Prim::Circle { c: [5.0, 6.0], r: 2.2 });
        let text = Prim::Text { at: [2.2, 1.6], height: 1.1, text: "Burin".into(), style: Default::default() };
        let word = self.doc.add_vector(text.paths(), text);
        let flat =
            ShapeForm { profile: Profile::Flat, height: 0.1, base: 0.0, combine: Combine::Add, shaping: Default::default(), editing: None };
        self.selected = vec![border];
        self.add_component(flat);
        self.selected = vec![disc];
        self.add_component(ShapeForm {
            profile: Profile::Round,
            height: 0.28,
            base: 0.0,
            combine: Combine::Add,
            shaping: Default::default(),
            editing: None,
        });
        self.refresh_model();
        self.start_op(OpKind::Finish3D);
        if let RightMode::Op { op, .. } = &mut self.right {
            op.boundary = toolpath::Boundary::Material;
            op.raster = true;
        }
        self.calculate_op();
        self.selected = vec![word];
        self.start_op(OpKind::VCarve);
        if let RightMode::Op { op, .. } = &mut self.right {
            op.project = true;
        }
        self.calculate_op();
        self.selected = vec![border];
        self.start_op(OpKind::Profile);
        if let RightMode::Op { op, .. } = &mut self.right {
            op.tabs = true;
        }
        self.calculate_op();
        self.selected.clear();
        self.selected_tp = Some(0);
        // A new start: nothing of the project before can be undone or redone into it.
        self.undo.clear();
        self.redo.clear();
        self.dirty = false;
        if self.metric_by_default {
            self.doc.set_units(Units::Mm);
            self.refresh_model();
            self.bump_surface();
        }
    }
}

/// Whether every cutting move stays within `reach` of these shapes: false for moves made from
/// other shapes than these (a drawing changed after it was calculated).
pub(crate) fn kept_moves_follow(paths: &[Path], moves: &[Move], reach: f64) -> bool {
    // Only a cut that closes on itself, as a contour round a shape does, says which shapes it was
    // made from; an open stretch of cut can't be told apart from part of one.
    let mut closes = false;
    let mut start: Option<[f64; 3]> = None;
    for w in moves.windows(2) {
        if w[1].rapid {
            start = None;
            continue;
        }
        let s = *start.get_or_insert(w[0].p);
        if (w[1].p[0] - s[0]).hypot(w[1].p[1] - s[1]) < 0.01 && (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1]) > 0.0 {
            closes = true;
            break;
        }
    }
    if !closes {
        return true;
    }
    let cell = reach.max(1.0) * 2.0;
    let key = |q: [f64; 2]| ((q[0] / cell).floor() as i64, (q[1] / cell).floor() as i64);
    // The shapes' sides, by the squares of a grid they come near.
    let mut grid: std::collections::HashMap<(i64, i64), Sides> = std::collections::HashMap::new();
    for (a, b) in paths.iter().flat_map(|p| p.segments()) {
        let (ka, kb) = (key([a[0].min(b[0]) - reach, a[1].min(b[1]) - reach]), key([a[0].max(b[0]) + reach, a[1].max(b[1]) + reach]));
        if (kb.0 - ka.0 + 1) * (kb.1 - ka.1 + 1) > 1 << 16 {
            // Too long a side to file this way: the cut is taken as following it.
            return true;
        }
        for x in ka.0..=kb.0 {
            for y in ka.1..=kb.1 {
                grid.entry((x, y)).or_default().push((a, b));
            }
        }
    }
    let reach2 = reach * reach;
    let near = |q: [f64; 2]| grid.get(&key(q)).is_some_and(|sides| sides.iter().any(|(a, b)| crate::geom::dist2_seg(q, *a, *b) <= reach2));
    // Every cutting move, all along it: a contour made from these shapes never strays further
    // than the tool's radius, its allowance and its lead. Places too narrow for the tool aren't
    // cut at all, so they don't count against it.
    moves.windows(2).filter(|w| !w[1].rapid).all(|w| {
        let (a, b) = ([w[0].p[0], w[0].p[1]], [w[1].p[0], w[1].p[1]]);
        let steps = ((b[0] - a[0]).hypot(b[1] - a[1]) / reach).ceil().clamp(1.0, 10_000.0) as usize;
        (0..=steps).all(|k| {
            let t = k as f64 / steps as f64;
            near([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])
        })
    })
}

/// The tool a saved toolpath used, in a form this program knows.
fn saved_tool(saved: &crate::model3d::crv3d::SavedToolpath) -> Tool {
    let mut tool =
        default_tools().into_iter().find(|t| t.metric && t.kind == relief::ToolKind::EndMill).unwrap_or_else(|| default_tools().remove(0));
    if let Some(t) = &saved.tool {
        tool.name = t.name.clone();
        tool.number = t.number;
        tool.dia = t.dia;
        tool.pass_depth = t.pass_depth;
        tool.feed = t.feed;
        tool.plunge = t.plunge;
        tool.rpm = t.rpm as f64;
        tool.stepover = if t.dia > 0.0 { (t.stepover / t.dia).clamp(0.01, 1.0) } else { tool.stepover };
        tool.clear_step = t.clear_step;
        let name = t.name.to_lowercase();
        // The kind the file writes comes first; the name only when the kind isn't one known.
        match t.kind {
            0 => {
                tool.kind = relief::ToolKind::BallNose;
                return tool;
            }
            // 1 end mill, 2 radiused end mill, 8 form tool: cut with a flat end (the corner
            // radius and the form aren't drawn yet).
            1 | 2 | 8 => return tool,
            3 if t.tip.1 > 0.0 => {
                tool.kind = relief::ToolKind::VBit;
                tool.angle = (2.0 * (t.tip.0 as f64).atan2(t.tip.1 as f64)).to_degrees();
                return tool;
            }
            // 4 engraving, 5 radiused engraving, 9 diamond drag, 10 radiused flat engraving.
            4 | 5 | 9 | 10 => {
                tool.kind = relief::ToolKind::Engraving;
                if t.tip.1 > 0.0 {
                    tool.angle = (2.0 * (t.tip.0 as f64).atan2(t.tip.1 as f64)).to_degrees();
                }
                return tool;
            }
            // 6 through drill, 7 brad-point drill.
            6 | 7 => {
                tool.kind = relief::ToolKind::Drill;
                return tool;
            }
            _ => {}
        }
        if name.contains("v-bit") || name.contains("v bit") || name.contains("grav") {
            tool.kind = relief::ToolKind::VBit;
            // Named like "V-Bit (60 deg 12 mm)".
            let words: Vec<&str> = name.split_whitespace().collect();
            tool.angle =
                words.windows(2).find(|w| w[1].starts_with("deg")).and_then(|w| w[0].trim_start_matches('(').parse().ok()).unwrap_or(90.0);
        } else if name.contains("ball") || name.contains("boule") {
            tool.kind = relief::ToolKind::BallNose;
        }
    }
    tool
}

/// The same as `fast_descents`, for the list with true arcs.
fn fast_descent_steps(steps: &[crate::arcs::Step], gap: f64) -> Vec<crate::arcs::Step> {
    let mut out = Vec::with_capacity(steps.len() + 8);
    let mut at: Option<[f64; 3]> = None;
    for s in steps {
        match s {
            Step::Straight(m) => {
                if let (Some(p), false) = (at, m.rapid) {
                    let straight_down =
                        (p[0] - m.p[0]).abs() < crate::geom::NEAR && (p[1] - m.p[1]).abs() < crate::geom::NEAR && m.p[2] < p[2];
                    if straight_down && p[2] > gap && m.p[2] < gap {
                        out.push(Step::Straight(Move { p: [m.p[0], m.p[1], gap], rapid: true, join: false }));
                    }
                }
                at = Some(m.p);
            }
            Step::Arc { end, .. } => at = Some(*end),
        }
        out.push(*s);
    }
    out
}

/// Takes a saved group's shapes off the sheet and makes the group of them. With only one shape
/// found there's nothing to group.
fn saved_group(
    doc: &mut Doc,
    by_mark: &std::collections::HashMap<[u8; 16], u64>,
    group: &crate::model3d::crv3d::SavedGroup,
) -> Option<Vector> {
    let mut members = Vec::new();
    for item in &group.items {
        match item {
            crate::model3d::crv3d::SavedItem::Shape(mark) => {
                let at = by_mark.get(mark).and_then(|id| doc.vectors.iter().position(|v| v.id == *id));
                members.extend(at.map(|at| doc.vectors.remove(at)));
            }
            crate::model3d::crv3d::SavedItem::Group(inner) => members.extend(saved_group(doc, by_mark, inner)),
        }
    }
    if members.len() < 2 {
        return members.pop();
    }
    let layer = group.layer.unwrap_or(members[0].layer);
    let paths = members.iter().flat_map(|m| m.paths.iter().cloned()).collect();
    Some(Vector {
        id: doc.new_id(),
        paths,
        layer,
        prim: Prim::Free,
        construction: false,
        members,
        piece: None,
        face: 0,
        sheet: 0,
        dimension: None,
        on_curve: None,
        turn: 0.0,
    })
}

/// Sets a toolpath up the way the file says, so that working it out again gives the same cut.
fn saved_options(op: &mut Op, o: &crate::model3d::crv3d::SavedOptions) {
    op.climb = o.climb.unwrap_or(op.climb);
    op.tabs = o.tabs;
    op.zigzag_open = o.zigzag_open;
    op.tab_length = o.tab_length.unwrap_or(op.tab_length);
    op.tab_thickness = o.tab_thickness.unwrap_or(op.tab_thickness);
    op.tab_count = o.tab_count.unwrap_or(op.tab_count);
    // Spread as the file has them, where the saved moves put them.
    op.tabs_off_corners = false;
    op.fewer_lifts = false;
    op.moulding_auto = false;
    op.chamfer_direction = false;
    op.ramp = o.ramp;
    op.ramp_kind = match o.ramp_kind {
        Some(1) => toolpath::RampKind::ZigZag,
        Some(2) => toolpath::RampKind::Spiral,
        _ => toolpath::RampKind::Smooth,
    };
    op.ramp_angle_limit = o.ramp_angle_limit.unwrap_or(op.ramp_angle_limit);
    op.ramp_distance = o.ramp_distance.unwrap_or(op.ramp_distance);
    op.ramp_by_angle = o.ramp_by_angle;
    op.ramp_angle = o.ramp_angle.unwrap_or(op.ramp_angle);
    op.ramp_on_lead = o.ramp_on_lead;
    op.lead = o.lead;
    op.lead_circular = o.lead_circular;
    op.lead_distance = o.lead_length.unwrap_or(op.lead_distance);
    op.lead_angle = o.lead_angle.unwrap_or(op.lead_angle);
    op.lead_radius = o.lead_radius.unwrap_or(op.lead_radius);
    op.lead_out = o.lead_out;
    op.overcut = o.overcut.unwrap_or(op.overcut);
    op.last_pass = o.last_pass;
    op.last_allowance = o.last_allowance.unwrap_or(op.last_allowance);
    op.last_reverse = o.last_reverse;
    op.sharp_corners = o.sharp_corners;
    if o.keep_starts {
        op.start_at = toolpath::StartAt::Keep;
    } else if let Some(place) = o.nearest_start {
        // The file counts along the rows, top to bottom; the form goes round the box from the top left.
        if let Some(spot) = ROUND_THE_BOX.get(place as usize) {
            op.start_at = toolpath::StartAt::Near(*spot);
        }
    }
    op.flat_depth = o.flat_depth.unwrap_or(op.flat_depth);
    if !o.sequence.is_empty() || o.selection_order {
        let has = |code: u32| o.sequence.contains(&code);
        let selection = o.selection_order || has(10);
        let choices = toolpath::OrderChoices { selection, left_to_right: has(0), bottom_to_top: has(2), grid: has(6), shortest: has(8) };
        if op.order_choices.is_some() {
            op.order_choices = Some(choices);
        }
        op.order = if selection { toolpath::Order::AsDrawn } else { toolpath::Order::Nearest };
    }
    op.peck = o.peck;
    op.retract_gap = o.retract_gap.unwrap_or(op.retract_gap);
    op.raster = o.raster;
    op.raster_angle = o.raster_angle.unwrap_or(op.raster_angle);
    op.raster_allowance = o.raster_allowance.unwrap_or(op.raster_allowance);
    op.raster_second = o.raster_second;
    op.last_thickness = o.last_thickness.unwrap_or(0.0);
    op.keep_exact = o.keep_exact;
    op.profile_pass = match o.profile_pass {
        Some(1) => toolpath::ProfilePass::First,
        Some(2) => toolpath::ProfilePass::Last,
        Some(0) => toolpath::ProfilePass::None,
        _ => op.profile_pass,
    };
}

fn saved_kind(kind: &str) -> OpKind {
    let kind = kind.to_lowercase();
    if kind.contains("drill") {
        OpKind::Drill
    } else if kind.contains("pocket") || kind.contains("areaclear") {
        OpKind::Pocket
    } else if kind.contains("carve") {
        OpKind::VCarve
    } else if kind.contains("engrav") {
        OpKind::Engrave
    } else {
        OpKind::Profile
    }
}

/// A file keeps each plunge as one move from the travel height. The tool in fact comes down
/// fast to just above the material first, which saves a long slow descent through the air.
fn fast_descents(moves: &[([f64; 3], bool)], gap: f64) -> Vec<([f64; 3], bool)> {
    let mut out = Vec::with_capacity(moves.len() + 8);
    let mut at: Option<[f64; 3]> = None;
    for (q, rapid) in moves {
        if let (Some(p), false) = (at, *rapid) {
            let straight_down = (p[0] - q[0]).abs() < crate::geom::NEAR && (p[1] - q[1]).abs() < crate::geom::NEAR && q[2] < p[2];
            if straight_down && p[2] > gap && q[2] < gap {
                out.push(([q[0], q[1], gap], true));
            }
        }
        out.push((*q, *rapid));
        at = Some(*q);
    }
    out
}
