//! The small state structs the interface keeps for its tabs (clipart, posts, output, tool and toolpath lists, carve), and the 3D quality and new-job choices.

use crate::cam::toolpath::Tool;
use crate::geom::{Path, P};
use crate::model3d::relief::Sim;
use crate::ui::app::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// How many of the 3D detail choices, from the first, a new job remembers for the next one; the
/// highest isn't kept (saved when the index is below 3).
const NEW_JOB_REMEMBERED_RESOLUTIONS: usize = 3;

/// The names of the built-in clipart shapes, in the order they are shown.
pub(super) const CLIPART: [&str; 9] = ["Heart", "Arrow", "Leaf", "Flower", "Cross", "Moon", "Shield", "Gear", "Drop"];

/// The clipart tab: its folders, and what is in the one chosen.
pub(super) struct ClipartState {
    pub tab: usize,
    pub folders: Vec<PathBuf>,
    pub folder: usize,
    pub files: Vec<(String, Vec<Path>)>,
    /// The 3D clipart in the chosen library folder, by name.
    pub models: Vec<(String, Vec<crate::model3d::relief::Component>)>,
    pub loaded: Option<PathBuf>,
}

impl Default for ClipartState {
    fn default() -> Self {
        ClipartState { tab: 0, folders: load_clip_folders(), folder: 0, files: Vec::new(), models: Vec::new(), loaded: None }
    }
}

/// The post processors: the formats machine files are written in.
pub(super) struct PostsState {
    pub index: usize,
    /// No post processor has ever been chosen on this computer: the first machine file waits for
    /// one, rather than being written for a machine picked by default.
    pub never_chosen: bool,
    /// Post processor files the user has loaded; they follow the built-in formats in the list.
    pub loaded: Vec<crate::cam::postp::PostDef>,
    /// The post processors chosen last, newest first (5 at most), at the top of the list.
    pub recent: Vec<String>,
}

impl Default for PostsState {
    fn default() -> Self {
        PostsState {
            // The first of the list that writes millimetres.
            index: usize::from(!cfg!(test)),
            never_chosen: !cfg!(test),
            loaded: Vec::new(),
            recent: Vec::new(),
        }
    }
}

/// How machine files are written.
pub(super) struct OutputState {
    pub one_file: bool,
    /// Writes curves as true arcs in machine files.
    pub arcs: bool,
    /// Cut more slowly near tight corners (`toolpath::slow_corners`), at this share of the rate.
    pub corner_slow: bool,
    pub corner_share: f64,
    /// Write `G64 P` with this tolerance, in millimetres, for LinuxCNC.
    pub blend: bool,
    pub blend_mm: f64,
}

impl Default for OutputState {
    fn default() -> Self {
        let kept = crate::ui::pieces::OutputChoices::load();
        OutputState {
            one_file: crate::ui::pieces::load_one_file(),
            arcs: false,
            corner_slow: kept.corner_slow,
            corner_share: kept.corner_share,
            blend: kept.blend,
            blend_mm: kept.blend_mm,
        }
    }
}

/// The tool list's window, and choosing a tool in it.
#[derive(Default)]
pub(super) struct ToolListState {
    pub index: usize,
    /// The name being typed for a new group in the tool list, and the groups while the list is open.
    pub new_group: Option<String>,
    /// The group chosen in the tool list, where New makes its tool and New Group its group.
    pub group_picked: Option<String>,
    pub groups_edit: Vec<String>,
    /// Working copy while the tool list is open.
    pub edit: Option<Vec<Tool>>,
    /// What the tool list is choosing for: 0 main tool, 1 area clearance tool.
    pub target: Option<u8>,
    pub picked: Option<(u8, Tool)>,
    /// The tool list shows only the tools with rates of their own for the job's material.
    pub for_material: bool,
    pub open: bool,
}

/// The toolpath list: groups folded away, names being typed, a toolpath being dropped.
#[derive(Default)]
pub(super) struct ToolpathListState {
    /// Clicks on the toolpath form's shapes put tabs on them or take them off, and tabs can be
    /// slid along.
    pub placing_tabs: bool,
    /// The deepest cut, while the warning about going through the material is up.
    pub through_warning: Option<f64>,
    pub passes_dialog: Option<crate::ui::toolpaths::opdialogs::PassesDialog>,
    pub selector_dialog: Option<crate::cam::toolpath::VectorFilter>,
    pub edit_passes: bool,
    /// Toolpath groups folded away in the list.
    pub folded: Vec<String>,
    /// A toolpath group being renamed: its name, and the name being typed.
    pub group_rename: Option<(String, String)>,
    /// A sheet being renamed from its tab: which, and the name being typed.
    pub sheet_rename: Option<(usize, String)>,
    /// A toolpath dropped in the list this frame, moved once the list is drawn.
    pub drop: Option<(usize, crate::ui::toolpaths::tpgroups::TpDrop)>,
    /// The optimised groups' order last worked out, by what it was worked out from.
    pub optimized: std::cell::RefCell<Option<OptimizedOrder>>,
}

/// The carving preview: the carved block, the animation and how it looks.
pub(super) struct CarveState {
    pub sim: Option<Sim>,
    pub undo: Option<Sim>,
    /// For Preview All Sides: the bottom side carved on its own, as seen from underneath, which
    /// is joined to the top side's carve when that is done.
    pub floor: Option<Sim>,
    /// Multi-Sided View: both sides' toolpaths in the 3D view at once.
    pub multi_sided: bool,
    pub tag: Vec<u8>,
    pub anim: Anim,
    pub speed: f32,
    pub animate: bool,
    pub machined: Machined,
    pub fill: [u8; 3],
}

impl Default for CarveState {
    fn default() -> Self {
        CarveState {
            sim: None,
            undo: None,
            floor: None,
            multi_sided: false,
            tag: Vec::new(),
            anim: Anim::default(),
            speed: 0.9,
            animate: true,
            machined: Machined::Material,
            fill: [230, 230, 230],
        }
    }
}

/// The optimised groups' order: what it was worked out from, and each toolpath by its place.
type OptimizedOrder = (u64, Vec<(usize, Toolpath)>);

/// How much of the computer the 3D view may use for a picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Quality3d {
    Light,
    Balanced,
    Sharp,
}

impl Quality3d {
    pub(super) const ALL: [Quality3d; 3] = [Quality3d::Light, Quality3d::Balanced, Quality3d::Sharp];

    pub(super) fn name(self) -> &'static str {
        match self {
            Quality3d::Light => "Light",
            Quality3d::Balanced => "Balanced",
            Quality3d::Sharp => "Sharp",
        }
    }

    pub(super) fn hint(self) -> &'static str {
        match self {
            Quality3d::Light => crate::i18n::tr("Fastest: the carve's grid as it is. Fine detail shows less sharply."),
            Quality3d::Balanced => crate::i18n::tr("A good picture at once, then cleaner cut walls."),
            Quality3d::Sharp => crate::i18n::tr("The finest picture. It can take a long time on a modest computer."),
        }
    }

    /// The most points the carve is worked out on.
    pub(super) fn most_points(self) -> usize {
        let points = match self {
            Quality3d::Light => 4_000_000,
            Quality3d::Balanced => 8_000_000,
            Quality3d::Sharp => 16_000_000,
        };
        // Half as many in a browser, which has one core and less memory for it.
        if crate::platform::WEB {
            points / 2
        } else {
            points
        }
    }

    /// The most spots looked at per side of a pixel: everywhere, and on the edges.
    pub(super) fn samples(self) -> (usize, usize) {
        match self {
            Quality3d::Light => (1, 3),
            Quality3d::Balanced => (2, 4),
            Quality3d::Sharp => (3, 6),
        }
    }
}

/// What a new job starts from: the material of the last new job confirmed: the units, the Z and
/// X/Y zeros, the size, the job type and its flip. The 3D detail comes along only when it isn't
/// the highest (it is saved below 3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct NewJob {
    pub units: Units,
    pub width: f64,
    pub height: f64,
    pub thickness: f64,
    pub z_on_bed: bool,
    pub datum: Datum,
    pub two_sided: bool,
    pub flip_around_y: bool,
    pub resolution: Option<usize>,
}

impl NewJob {
    pub(super) fn of(job: &Job) -> NewJob {
        NewJob {
            units: job.units,
            width: job.width,
            height: job.height,
            thickness: job.thickness,
            z_on_bed: job.z_on_bed,
            datum: job.datum,
            two_sided: job.two_sided,
            flip_around_y: job.flip_around_y,
            resolution: (job.resolution < NEW_JOB_REMEMBERED_RESOLUTIONS).then_some(job.resolution),
        }
    }

    /// Puts these on a job, keeping what isn't saved (its zero offset, colours and the rest).
    pub(super) fn apply(&self, job: &mut Job) {
        job.units = self.units;
        if self.width > 0.0 && self.height > 0.0 && self.thickness > 0.0 {
            (job.width, job.height, job.thickness) = (self.width, self.height, self.thickness);
        }
        job.z_on_bed = self.z_on_bed;
        job.datum = self.datum;
        job.two_sided = self.two_sided;
        job.flip_around_y = self.flip_around_y;
        if let Some(r) = self.resolution.filter(|r| *r < NEW_JOB_REMEMBERED_RESOLUTIONS) {
            job.resolution = r;
        }
    }
}

impl App {
    /// The toolpath at this place of the carve's queue.
    pub(super) fn queued(&self, i: usize) -> Option<&Toolpath> {
        if self.carve.anim.staged.is_empty() {
            self.doc.toolpaths.get(i)
        } else {
            self.carve.anim.staged.get(i).map(|(_, t)| t)
        }
    }
}

pub(super) fn saved_new_job() -> Option<NewJob> {
    crate::ui::settings::read_json("new-job.json")
}

pub(super) fn remember_new_job(job: &Job) {
    crate::ui::settings::write_json("new-job.json", &NewJob::of(job));
}

pub(super) fn load_quality() -> Quality3d {
    let saved = crate::ui::settings::read("3d-quality.txt");
    // A browser works the picture out on one core: it starts on the lightest.
    let first = if crate::platform::WEB { Quality3d::Light } else { Quality3d::Balanced };
    Quality3d::ALL.into_iter().find(|q| saved.as_deref().is_some_and(|s| s.trim() == q.name())).unwrap_or(first)
}

/// Sample shapes for the Clipart tab, in a unit box around the origin.
pub(super) fn clipart_shape(name: &str) -> Vec<Path> {
    let polar = |f: &dyn Fn(f64) -> f64, n: usize| -> Vec<P> {
        (0..n)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / n as f64;
                let r = f(a);
                [r * a.cos(), r * a.sin()]
            })
            .collect()
    };
    let pts: Vec<P> = match name {
        "Heart" => (0..120)
            .map(|i| {
                let t = std::f64::consts::TAU * i as f64 / 120.0;
                let s = t.sin();
                [s * s * s, 0.0625 * (13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos())]
            })
            .collect(),
        "Arrow" => vec![[-1.0, -0.3], [0.2, -0.3], [0.2, -0.7], [1.0, 0.0], [0.2, 0.7], [0.2, 0.3], [-1.0, 0.3]],
        "Leaf" => {
            let upper = (0..=40).map(|i| {
                let t = i as f64 / 40.0;
                [-1.0 + 2.0 * t, 0.6 * (std::f64::consts::PI * t).sin()]
            });
            let lower = (1..40).rev().map(|i| {
                let t = i as f64 / 40.0;
                [-1.0 + 2.0 * t, -0.6 * (std::f64::consts::PI * t).sin() * (1.0 - 0.3 * t)]
            });
            upper.chain(lower).collect()
        }
        "Flower" => polar(&|a| 0.65 + 0.35 * (5.0 * a).cos(), 180),
        "Cross" => vec![
            [-0.3, -1.0],
            [0.3, -1.0],
            [0.3, -0.3],
            [1.0, -0.3],
            [1.0, 0.3],
            [0.3, 0.3],
            [0.3, 1.0],
            [-0.3, 1.0],
            [-0.3, 0.3],
            [-1.0, 0.3],
            [-1.0, -0.3],
            [-0.3, -0.3],
        ],
        "Moon" => {
            let outer = (0..=60).map(|i| {
                let a = -2.0 + 4.0 * i as f64 / 60.0;
                [a.cos(), a.sin()]
            });
            let inner = (1..60).rev().map(|i| {
                let a = -2.0 + 4.0 * i as f64 / 60.0;
                let x0 = (2.0f64).cos();
                [x0 + (a.cos() - x0) * 0.45, a.sin()]
            });
            outer.chain(inner).collect()
        }
        "Shield" => {
            let mut p = vec![[-0.8, 0.9], [0.8, 0.9]];
            p.extend((0..=40).map(|i| {
                let t = i as f64 / 40.0;
                [0.8 * (1.0 - t * t), 0.9 - 1.9 * t]
            }));
            p.extend((1..40).rev().map(|i| {
                let t = i as f64 / 40.0;
                [-0.8 * (1.0 - t * t), 0.9 - 1.9 * t]
            }));
            p
        }
        "Gear" => polar(&|a| if (a * 12.0 / std::f64::consts::TAU).fract() < 0.5 { 1.0 } else { 0.78 }, 240),
        _ => (0..80)
            .map(|i| {
                let t = std::f64::consts::TAU * i as f64 / 80.0;
                [t.sin() * (0.5 * t).sin().powi(2), t.cos()]
            })
            .collect(),
    };
    vec![Path::closed(pts)]
}
