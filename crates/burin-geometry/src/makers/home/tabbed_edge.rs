//! A straight side of an outline with a tab standing out of it, square to it: the tab of a board that
//! leans or slopes, which goes through a slot in the board lying on that side.

use crate::geom::P;

/// The points of the side from `from` towards `to`, `from` included and `to` left out, with a tab
/// standing `depth` out of it between the distances `tab[0]` and `tab[1]` from `from`. The outline
/// turns anticlockwise, so the outside is on the right of the way along the side.
pub(super) fn with_tab(from: P, to: P, tab: [f64; 2], depth: f64) -> Vec<P> {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let length = dx.hypot(dy);
    if length <= 0.0 {
        return vec![from];
    }
    let along = [dx / length, dy / length];
    let out = [along[1], -along[0]];
    let at = |s: f64, away: f64| [from[0] + along[0] * s + out[0] * away, from[1] + along[1] * s + out[1] * away];
    vec![from, at(tab[0], 0.0), at(tab[0], depth), at(tab[1], depth), at(tab[1], 0.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_on_a_side_going_east_stands_out_to_the_south() {
        let points = with_tab([0.0, 0.0], [100.0, 0.0], [30.0, 60.0], 18.0);
        assert_eq!(points, vec![[0.0, 0.0], [30.0, 0.0], [30.0, -18.0], [60.0, -18.0], [60.0, 0.0]]);
    }

    #[test]
    fn a_tab_on_a_side_going_up_stands_out_to_the_east() {
        let points = with_tab([100.0, 0.0], [100.0, 100.0], [10.0, 20.0], 5.0);
        assert_eq!(points[2], [105.0, 10.0]);
        assert_eq!(points[3], [105.0, 20.0]);
    }
}
