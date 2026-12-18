//! Photo V-carving: a picture placed on the job carved as parallel grooves, deeper and so wider
//! where the picture is darker, so that from a little way off the grooves draw the picture.
//! Burin's own toolpath.

use burin_geometry::geom::P;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

mod photo_source;
mod shades;
#[cfg(test)]
mod tests;

pub use photo_source::PhotoSource;
pub use shades::Shades;

/// One groove's cutting run: points along a line with their depth below the top, deepest > 0.
pub(super) type Run = Vec<(P, f64)>;

/// How the grooves lie over a picture: the way they run and the way across them, how far the
/// picture reaches each way from its corner, and the distance between points along a groove.
struct Lay {
    along: [f64; 2],
    across: [f64; 2],
    along_span: (f64, f64),
    across_span: (f64, f64),
    step: f64,
}

impl Lay {
    /// For grooves `spacing` apart at `angle` degrees, over a picture `w` by `h` on the job.
    fn over([w, h]: [f64; 2], shades: &Shades, spacing: f64, angle: f64) -> Lay {
        let (s, c) = angle.to_radians().sin_cos();
        let (along, across) = ([c, s], [-s, c]);
        let corners = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
        let span = |d: [f64; 2]| {
            let dots = corners.map(|q| q[0] * d[0] + q[1] * d[1]);
            (dots.iter().copied().fold(f64::MAX, f64::min), dots.iter().copied().fold(f64::MIN, f64::max))
        };
        let ((a0, a1), (b0, b1)) = (span(along), span(across));
        // Points along a groove: close enough to follow the picture, a few to each pixel at most.
        let pixel = (w / shades.w as f64).min(h / shades.h as f64);
        let step = (spacing / 3.0).max(pixel * 0.5).max((a1 - a0) / 4000.0);
        Lay { along, across, along_span: (a0, a1), across_span: (b0, b1), step }
    }
}

/// `p` turned about `c`, anticlockwise.
pub fn turned(p: P, c: P, degrees: f64) -> P {
    let (s, k) = degrees.to_radians().sin_cos();
    let (x, y) = (p[0] - c[0], p[1] - c[1]);
    [c[0] + x * k - y * s, c[1] + x * s + y * k]
}

/// Keeps a project's own picture, to be read as the file it goes by.
pub fn hold(file: &str, bytes: &Arc<Vec<u8>>) {
    if let Ok(mut h) = held().lock() {
        h.entry(file.to_string()).or_insert_with(|| bytes.clone());
    }
}

/// The picture's darkness, read once for each content of its file: changing the file and
/// recalculating takes the new picture.
pub(super) fn shades(file: &str) -> Result<Arc<Shades>, String> {
    type Kept = Mutex<HashMap<(String, u64), Arc<Shades>>>;
    static READ: OnceLock<Kept> = OnceLock::new();
    let own = held().lock().ok().and_then(|h| h.get(file).cloned());
    let bytes = match own {
        Some(own) => own,
        None => Arc::new(
            burin_base::platform::read_named(file, burin_base::platform::LARGEST_PICTURE_BYTES)
                .map_err(|e| tf!("Could not read the picture {file}: {e}"))?,
        ),
    };
    let stamp = bytes.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3));
    let key = (file.to_string(), stamp);
    let read = READ.get_or_init(Default::default);
    if let Some(found) = read.lock().ok().and_then(|r| r.get(&key).cloned()) {
        return Ok(found);
    }
    let made = Arc::new(Shades::decode(&bytes)?);
    if let Ok(mut r) = read.lock() {
        // Only the latest pictures are kept: a few hundred kilobytes each.
        if r.len() > 8 {
            r.clear();
        }
        r.insert(key, made.clone());
    }
    Ok(made)
}

/// The grooves, line by line in cutting order, each line's runs in the way it is cut.
///
/// `depth` is the deepest groove, `spacing` the distance between lines, `angle` their direction in
/// degrees, `inside` says whether a point is within the chosen shapes (true everywhere when none).
pub(super) fn grooves(
    src: &PhotoSource,
    shades: &Shades,
    depth: f64,
    spacing: f64,
    angle: f64,
    inside: &dyn Fn(P) -> bool,
) -> Vec<Vec<Run>> {
    let [w, h] = src.size;
    if w <= 0.0 || h <= 0.0 || depth <= 0.0 || spacing <= 0.0 {
        return Vec::new();
    }
    let lay = Lay::over(src.size, shades, spacing, angle);
    let (b0, b1) = lay.across_span;
    let lines = ((b1 - b0) / spacing).floor() as usize;
    let mut out = Vec::new();
    for k in 0..lines {
        let b = b0 + spacing * (k as f64 + 0.5);
        let mut runs = runs_of_line(src, shades, depth, &lay, b, inside);
        // Every other line the other way, so the tool doesn't cross back over the picture.
        if k % 2 == 1 {
            runs.reverse();
            for r in &mut runs {
                r.reverse();
            }
        }
        let runs: Vec<Run> = runs.into_iter().map(|r| thinned(r, depth * 0.01)).collect();
        if !runs.is_empty() {
            out.push(runs);
        }
    }
    out
}

/// The runs of one line of grooves, `b` across from the picture's corner: the stretches where the
/// groove is deep enough to see.
fn runs_of_line(src: &PhotoSource, shades: &Shades, depth: f64, lay: &Lay, b: f64, inside: &dyn Fn(P) -> bool) -> Vec<Run> {
    let [w, h] = src.size;
    let (along, across, (a0, a1)) = (lay.along, lay.across, lay.along_span);
    // Shallower than this, the groove is too faint to see: the tool goes over without cutting.
    let faint = depth * 0.03;
    let count = ((a1 - a0) / lay.step).ceil() as usize;
    let mut runs: Vec<Run> = Vec::new();
    let mut run: Run = Vec::new();
    for i in 0..=count {
        let a = a0 + (a1 - a0) * i as f64 / count as f64;
        let local = [a * along[0] + b * across[0], a * along[1] + b * across[1]];
        let on_job = [src.at[0] + local[0], src.at[1] + local[1]];
        let within = (-1e-9..=w + burin_geometry::geom::SAME).contains(&local[0])
            && (-1e-9..=h + burin_geometry::geom::SAME).contains(&local[1])
            && inside(on_job);
        let d = if within {
            let dark = shades.at(local[0] / w, local[1] / h);
            let t = if src.light_deep { 1.0 - dark } else { dark };
            t.clamp(0.0, 1.0).powf(src.contrast.max(0.05)) * depth
        } else {
            0.0
        };
        if d > faint {
            run.push((on_job, d));
        } else if !run.is_empty() {
            runs.push(std::mem::take(&mut run));
        }
    }
    if !run.is_empty() {
        runs.push(run);
    }
    runs
}

/// The distance between lines when none is given: the deepest grooves just meet their neighbours.
pub fn spacing_for(depth: f64, tool_angle: f64) -> f64 {
    2.0 * depth * (tool_angle.to_radians() / 2.0).tan()
}

/// The pictures that are in a project rather than in files of their own.
fn held() -> &'static Mutex<HashMap<String, Arc<Vec<u8>>>> {
    static HELD: OnceLock<Mutex<HashMap<String, Arc<Vec<u8>>>>> = OnceLock::new();
    HELD.get_or_init(Default::default)
}

/// Leaves out points whose depth the straight line between their neighbours gives within `tol`.
fn thinned(run: Run, tol: f64) -> Run {
    if run.len() < 3 {
        return run;
    }
    let mut kept = vec![run[0]];
    let mut from = 0;
    for i in 1..run.len() - 1 {
        // Would going straight from the last kept point to the next one stay within tol of all between?
        let (p, q) = (run[from], run[i + 1]);
        let length = (q.0[0] - p.0[0]).hypot(q.0[1] - p.0[1]).max(burin_geometry::geom::NIL);
        let fits = (from + 1..=i).all(|j| {
            let t = (run[j].0[0] - p.0[0]).hypot(run[j].0[1] - p.0[1]) / length;
            (p.1 + (q.1 - p.1) * t - run[j].1).abs() <= tol
        });
        if !fits {
            kept.push(run[i]);
            from = i;
        }
    }
    kept.push(run[run.len() - 1]);
    kept
}
