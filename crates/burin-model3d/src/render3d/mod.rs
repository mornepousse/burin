//! The 3D picture's own sums, on plain numbers: the grain of wood, how bright a lit spot is, and
//! the filters that soften and shrink a grid of heights before it is shaded.

mod baked;
mod wood_table;

pub use baked::{Baked, MOST_CROWDING, SHADE_CELLS};
pub use wood_table::{WoodTable, GRAIN_PER_DEPTH};

/// Main light, from the viewer's side so the walls they look at are lit, and a weak one
/// from the other side so nothing goes black (`FILL_LIGHT`).
pub const KEY_LIGHT: [f32; 3] = [-0.46, -0.38, 0.8];
/// The weak light from the side away from the main one, so nothing goes black.
const FILL_LIGHT: [f32; 3] = [0.5, 0.25, 0.45];

/// A soft, repeatable wobble for wood grain.
fn noise(v: f32) -> f32 {
    let (i, t) = (v.floor(), v.fract());
    let hash = |n: f32| ((n * 127.1).sin() * 43758.547).fract().abs();
    let s = t * t * (3.0 - 2.0 * t);
    hash(i) * (1.0 - s) + hash(i + 1.0) * s
}

/// The colour of wood between two shades at a place on the board, its grain running along X.
pub fn wood(a: [u8; 3], b: [u8; 3], x: f32, y: f32) -> [f32; 3] {
    let drift = y + 0.08 * noise(x * 0.45) + 0.03 * noise(x * 1.7 + 9.0);
    let grain = 0.5 * noise(drift * 2.3) + 0.3 * noise(drift * 6.1 + 4.0) + 0.2 * noise(drift * 17.0 + 8.0);
    let t = grain.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] as f32 * (1.0 - t) + b[i] as f32 * t)
}

/// Brightness from a surface direction, how open the spot is and how much it is in shadow.
pub fn lit(n: [f32; 3], open: f32, shadow: f32, key: [f32; 3]) -> f32 {
    let dot = |l: [f32; 3]| (n[0] * l[0] + n[1] * l[1] + n[2] * l[2]).max(0.0);
    let raw = |d: f32, f: f32, o: f32, s: f32| o * (0.34 + 0.22 * f) + 0.62 * d * (1.0 - 0.8 * s) * o.sqrt();
    // A flat, open top is the wood's own colour.
    let flat = raw(key[2], FILL_LIGHT[2], 1.0, 0.0);
    raw(dot(key), dot(FILL_LIGHT), open, shadow) / flat
}

/// Runs `f` over rows of `data` on all processor cores.
pub fn par_rows<T: Send>(data: &mut [T], row: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    // One core is left for the window, so it stays alive while a picture is being made.
    let threads = burin_base::platform::threads(true);
    let rows = (data.len() / row.max(1)).max(1);
    let per = rows.div_ceil(threads).max(1);
    burin_base::platform::scope(|s| {
        for (c, chunk) in data.chunks_mut(row * per).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (r, line) in chunk.chunks_mut(row).enumerate() {
                    f(c * per + r, line);
                }
            });
        }
    });
}

/// The average height within `r` cells of each cell.
pub fn box_blur(z: &[f32], nx: usize, ny: usize, r: usize) -> Vec<f32> {
    let line = |get: &dyn Fn(usize) -> f32, n: usize, out: &mut dyn FnMut(usize, f32)| {
        let mut sum = 0.0f64;
        for i in 0..=r.min(n - 1) {
            sum += get(i) as f64;
        }
        let mut count = r.min(n - 1) + 1;
        for i in 0..n {
            out(i, (sum / count as f64) as f32);
            if i + r + 1 < n {
                sum += get(i + r + 1) as f64;
                count += 1;
            }
            if i >= r {
                sum -= get(i - r) as f64;
                count -= 1;
            }
        }
    };
    let mut across = vec![0f32; z.len()];
    par_rows(&mut across, nx, |y, row| {
        line(&|i| z[y * nx + i], nx, &mut |i, v| row[i] = v);
    });
    let mut out = vec![0f32; z.len()];
    for x in 0..nx {
        line(&|i| across[i * nx + x], ny, &mut |i, v| out[i * nx + x] = v);
    }
    out
}

/// A smaller copy of a grid, each cell the average of those around its place.
pub fn shrunk(z: &[f32], nx: usize, ny: usize, k: usize, sx: usize, sy: usize) -> Vec<f32> {
    if k == 1 {
        return z.to_vec();
    }
    let mut out = vec![0f32; sx * sy];
    par_rows(&mut out, sx, |y, row| {
        let (y0, y1) = ((y * k).saturating_sub(k / 2), (y * k + k / 2).min(ny - 1));
        for (x, value) in row.iter_mut().enumerate() {
            let (x0, x1) = ((x * k).saturating_sub(k / 2), (x * k + k / 2).min(nx - 1));
            let mut sum = 0f64;
            for j in y0..=y1 {
                for v in &z[j * nx + x0..=j * nx + x1] {
                    sum += *v as f64;
                }
            }
            *value = (sum / ((y1 - y0 + 1) * (x1 - x0 + 1)) as f64) as f32;
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinking_averages_and_keeps_the_places() {
        let z: Vec<f32> = (0..81).map(|i| (i % 9) as f32).collect();
        let small = shrunk(&z, 9, 9, 2, 5, 5);
        assert_eq!(small.len(), 25);
        // Along X it rises as before, a cell of the copy being two of the original.
        assert!((small[2] - 4.0).abs() < 1e-5, "{small:?}");
        assert!((small[3] - 6.0).abs() < 1e-5, "{small:?}");
    }
}
