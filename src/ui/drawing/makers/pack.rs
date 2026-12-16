//! Pieces packed into a block of shelves: the picture of a model is near square (or as wide as its
//! card) instead of one long thin row.

/// The room between two pieces, as a share of the tallest.
const GAP_IN_HEIGHTS: f64 = 0.12;

/// Where the piece of a size goes, its lower left corner, in the block.
pub(super) struct Spot {
    pub at: [f64; 2],
}

/// The spots of pieces of these sizes (width, height), in their order, packed on shelves: tallest
/// first, each shelf filled up to the width that makes the whole block's width over height nearest
/// `aspect`. Pieces never overlap.
pub(super) fn shelves(sizes: &[[f64; 2]], aspect: f64) -> Vec<Spot> {
    let tallest = sizes.iter().map(|s| s[1]).fold(0.0, f64::max);
    let gap = tallest * GAP_IN_HEIGHTS;
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by(|&a, &b| sizes[b][1].total_cmp(&sizes[a][1]));
    let mut best: Option<(f64, Vec<Spot>)> = None;
    for width in shelf_widths(sizes, &order, gap) {
        let (spots, block) = fill(sizes, &order, gap, width);
        let off = ((block[0].max(1e-9) / block[1].max(1e-9)).ln() - aspect.max(1e-9).ln()).abs();
        if best.as_ref().is_none_or(|(b, _)| off < *b) {
            best = Some((off, spots));
        }
    }
    best.map_or_else(Vec::new, |(_, spots)| spots)
}

/// The shelf widths worth trying: the widest piece up to all of them in a row, at every point where
/// a shelf can end.
fn shelf_widths(sizes: &[[f64; 2]], order: &[usize], gap: f64) -> Vec<f64> {
    let widest = sizes.iter().map(|s| s[0]).fold(0.0, f64::max);
    let mut widths = Vec::new();
    let mut run = 0.0;
    for &k in order {
        run += sizes[k][0];
        if run >= widest {
            widths.push(run);
        }
        run += gap;
    }
    widths.push(widest);
    widths
}

/// The pieces on shelves no wider than `width` (one wider than that has a shelf alone), and the
/// block's width and height.
fn fill(sizes: &[[f64; 2]], order: &[usize], gap: f64, width: f64) -> (Vec<Spot>, [f64; 2]) {
    let mut spots: Vec<Spot> = sizes.iter().map(|_| Spot { at: [0.0; 2] }).collect();
    let (mut x, mut y, mut shelf_height, mut block_width) = (0.0, 0.0, 0.0f64, 0.0f64);
    for &k in order {
        let [w, h] = sizes[k];
        if x > 0.0 && x + w > width {
            y += shelf_height + gap;
            x = 0.0;
            shelf_height = 0.0;
        }
        spots[k].at = [x, y];
        x += w + gap;
        block_width = block_width.max(x - gap);
        shelf_height = shelf_height.max(h);
    }
    (spots, [block_width, y + shelf_height])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes() -> Vec<[f64; 2]> {
        vec![[100.0, 40.0], [100.0, 40.0], [30.0, 80.0], [60.0, 20.0], [60.0, 20.0], [200.0, 10.0]]
    }

    #[test]
    fn pieces_never_overlap() {
        for aspect in [0.5, 1.0, 1.25, 3.0] {
            let sizes = sizes();
            let spots = shelves(&sizes, aspect);
            assert_eq!(spots.len(), sizes.len());
            for a in 0..sizes.len() {
                for b in a + 1..sizes.len() {
                    let (pa, pb) = (spots[a].at, spots[b].at);
                    let apart = pa[0] + sizes[a][0] <= pb[0]
                        || pb[0] + sizes[b][0] <= pa[0]
                        || pa[1] + sizes[a][1] <= pb[1]
                        || pb[1] + sizes[b][1] <= pa[1];
                    assert!(apart, "pieces {a} and {b} overlap at aspect {aspect}");
                }
            }
        }
    }

    #[test]
    fn a_wide_target_makes_a_wider_block_than_a_tall_one() {
        let sizes = sizes();
        let extent = |aspect: f64| {
            let spots = shelves(&sizes, aspect);
            let right = spots.iter().zip(&sizes).map(|(s, z)| s.at[0] + z[0]).fold(0.0, f64::max);
            let top = spots.iter().zip(&sizes).map(|(s, z)| s.at[1] + z[1]).fold(0.0, f64::max);
            right / top
        };
        assert!(extent(3.0) > extent(0.5));
    }

    #[test]
    fn nothing_to_pack_gives_nothing() {
        assert!(shelves(&[], 1.0).is_empty());
    }

    #[test]
    fn one_piece_sits_at_the_corner() {
        let spots = shelves(&[[10.0, 20.0]], 1.0);
        assert_eq!(spots[0].at, [0.0, 0.0]);
    }
}
