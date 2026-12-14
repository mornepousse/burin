//! A butterfly key: a bow-tie, wide at its two ends and narrow at its waist, set across the joint of
//! two boards in a pocket of its shape, so the boards can't pull apart.

use crate::geom::{corner_points, FilletKind, P};

/// How much wider than the cutter each rounded corner is, as a share of its radius: the pocket's
/// corners take the cutter whole, and the key's waist is rounded the same.
const ROUND_ROOM: f64 = 0.02;

/// A butterfly key, in the job's unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Butterfly {
    /// From one end to the other, across the joint.
    pub length: f64,
    /// How wide each end is.
    pub width: f64,
    /// How wide its waist is, on the joint.
    pub waist: f64,
    /// How much smaller the key is than its pocket, all round.
    pub play: f64,
    /// The cutter's diameter: every corner is rounded a little wider, so the pocket and the key match.
    pub cutter: f64,
}

/// Why a butterfly key can't be made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KeyProblem {
    /// A size is zero, less, or not a number.
    NotASize,
    /// The waist isn't narrower than the ends: it wouldn't hold.
    NoWaist,
    /// The waist is too narrow for the cutter to go between its rounded corners.
    TooNarrowForTheCutter,
}

impl Butterfly {
    /// Whether the key can be made.
    pub fn check(&self) -> Result<(), KeyProblem> {
        let sane = |v: f64| v.is_finite() && v > 0.0;
        if ![self.length, self.width, self.waist].into_iter().all(sane) || !(self.play.is_finite() && self.play >= 0.0) {
            return Err(KeyProblem::NotASize);
        }
        if self.waist >= self.width {
            return Err(KeyProblem::NoWaist);
        }
        // The pocket's waist, less what the rounded ends take, must still let the cutter pass.
        if self.waist < self.cutter || self.length < 2.0 * self.cutter {
            return Err(KeyProblem::TooNarrowForTheCutter);
        }
        Ok(())
    }

    /// The pocket's outline, anticlockwise, its middle at `at`, its length along the unit way `along`.
    pub fn pocket(&self, at: P, along: P) -> Vec<P> {
        self.outline(at, along, 0.0)
    }

    /// The key's outline: the pocket's, smaller by the play all round.
    pub fn key(&self, at: P, along: P) -> Vec<P> {
        self.outline(at, along, self.play)
    }

    /// The bow-tie, smaller by `less` all round, its corners rounded for the cutter.
    fn outline(&self, at: P, along: P, less: f64) -> Vec<P> {
        let (l, w, n) = (self.length / 2.0 - less, self.width / 2.0 - less, self.waist / 2.0 - less);
        let corners: [P; 6] = [[-l, -w], [0.0, -n], [l, -w], [l, w], [0.0, n], [-l, w]];
        let r = self.cutter / 2.0 * (1.0 + ROUND_ROOM);
        let mut out = Vec::new();
        for i in 0..corners.len() {
            let (a, c, b) = (corners[(i + corners.len() - 1) % corners.len()], corners[i], corners[(i + 1) % corners.len()]);
            match corner_points(a, c, b, r, FilletKind::Normal, true) {
                Some(round) => out.extend(round),
                None => out.push(c),
            }
        }
        let across = [-along[1], along[0]];
        out.iter().map(|p| [at[0] + p[0] * along[0] + p[1] * across[0], at[1] + p[0] * along[1] + p[1] * across[1]]).collect()
    }
}
