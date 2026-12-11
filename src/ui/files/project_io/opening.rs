//! Opening a project file, whatever state it is in.

use super::saved_toolpaths::fast_descent_steps;
use super::saved_toolpaths::fast_descents;
use super::saved_toolpaths::kept_moves_follow;
use super::saved_toolpaths::saved_group;
use super::saved_toolpaths::saved_kind;
use super::saved_toolpaths::saved_options;
use super::saved_toolpaths::saved_tool;
use super::saved_toolpaths::FOLLOW_SLACK;
use crate::cam::arcs::Step;
use crate::cam::toolpath::{self, Move, Op, OpKind};
use crate::geom::{self, Path, P};
use crate::i18n::tr;
use crate::import::crv3d::{Project, SavedToolpath};
use crate::project::{Datum, Doc, Job, Layer, Prim, Toolpath, Units, MATERIALS};
use crate::ui::app::*;
use crate::ui::files::import_notice::FileNotice;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// What the shapes of a job file leave for its toolpaths and groups to find them by.
struct ShapesRead {
    /// The shape each mark of the file became, by the mark.
    by_mark: HashMap<[u8; 16], u64>,
    /// The tabs put on each shape, by the shape's id.
    tabs_of: HashMap<u64, Vec<P>>,
    /// Shapes with impossible numbers (a damaged file) are left out, and said so.
    impossible: usize,
}

/// Where a point of the job file goes on the job.
struct Placing {
    /// Everything here counts from the sheet's bottom left corner.
    shift: [f64; 2],
    /// Heights in the file count from where its Z zero is; here they count from the top.
    down: f64,
}

impl Placing {
    fn place(&self, q: [f64; 3]) -> [f64; 3] {
        // The file holds these at single precision: more decimals would only be noise.
        let tidy = |v: f64| (v * 10_000.0).round() / 10_000.0;
        [tidy(q[0] + self.shift[0]), tidy(q[1] + self.shift[1]), tidy(q[2] - self.down)]
    }
}

impl App {
    /// Starts a new job from a .crv3d project file: its material, layers, shapes and toolpaths.
    pub(crate) fn open_project(&mut self, path: &std::path::Path) -> Result<(), String> {
        let bytes = crate::platform::read(path).map_err(|e| tf!("Could not open {}: {e}", path.display()))?;
        let p = crate::import::crv3d::read(&bytes)?;
        let mut doc = Doc::default();
        // Everything here counts from the sheet's bottom left corner.
        let shift = [-p.min[0], -p.min[1]];
        saved_job(&mut doc.job, &p, shift);
        saved_layers(&mut doc, &p);
        let shapes = saved_shapes(&mut doc, &p, shift);
        saved_toolpaths(&mut doc, &p, shift, &shapes);
        pair_carvings_with_clearing(&mut doc, &p);
        // Last: toolpaths found their shapes by what each goes by, and still can inside a group.
        for group in &p.groups {
            if let Some(v) = saved_group(&mut doc, &shapes.by_mark, group) {
                doc.vectors.push(v);
            }
        }
        saved_guides(&mut doc, &p, shift);
        if !p.notes.is_empty() {
            doc.notes = p.notes.clone();
        }
        saved_look(&mut doc.job, &p);
        self.show_opened(doc, &p, shapes.impossible);
        self.import_notice.clear();
        let notice = FileNotice { said: not_read(&p), ..FileNotice::of(path) };
        self.import_notice.add(notice, true);
        self.remember(path.to_path_buf());
        Ok(())
    }

    /// The job read from the file becomes the one on the screen, and the status says what came in.
    fn show_opened(&mut self, doc: Doc, p: &Project, impossible: usize) {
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
        let on_layers = tn!(layers, "{layers} layer", "{layers} layers");
        let cut_by = tn!(toolpaths, "{toolpaths} toolpath", "{toolpaths} toolpaths");
        let drawn = tn!(shapes, "{shapes} shape", "{shapes} shapes");
        self.status = tf!("{drawn} on {on_layers}, {cut_by}.");
        if impossible > 0 {
            self.status = format!(
                "{} {}",
                self.status,
                tn!(
                    impossible,
                    "{} shape with impossible coordinates was left out (the file may be damaged).",
                    "{} shapes with impossible coordinates were left out (the file may be damaged).",
                    impossible
                )
            );
        }
        if toolpaths > 0 {
            self.right_open = true;
            self.right = RightMode::List;
        }
    }
}

/// What the file holds that didn't come in, in sentences.
fn not_read(p: &Project) -> Vec<String> {
    let mut said = Vec::new();
    if p.inches {
        said.push(tr("This project counts in inches, and its sizes came in as millimetres: check them before cutting anything."));
    }
    if p.has_model {
        said.push(tr("Its 3D model isn't read: only its drawing and its toolpaths came in."));
    }
    if p.job_type == 2 {
        said.push(tr("It is a rotary job, which Burin doesn't have: it opens as a flat one."));
    }
    said.into_iter().map(str::to_string).collect()
}

/// The material's size, which side is up, and where the machine's zero is.
fn saved_job(j: &mut Job, p: &Project, shift: [f64; 2]) {
    let (w, h) = (p.max[0] - p.min[0], p.max[1] - p.min[1]);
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
    if gap[0].abs() > geom::NEAR || gap[1].abs() > geom::NEAR {
        j.use_offset = true;
        j.offset = gap;
    }
}

/// The file's layers, each with its name and colour.
fn saved_layers(doc: &mut Doc, p: &Project) {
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
}

/// The file's shapes, each on its layer, with the tabs put on them.
fn saved_shapes(doc: &mut Doc, p: &Project, shift: [f64; 2]) -> ShapesRead {
    let mut by_mark: HashMap<[u8; 16], u64> = HashMap::new();
    // The tabs put on each shape, by the shape's id.
    let mut tabs_of: HashMap<u64, Vec<P>> = HashMap::new();
    // Shapes with impossible numbers (a damaged file) are left out, and said so.
    let mut impossible = 0;
    for (i, (layer, outline)) in p.shapes.iter().enumerate() {
        let mut outline = outline.clone();
        for q in &mut outline.pts {
            *q = [q[0] + shift[0], q[1] + shift[1]];
        }
        if !geom::sane(&outline.pts) {
            impossible += 1;
            continue;
        }
        doc.active_layer = *layer;
        // The letters of one text block share its mark: they stay one object.
        let same =
            p.marks.get(i).filter(|m| p.texts.contains(m) && i > 0 && p.marks.get(i - 1) == Some(*m)).and_then(|m| by_mark.get(m).copied());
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
    ShapesRead { by_mark, tabs_of, impossible }
}

/// The file's toolpaths, with the moves and arcs they were saved with.
fn saved_toolpaths(doc: &mut Doc, p: &Project, shift: [f64; 2], shapes: &ShapesRead) {
    // Heights in the file count from where its Z zero is; here they count from the top.
    let down = if doc.job.z_on_bed { doc.job.thickness } else { 0.0 };
    let placing = Placing { shift, down };
    let palette = [[80, 150, 230], [230, 120, 70], [90, 190, 120], [200, 110, 200], [220, 190, 70], [90, 190, 200]];
    for (k, saved) in p.toolpaths.iter().enumerate() {
        if k == 0 {
            saved_heights(doc, saved, &placing);
        }
        let mut op = saved_op(doc, saved, shapes);
        let moves = placed_moves(saved, &placing);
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
        let steps = placed_steps(saved, &placing);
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
}

/// The heights fast moves travel at and the start point, as the first toolpath has them.
fn saved_heights(doc: &mut Doc, saved: &SavedToolpath, placing: &Placing) {
    let down = placing.down;
    // Kept from the zero, as the file's own moves are in the job's coordinates.
    let (home, zero) = (placing.place(saved.home), doc.job.origin());
    doc.machine = doc.machine.with_safe_z(saved.safe_z - down).with_plunge_gap(saved.plunge_gap - down).with_home([
        home[0] - zero[0],
        home[1] - zero[1],
        home[2],
    ]);
}

/// A toolpath's settings: its tool, the shapes it follows, its depths and options.
fn saved_op(doc: &Doc, saved: &SavedToolpath, shapes: &ShapesRead) -> Op {
    let tool = saved_tool(saved);
    let op_kind = saved_kind(&saved.kind);
    let sources: Vec<u64> = saved.sources.iter().filter_map(|m| shapes.by_mark.get(m).copied()).collect();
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
    op.tab_spots = sources.iter().filter_map(|id| shapes.tabs_of.get(id)).flatten().copied().collect();
    op.source = if can_follow && whole { sources } else { Vec::new() };
    saved_options(&mut op, &saved.options);
    if saved.kind.ends_with("Inside") {
        op.side = toolpath::Side::Inside;
    } else if saved.kind.ends_with("On") {
        op.side = toolpath::Side::On;
    }
    op
}

/// The straight moves the file marks as joins, by where each starts and ends.
fn saved_joins(steps: &[Step]) -> HashSet<([u64; 3], [u64; 3])> {
    // Joins are marked on the file's own straight moves; the same start and end mark them here.
    let mut joins: HashSet<([u64; 3], [u64; 3])> = HashSet::new();
    let mut was: Option<[f64; 3]> = None;
    for step in steps {
        let end = match step {
            Step::Straight(m) => {
                if let (true, Some(from)) = (m.join, was) {
                    joins.insert((from.map(f64::to_bits), m.p.map(f64::to_bits)));
                }
                m.p
            }
            Step::Arc { end, .. } => *end,
        };
        was = Some(end);
    }
    joins
}

/// A toolpath's moves as saved, put on the job.
fn placed_moves(saved: &SavedToolpath, placing: &Placing) -> Vec<Move> {
    let joins = saved_joins(&saved.steps);
    let descents = fast_descents(&saved.moves, saved.plunge_gap);
    descents
        .iter()
        .enumerate()
        .map(|(i, &(q, rapid))| {
            let join = !rapid && i > 0 && joins.contains(&(descents[i - 1].0.map(f64::to_bits), q.map(f64::to_bits)));
            Move { p: placing.place(q), rapid, join }
        })
        .collect()
}

/// A toolpath's lines and arcs as saved, put on the job.
fn placed_steps(saved: &SavedToolpath, placing: &Placing) -> Vec<Step> {
    fast_descent_steps(&saved.steps, saved.plunge_gap)
        .into_iter()
        .map(|s| match s {
            Step::Straight(m) => Step::Straight(Move { p: placing.place(m.p), rapid: m.rapid, join: m.join }),
            Step::Arc { end, centre, counter_clockwise } => {
                let c = placing.place([centre[0], centre[1], 0.0]);
                Step::Arc { end: placing.place(end), centre: [c[0], c[1]], counter_clockwise }
            }
        })
        .collect()
}

/// Gives each V-Carve its clearing tool back.
fn pair_carvings_with_clearing(doc: &mut Doc, p: &Project) {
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
        let partner =
            p.toolpaths.iter().enumerate().find(|(j, o)| *j != k && o.name == saved.name && o.kind.to_lowercase().contains("areaclear"));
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
                if clear.kind == OpKind::Pocket && clear.allowance.abs() < geom::SAME {
                    clear.allowance = flat * half + carve_allowance;
                }
            }
        }
    }
}

/// The file's guide lines.
fn saved_guides(doc: &mut Doc, p: &Project, shift: [f64; 2]) {
    // Guide lines: straight up and down, across, or at an angle through their point.
    for g in &p.guides {
        let vertical = g.kind == 1 || g.direction[0].abs() < geom::SAME;
        let across = g.kind == 2 || g.direction[1].abs() < geom::SAME;
        let at = [g.point[0] + shift[0], g.point[1] + shift[1]];
        if vertical {
            doc.guides.push(crate::project::Guide::straight(true, at[0]));
        } else if across {
            doc.guides.push(crate::project::Guide::straight(false, at[1]));
        } else if g.direction[0].is_finite() && g.direction[1].is_finite() {
            let mut guide = crate::project::Guide::straight(false, at[1]);
            guide.pivot = at[0];
            guide.set_angle(g.direction[1].atan2(g.direction[0]).to_degrees());
            doc.guides.push(guide);
        }
    }
}

/// The look of the material in the 3D view.
fn saved_look(job: &mut Job, p: &Project) {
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
            (Some(w), _) => job.material = Some(w),
            (None, Some(c)) => {
                job.material = None;
                job.solid = c;
            }
            _ => {}
        }
    }
}
