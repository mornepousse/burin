//! The carved preview's state, and how finely it is carved.

use super::*;
use crate::model3d::relief::Sim;
use crate::project::Toolpath;

/// The carving preview: the carved block, the animation and how it looks.
pub(in crate::ui) struct CarveState {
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

impl App {
    /// The toolpath at this place of the carve's queue.
    pub(in crate::ui) fn queued(&self, i: usize) -> Option<&Toolpath> {
        if self.model3d.carve.anim.staged.is_empty() {
            self.work.doc.toolpaths.get(i)
        } else {
            self.model3d.carve.anim.staged.get(i).map(|(_, t)| t)
        }
    }
}

/// How much of the computer the 3D view may use for a picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::ui) enum Quality3d {
    Light,
    Balanced,
    Sharp,
}

impl Quality3d {
    pub(in crate::ui) const ALL: [Quality3d; 3] = [Quality3d::Light, Quality3d::Balanced, Quality3d::Sharp];

    pub(in crate::ui) fn name(self) -> &'static str {
        match self {
            Quality3d::Light => "Light",
            Quality3d::Balanced => "Balanced",
            Quality3d::Sharp => "Sharp",
        }
    }

    pub(in crate::ui) fn hint(self) -> &'static str {
        match self {
            Quality3d::Light => crate::i18n::tr("Fastest: the carve's grid as it is. Fine detail shows less sharply."),
            Quality3d::Balanced => crate::i18n::tr("A good picture at once, then cleaner cut walls."),
            Quality3d::Sharp => crate::i18n::tr("The finest picture. It can take a long time on a modest computer."),
        }
    }

    /// The most points the carve is worked out on.
    pub(in crate::ui) fn most_points(self) -> usize {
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
    pub(in crate::ui) fn samples(self) -> (usize, usize) {
        match self {
            Quality3d::Light => (1, 3),
            Quality3d::Balanced => (2, 4),
            Quality3d::Sharp => (3, 6),
        }
    }
}

pub(in crate::ui) fn load_quality() -> Quality3d {
    let saved = crate::ui::settings::read("3d-quality.txt");
    // A browser works the picture out on one core: it starts on the lightest.
    let first = if crate::platform::WEB { Quality3d::Light } else { Quality3d::Balanced };
    Quality3d::ALL.into_iter().find(|q| saved.as_deref().is_some_and(|s| s.trim() == q.name())).unwrap_or(first)
}
