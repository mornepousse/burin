//! The sizes of a stepper motor's mounting face, by the width of its square face: where its four screws are, and
//! how wide the round boss that centres it is. They are the published sizes of the usual frames, in mm.

/// The names of the frame sizes, in the order of the choice.
pub(super) const FRAME_NAMES: &[&str] = &["28 mm (size 11)", "35 mm (size 14)", "42 mm (size 17)", "57 mm (size 23)"];

/// The place of the 42 mm frame, the usual one, in [`FRAME_NAMES`].
pub(super) const USUAL_FRAME: usize = 2;

/// The names of the frame sizes a bracket is made for, in the order of the choice: the small frames are narrower than
/// three fingers the cutter can cut and two boards.
pub(super) const BRACKET_FRAME_NAMES: &[&str] = &["42 mm (size 17)", "57 mm (size 23)"];

/// Where the first of [`BRACKET_FRAME_NAMES`] is in [`FRAME_NAMES`].
const FIRST_BRACKET_FRAME: usize = 2;

/// How much wider than the motor's boss its opening is, in mm, so the boss goes in with a little play.
const BOSS_ROOM: f64 = 1.0;

/// One size of motor's face, all in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Frame {
    face: f64,
    spacing: f64,
    boss: f64,
    screw_hole: f64,
}

/// The faces, in the order of [`FRAME_NAMES`]: width of the face, distance between two screws along a side, width of
/// the boss that centres the motor, and a hole a screw goes through.
const FRAMES: [Frame; 4] = [
    Frame { face: 28.2, spacing: 23.0, boss: 22.0, screw_hole: 2.7 },
    Frame { face: 35.2, spacing: 26.0, boss: 22.0, screw_hole: 3.4 },
    Frame { face: 42.3, spacing: 31.0, boss: 22.0, screw_hole: 3.4 },
    Frame { face: 56.4, spacing: 47.1, boss: 38.1, screw_hole: 5.2 },
];

impl Frame {
    /// The frame in this place of the choice; the last one for a place past the end.
    pub(super) fn chosen(place: usize) -> Frame {
        FRAMES[place.min(FRAMES.len() - 1)]
    }

    /// The frame in this place of [`BRACKET_FRAME_NAMES`].
    pub(super) fn for_bracket(place: usize) -> Frame {
        Frame::chosen(FIRST_BRACKET_FRAME + place)
    }

    /// The width of the motor's square face.
    pub(super) fn face(&self) -> f64 {
        self.face
    }

    /// The distance between two screws along a side of the face.
    pub(super) fn spacing(&self) -> f64 {
        self.spacing
    }

    /// The width of the round opening the motor's boss goes in.
    pub(super) fn opening(&self) -> f64 {
        self.boss + BOSS_ROOM
    }

    /// The width of a hole a screw of the frame goes through.
    pub(super) fn screw_hole(&self) -> f64 {
        self.screw_hole
    }
}
