//! Photo V-carving: a picture placed on the job carved as parallel grooves, deeper and so wider
//! where the picture is darker, so that from a little way off the grooves draw the picture.
//! Burin's own toolpath.

use crate::geom::P;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// The picture a photo toolpath carves, and where it sits on the job.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhotoSource {
    /// The picture's file, as the job's placed picture names it.
    pub file: String,
    /// Bottom left corner, in job units.
    pub at: P,
    /// Width and height on the job.
    pub size: [f64; 2],
    /// Turned anticlockwise about its middle, in degrees.
    #[serde(default, skip_serializing_if = "crate::geom::is_nought")]
    pub angle: f64,
    /// Light parts are carved deep rather than dark ones: for a light carving on a dark wood.
    #[serde(default)]
    pub light_deep: bool,
    /// Contrast: above 1 keeps the light greys shallower, below 1 deepens them.
    #[serde(default = "one")]
    pub contrast: f64,
    /// The 3D model, seen from above, rather than a picture.
    #[serde(default)]
    pub from_model: bool,
    /// Carved like a pencil drawing (crate::cam::sketch) rather than as parallel grooves.
    #[serde(default)]
    pub sketch: bool,
    /// Sketch: how fine the outlines drawn are, from 0 (the main ones) to 1 (all of them).
    #[serde(default = "half")]
    pub detail: f64,
    /// Sketch: the dark parts are hatched.
    #[serde(default = "yes")]
    pub hatching: bool,
}

impl PhotoSource {
    /// Takes how another picture was carved, for this one.
    pub fn keep_look_of(&mut self, other: &PhotoSource) {
        let (file, at, size, angle, from_model) = (std::mem::take(&mut self.file), self.at, self.size, self.angle, self.from_model);
        *self = PhotoSource { file, at, size, angle, from_model, ..other.clone() };
    }
}

impl Default for PhotoSource {
    fn default() -> Self {
        PhotoSource {
            file: String::new(),
            at: [0.0, 0.0],
            size: [0.0, 0.0],
            angle: 0.0,
            light_deep: false,
            contrast: 1.0,
            from_model: false,
            sketch: false,
            detail: 0.5,
            hatching: true,
        }
    }
}

/// How dark a picture is, from 0 (white) to 1 (black), rows from the top.
#[derive(Debug)]
pub struct Shades {
    pub(super) w: usize,
    pub(super) h: usize,
    pub(super) dark: Vec<f32>,
    /// For the 3D model: the way its surface faces, toward the right and the top (outlines are
    /// looked for there rather than in its shadows). Empty for a picture.
    pub(super) faces: Vec<Vec<f32>>,
}

impl Shades {
    /// From a picture's file content; a transparent pixel counts as white. Big pictures are
    /// reduced, as no groove can show more than about a thousand points across.
    pub fn decode(bytes: &[u8]) -> Result<Shades, String> {
        let picture = image::load_from_memory(bytes).map_err(|e| tf!("Could not read this picture: {e}"))?;
        let picture = if picture.width().max(picture.height()) > 1200 { picture.thumbnail(1200, 1200) } else { picture };
        let rgba = picture.to_rgba8();
        let (w, h) = (rgba.width() as usize, rgba.height() as usize);
        if w == 0 || h == 0 {
            return Err(crate::i18n::tr("This picture is empty.").into());
        }
        let dark = rgba
            .pixels()
            .map(|p| {
                let a = p[3] as f32 / 255.0;
                let grey = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0;
                1.0 - (grey * a + (1.0 - a))
            })
            .collect();
        Ok(Shades { w, h, dark, faces: Vec::new() })
    }

    /// The darkness at (u, v), each from 0 to 1, from the picture's bottom left corner; smoothed
    /// between pixels.
    pub(super) fn at(&self, u: f64, v: f64) -> f64 {
        let x = (u.clamp(0.0, 1.0) * self.w as f64 - 0.5).clamp(0.0, (self.w - 1) as f64);
        let y = ((1.0 - v.clamp(0.0, 1.0)) * self.h as f64 - 0.5).clamp(0.0, (self.h - 1) as f64);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = ((x - x0 as f64) as f32, (y - y0 as f64) as f32);
        let px = |x: usize, y: usize| self.dark[y * self.w + x];
        let top = px(x0, y0) * (1.0 - fx) + px(x1, y0) * fx;
        let bottom = px(x0, y1) * (1.0 - fx) + px(x1, y1) * fx;
        (top * (1.0 - fy) + bottom * fy) as f64
    }
}

/// One groove's cutting run: points along a line with their depth below the top, deepest > 0.
pub(super) type Run = Vec<(P, f64)>;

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
        None => Arc::new(crate::platform::read(file).map_err(|e| tf!("Could not read the picture {file}: {e}"))?),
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
    // Shallower than this, the groove is too faint to see: the tool goes over without cutting.
    let faint = depth * 0.03;
    let lines = ((b1 - b0) / spacing).floor() as usize;
    let mut out = Vec::new();
    for k in 0..lines {
        let b = b0 + spacing * (k as f64 + 0.5);
        let count = ((a1 - a0) / step).ceil() as usize;
        let mut runs: Vec<Run> = Vec::new();
        let mut run: Run = Vec::new();
        for i in 0..=count {
            let a = a0 + (a1 - a0) * i as f64 / count as f64;
            let local = [a * along[0] + b * across[0], a * along[1] + b * across[1]];
            let on_job = [src.at[0] + local[0], src.at[1] + local[1]];
            let within = (-1e-9..=w + crate::geom::SAME).contains(&local[0])
                && (-1e-9..=h + crate::geom::SAME).contains(&local[1])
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

/// The distance between lines when none is given: the deepest grooves just meet their neighbours.
pub fn spacing_for(depth: f64, tool_angle: f64) -> f64 {
    2.0 * depth * (tool_angle.to_radians() / 2.0).tan()
}

fn half() -> f64 {
    0.5
}

fn yes() -> bool {
    true
}

fn one() -> f64 {
    1.0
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
        let length = (q.0[0] - p.0[0]).hypot(q.0[1] - p.0[1]).max(crate::geom::NIL);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture dark on its left half, white on its right.
    fn half_dark() -> Shades {
        let (w, h) = (40, 20);
        Shades { w, h, dark: (0..w * h).map(|i| if i % w < w / 2 { 1.0 } else { 0.0 }).collect(), faces: Vec::new() }
    }

    fn src(light_deep: bool) -> PhotoSource {
        PhotoSource { file: String::new(), at: [1.0, 2.0], size: [4.0, 2.0], light_deep, ..PhotoSource::default() }
    }

    #[test]
    fn dark_parts_are_carved_and_white_ones_left() {
        let lines = grooves(&src(false), &half_dark(), 0.1, 0.2, 0.0, &|_| true);
        assert_eq!(lines.len(), 10, "2 high, a line every 0.2");
        for runs in &lines {
            assert_eq!(runs.len(), 1);
            for (p, d) in &runs[0] {
                assert!(p[0] < 1.0 + 2.0 + 0.2, "only the dark left half: {p:?}");
                assert!(*d <= 0.1 + 1e-9);
            }
            assert!(runs[0].iter().any(|(_, d)| (*d - 0.1).abs() < 1e-6), "full depth in the black");
        }
    }

    #[test]
    fn light_deep_carves_the_other_half() {
        let lines = grooves(&src(true), &half_dark(), 0.1, 0.2, 0.0, &|_| true);
        assert!(lines.iter().flatten().flatten().all(|(p, _)| p[0] > 1.0 + 2.0 - 0.2));
    }

    #[test]
    fn lines_go_one_way_then_the_other() {
        let lines = grooves(&src(false), &half_dark(), 0.1, 0.2, 0.0, &|_| true);
        let goes_right = |r: &Run| r.last().unwrap().0[0] > r[0].0[0];
        assert!(goes_right(&lines[0][0]));
        assert!(!goes_right(&lines[1][0]));
    }

    #[test]
    fn grooves_stay_inside_the_chosen_shapes_and_the_picture() {
        let lines = grooves(&src(false), &half_dark(), 0.1, 0.2, 30.0, &|p| p[1] < 3.0);
        assert!(!lines.is_empty());
        for (p, _) in lines.iter().flatten().flatten() {
            assert!(p[1] < 3.0 + 1e-9 && p[1] >= 2.0 - 1e-9 && p[0] >= 1.0 - 1e-9 && p[0] <= 5.0 + 1e-9, "{p:?}");
        }
    }

    #[test]
    fn even_darkness_needs_only_the_ends_of_a_run() {
        let run: Run = (0..50).map(|i| ([i as f64 * 0.1, 0.0], 0.05)).collect();
        assert_eq!(thinned(run, 0.001).len(), 2);
    }

    #[test]
    fn the_spacing_lets_the_deepest_grooves_meet() {
        assert!((spacing_for(0.1, 90.0) - 0.2).abs() < 1e-9);
        assert!((spacing_for(0.1, 60.0) - 0.2 * (30f64).to_radians().tan()).abs() < 1e-9);
    }
}
