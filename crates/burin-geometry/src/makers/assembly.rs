//! How the pieces of a jointed model are put together: glued, or held by screws or bolts, with the
//! width of the fingers and the handles on the walls. One value for every model, worked out in one
//! place, so a model gets all of it by being jointed with fingers.

use crate::boxes::Nut;

/// The screw holes' diameter to start with, in mm: a 3.5 mm wood screw's clearance hole.
pub const FIRST_SCREW_MM: f64 = 3.5;
/// A bolt's length to start with, in mm.
pub const FIRST_BOLT_LENGTH_MM: f64 = 25.0;
/// A hand hole's width and height to start with, in mm: room for four fingers.
pub const FIRST_HAND_HOLE_MM: [f64; 2] = [90.0, 28.0];
/// A finger notch's width and depth to start with, in mm.
pub const FIRST_NOTCH_MM: [f64; 2] = [40.0, 20.0];

/// The handle on the walls a model names for it, all sizes in mm.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Handle {
    /// No handle.
    #[default]
    None,
    /// A hole to put the hand through, rounded at its ends, near the top of the wall.
    HandHole { width: f64, height: f64 },
    /// The top of the wall rises in a rounded bump, with a hand hole of this size in it.
    Raised { width: f64, height: f64 },
    /// A round dip in the top of the wall, to pull or lift by.
    Notch { width: f64, depth: f64 },
}

/// How the pieces are put together. `Assembly::default()` is glued: no screws, no handles, the
/// fingers as wide as each model makes them, and every inside corner cleared by a dog-bone.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Assembly {
    /// The diameter of a hole in the middle of every finger, through it into the end of the piece it meets.
    screws: Option<f64>,
    /// With screw holes, a bolt and its nut in each instead of a wood screw.
    nut: Option<Nut>,
    /// How wide the fingers should be, when asked; else as wide as each model makes them.
    finger_width: Option<f64>,
    handle: Handle,
    /// Walls with feet at their bottom and recesses at their top, so an identical model sits on this one.
    stackable: bool,
    /// Pieces longer than this, in mm, are cut across their length into parts joined by dovetails.
    split_longer_than: Option<f64>,
    /// The inside corners left sharp, without the dog-bones that clear them for a round cutter: for a laser, or a
    /// corner squared by hand.
    sharp_corners: bool,
}

impl Assembly {
    /// Glued: no screws, no handles, the fingers as the model makes them, the inside corners cleared.
    pub const fn glued() -> Assembly {
        Assembly {
            screws: None,
            nut: None,
            finger_width: None,
            handle: Handle::None,
            stackable: false,
            split_longer_than: None,
            sharp_corners: false,
        }
    }

    /// The same with a screw hole of this diameter in every finger.
    pub fn with_screws(self, diameter: f64) -> Assembly {
        Assembly { screws: Some(diameter), ..self }
    }

    /// The same with bolts and nuts in the screw holes, instead of wood screws. Without screw holes it changes nothing.
    pub fn with_bolts(self, nut: Nut) -> Assembly {
        Assembly { nut: Some(nut), ..self }
    }

    /// The same with fingers as near this wide as the edges let them be.
    pub fn with_finger_width(self, width: f64) -> Assembly {
        Assembly { finger_width: Some(width), ..self }
    }

    /// The same with this handle on the walls that have one.
    pub const fn with_handle(self, handle: Handle) -> Assembly {
        Assembly { handle, ..self }
    }

    /// The same with feet and recesses on the walls of a model that declares it can stack.
    pub const fn with_stackable(self, stackable: bool) -> Assembly {
        Assembly { stackable, ..self }
    }

    /// The same with the pieces longer than `length` mm cut into parts joined by dovetails.
    pub fn with_split_longer_than(self, length: f64) -> Assembly {
        Assembly { split_longer_than: Some(length), ..self }
    }

    pub fn screws(&self) -> Option<f64> {
        self.screws
    }

    /// The bolts' nut, when there are screw holes for bolts.
    pub fn nut(&self) -> Option<Nut> {
        self.screws.and(self.nut)
    }

    pub fn finger_width(&self) -> Option<f64> {
        self.finger_width
    }

    pub fn handle(&self) -> Handle {
        self.handle
    }
}

impl Assembly {
    /// Whether the walls take feet and recesses.
    pub fn stackable(&self) -> bool {
        self.stackable
    }

    /// The length, in mm, above which a piece is split, when asked.
    pub fn split_longer_than(&self) -> Option<f64> {
        self.split_longer_than
    }

    /// The same with every inside corner cleared by a dog-bone for the cutter, or, with `false`, left sharp.
    pub const fn with_reliefs(self, on: bool) -> Assembly {
        Assembly { sharp_corners: !on, ..self }
    }

    /// Whether the inside corners are cleared by dog-bones for the cutter.
    pub fn reliefs(&self) -> bool {
        !self.sharp_corners
    }
}
