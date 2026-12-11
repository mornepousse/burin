//! Finding shapes that are alike, and changing them all at once.

use crate::project::shapes::{classify, Class};
use crate::project::Datum;
use crate::ui::app::*;

impl App {
    /// Adds to the selection every shape alike one that is already selected.
    pub(crate) fn select_similar(&mut self, tol: f64) {
        let seeds: Vec<Class> = self.work.chosen_vectors().filter_map(classify).collect();
        if seeds.is_empty() {
            self.work.notices.status = crate::i18n::tr("Select one shape first, then its look-alikes can be found.").into();
            return;
        }
        let matches: Vec<u64> = self
            .work
            .doc
            .vectors
            .iter()
            .filter(|v| self.work.doc.sight().can_pick(v) && classify(v).is_some_and(|c| seeds.iter().any(|s| s.same_as(&c, tol))))
            .map(|v| v.id)
            .collect();
        self.work.notices.status = tn!(matches.len(), "{} similar shape selected.", "{} similar shapes selected.", matches.len());
        self.work.selection.shapes = matches;
    }

    /// Resizes each selected shape on its own: circles to `d`, the others to `w` by `h`.
    /// A value of `None` leaves that size as it is, or has it follow the other with `in_proportion`.
    pub(crate) fn resize_each(&mut self, d: Option<f64>, w: Option<f64>, h: Option<f64>, anchor: Datum, in_proportion: bool) -> usize {
        if d.is_some_and(|v| v <= 0.0) || w.is_some_and(|v| v <= 0.0) || h.is_some_and(|v| v <= 0.0) {
            self.work.notices.status = crate::i18n::tr("Sizes must be above zero.").into();
            return 0;
        }
        self.work.checkpoint();
        let changed = self.work.doc.vectors.resize_each(&self.work.selection.shapes, d, w, h, anchor, in_proportion);
        self.work.notices.status = tn!(changed, "Changed {changed} shape.", "Changed {changed} shapes.");
        changed
    }

    /// Toolpaths stay as they are until Recalculate is pressed: this only notes which are out of date,
    /// once the change is over, and says so.
    pub(crate) fn note_changed_shapes(&mut self) {
        self.work.doc.pieces_mut().tidy();
        let dragging = !matches!(self.drawing.view2d.drag, crate::ui::drawing::types::Drag::None);
        if dragging || self.drawing.nudging || self.machining.recalc.is_some() {
            return;
        }
        let mut print = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |v: u64| {
            print ^= v;
            print = print.wrapping_mul(0x100_0000_01b3);
        };
        for v in &self.work.doc.vectors {
            eat(v.id);
            eat(u64::from(v.construction));
            eat(v.layer as u64);
            for q in v.paths.iter().flat_map(|p| p.pts.iter()) {
                eat(q[0].to_bits());
                eat(q[1].to_bits());
            }
        }
        for t in &self.work.doc.toolpaths {
            eat(std::sync::Arc::as_ptr(&t.moves) as usize as u64);
        }
        eat(u64::from(self.machining.stale.all));
        if self.machining.stale.shapes_print == Some(print) {
            return;
        }
        self.machining.stale.shapes_print = Some(print);
        let before = self.machining.stale.behind.len();
        self.machining.stale.behind = self.work.doc.follow_tasks().into_iter().map(|(i, _)| i).collect();
        if self.machining.stale.all {
            self.machining.stale.behind = (0..self.work.doc.toolpaths.len()).collect();
        }
        if self.machining.stale.behind.len() > before {
            self.work.notices.status = tn!(
                self.machining.stale.behind.len(),
                "{} toolpath no longer matches its shapes. Use Recalculate when you're ready.",
                "{} toolpaths no longer match their shapes. Use Recalculate when you're ready.",
                self.machining.stale.behind.len()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cam::toolpath;
    use crate::geom::{self, as_circle, circle, rect, Path, P};
    use crate::project::{Layer, Prim};
    use crate::ui::ui_tests::new_job as app;

    fn hole(a: &mut App, c: P, d: f64) -> u64 {
        a.work.doc.add_vector(vec![Path::closed(circle(c, d / 2.0))], Prim::Free)
    }

    #[test]
    fn imported_circles_and_rectangles_are_recognised() {
        let mut a = app();
        let c = hole(&mut a, [1.0, 1.0], 0.16);
        let r = a.work.doc.add_vector(vec![Path::closed(rect([5.0, 5.0], 2.0, 1.0, 0.0))], Prim::Free);
        let s = a.work.doc.add_vector(vec![Path::closed(geom::star([5.0, 5.0], 2.0, 1.0, 5))], Prim::Free);
        let class = |a: &App, id| classify(a.work.doc.vectors.iter().find(|v| v.id == id).unwrap()).unwrap();
        assert!(matches!(class(&a, c), Class::Circle { d } if (d - 0.16).abs() < 1e-3));
        assert!(matches!(class(&a, r), Class::Rectangle { w, h } if (w - 2.0).abs() < 1e-9 && (h - 1.0).abs() < 1e-9));
        assert!(matches!(class(&a, s), Class::Other { .. }));
    }

    #[test]
    fn groups_collect_same_size_holes() {
        let mut a = app();
        for i in 0..4 {
            hole(&mut a, [1.0 + i as f64, 1.0], 0.16);
        }
        hole(&mut a, [1.0, 3.0], 0.25);
        let groups = a.work.doc.vectors.similar_groups(a.work.doc.sight(), 0.005, None);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].ids.len(), 4);
        assert!(groups[0].class.describe("inches").contains("0.16"));
    }

    #[test]
    fn select_similar_finds_all_holes_of_the_same_size_only() {
        let mut a = app();
        let first = hole(&mut a, [1.0, 1.0], 0.16);
        hole(&mut a, [2.0, 1.0], 0.16);
        hole(&mut a, [3.0, 1.0], 0.16);
        let other = hole(&mut a, [4.0, 1.0], 0.5);
        a.work.selection.shapes = vec![first];
        a.select_similar(0.005);
        assert_eq!(a.work.selection.shapes.len(), 3);
        assert!(!a.work.selection.shapes.contains(&other));
    }

    #[test]
    fn locked_and_hidden_layers_are_left_out() {
        let mut a = app();
        let first = hole(&mut a, [1.0, 1.0], 0.16);
        a.work.doc.layers.push(Layer::named("Locked"));
        a.work.doc.active_layer = 1;
        hole(&mut a, [2.0, 1.0], 0.16);
        a.work.doc.layers[1].locked = true;
        a.work.selection.shapes = vec![first];
        a.select_similar(0.005);
        assert_eq!(a.work.selection.shapes, vec![first]);
    }

    #[test]
    fn resizing_all_holes_keeps_each_centre() {
        let mut a = app();
        let ids: Vec<u64> = (0..3).map(|i| hole(&mut a, [1.0 + i as f64 * 2.0, 2.0], 0.16)).collect();
        a.work.selection.shapes = ids.clone();
        assert_eq!(a.resize_each(Some(0.25), None, None, Datum::Centre, false), 3);
        for (i, id) in ids.iter().enumerate() {
            let v = a.work.doc.vectors.iter().find(|v| v.id == *id).unwrap();
            let (c, r) = as_circle(&v.paths[0]).unwrap();
            assert!((r - 0.125).abs() < 1e-3, "radius {r}");
            assert!((c[0] - (1.0 + i as f64 * 2.0)).abs() < 1e-6 && (c[1] - 2.0).abs() < 1e-6, "{c:?}");
            assert!(matches!(v.prim, Prim::Circle { .. }), "stays an editable circle");
        }
        a.do_undo();
        let (_, r) = as_circle(&a.work.doc.vectors[0].paths[0]).unwrap();
        assert!((r - 0.08).abs() < 1e-3, "one undo restores them all");
    }

    #[test]
    fn mixed_selection_changes_each_kind_by_its_own_field() {
        let mut a = app();
        let h = hole(&mut a, [1.0, 1.0], 0.16);
        let r = a
            .work
            .doc
            .add_vector(vec![Path::closed(rect([5.0, 5.0], 2.0, 1.0, 0.0))], Prim::Rect { c: [5.0, 5.0], w: 2.0, h: 1.0, corner: 0.0 });
        a.work.selection.shapes = vec![h, r];
        a.resize_each(Some(0.3), Some(4.0), None, Datum::Centre, false);
        let (lo, hi) = geom::bbox(&a.work.doc.vectors[1].paths).unwrap();
        assert!((hi[0] - lo[0] - 4.0).abs() < 1e-9 && (hi[1] - lo[1] - 1.0).abs() < 1e-9);
        assert!(matches!(a.work.doc.vectors[1].prim, Prim::Rect { w, .. } if (w - 4.0).abs() < 1e-9));
        let (_, radius) = as_circle(&a.work.doc.vectors[0].paths[0]).unwrap();
        assert!((radius - 0.15).abs() < 1e-3);
    }

    #[test]
    fn each_shape_can_keep_its_proportions() {
        let mut a = app();
        let ids: Vec<u64> = [(2.0, 1.0), (1.0, 3.0)]
            .into_iter()
            .map(|(w, h)| {
                let prim = Prim::Rect { c: [5.0, 5.0], w, h, corner: 0.1 };
                a.work.doc.add_vector(prim.paths(), prim)
            })
            .collect();
        a.work.selection.shapes = ids;
        a.resize_each(None, Some(4.0), None, Datum::Centre, true);
        let sizes: Vec<(f64, f64)> =
            a.work.doc.vectors.iter().map(|v| geom::bbox(&v.paths).map(|(lo, hi)| (hi[0] - lo[0], hi[1] - lo[1])).unwrap()).collect();
        assert!((sizes[0].1 - 2.0).abs() < 1e-9 && (sizes[1].1 - 12.0).abs() < 1e-9, "{sizes:?}");
        // What each is drawn as still matches its line.
        assert!(a.work.doc.vectors.iter().all(|v| v.prim.paths()[0]
            .pts
            .iter()
            .zip(&v.paths[0].pts)
            .all(|(p, q)| (p[0] - q[0]).hypot(p[1] - q[1]) < 1e-9)));
    }

    #[test]
    fn zero_or_negative_sizes_are_refused() {
        let mut a = app();
        let h = hole(&mut a, [1.0, 1.0], 0.16);
        a.work.selection.shapes = vec![h];
        assert_eq!(a.resize_each(Some(0.0), None, None, Datum::Centre, false), 0);
        assert!(a.work.undo.is_empty());
    }

    #[test]
    fn toolpaths_wait_for_recalculate_after_resizing_holes() {
        let mut a = app();
        let ids: Vec<u64> = (0..2).map(|i| hole(&mut a, [2.0 + i as f64 * 3.0, 3.0], 1.0)).collect();
        a.work.selection.shapes = ids;
        a.start_op(toolpath::OpKind::Profile);
        a.calculate_op();
        assert_eq!(a.work.doc.toolpaths[0].op.source.len(), 2);
        let widest =
            |a: &App| a.work.doc.toolpaths[0].moves.iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p[0]).fold(0.0, f64::max);
        let before = widest(&a);
        a.resize_each(Some(2.0), None, None, Datum::Centre, false);
        assert_eq!(widest(&a), before, "not on its own");
        a.recalculate_all();
        assert!((widest(&a) - before - 0.5).abs() < 0.02, "{} -> {}", before, widest(&a));
    }
}
