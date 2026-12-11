//! The layers of a project: moved in their list, taken out of it, copied.

use super::Doc;
use crate::project::{Layer, Vector};
use std::collections::HashMap;

impl Doc {
    /// The layer that goes by one of these names; a new one, by the first of them, when there is none.
    pub fn layer_called(&mut self, names: &[&str]) -> usize {
        match self.layers.iter().position(|l| names.contains(&l.name.as_str())) {
            Some(i) => i,
            None => {
                self.layers.push(Layer::named(names[0]));
                self.layers.len() - 1
            }
        }
    }

    /// How many shapes each layer holds, those in groups too.
    pub fn shapes_per_layer(&self) -> Vec<usize> {
        fn add(v: &Vector, holds: &mut [usize]) {
            if let Some(n) = holds.get_mut(v.layer) {
                *n += 1;
            }
            v.members.iter().for_each(|m| add(m, holds));
        }
        let mut holds = vec![0; self.layers.len()];
        self.vectors.iter().for_each(|v| add(v, &mut holds));
        holds
    }

    /// Follows the layers to their new places everywhere they're spoken of. `to[i]` is where layer
    /// `i` went; None once it's gone, and what still speaks of it then goes by `instead`.
    fn relabel_layers(&mut self, to: &[Option<usize>], instead: usize) {
        let at = |l: usize| to.get(l).copied().flatten().unwrap_or(instead);
        for v in &mut self.vectors {
            v.each_mut(&mut |v| v.layer = at(v.layer));
        }
        for f in self.toolpaths.iter_mut().filter_map(|t| t.op.selector.as_mut()) {
            f.layers = f.layers.iter().filter_map(|l| to.get(*l).copied().flatten()).collect();
        }
        self.active_layer = at(self.active_layer).min(self.layers.len().saturating_sub(1));
    }

    /// Moves layer `from` to place `to` in the list.
    pub fn move_layer(&mut self, from: usize, to: usize) {
        let count = self.layers.len();
        let mut order: Vec<usize> = (0..count).collect();
        let moved = order.remove(from);
        order.insert(to, moved);
        let layer = self.layers.remove(from);
        self.layers.insert(to, layer);
        let places: Vec<Option<usize>> = (0..count).map(|i| order.iter().position(|o| *o == i)).collect();
        self.relabel_layers(&places, 0);
    }

    /// Takes layer `gone` out of the list; its shapes go to the first one left.
    pub fn remove_layer(&mut self, gone: usize) {
        let count = self.layers.len();
        self.layers.remove(gone);
        let places: Vec<Option<usize>> = (0..count).map(|i| (i != gone).then_some(i - usize::from(i > gone))).collect();
        self.relabel_layers(&places, 0);
    }

    /// Deletes the layers of `which` and the shapes on them. One layer is always left, empty.
    /// How many layers and how many shapes went.
    pub fn delete_layers(&mut self, which: &[usize]) -> (usize, usize) {
        let count = self.layers.len();
        let before = self.vectors.len();
        self.vectors.retain(|v| !which.contains(&v.layer));
        let mut kept: Vec<usize> = (0..count).filter(|i| !which.contains(i)).collect();
        if kept.is_empty() {
            kept.push(self.active_layer.min(count.saturating_sub(1)));
        }
        // What a group holds stays with it, on the group's own layer.
        for v in &mut self.vectors {
            let layer = v.layer;
            v.each_mut(&mut |m| {
                if !kept.contains(&m.layer) {
                    m.layer = layer;
                }
            });
        }
        let places: Vec<Option<usize>> = (0..count).map(|i| kept.iter().position(|k| *k == i)).collect();
        let layers = std::mem::take(&mut self.layers);
        self.layers = layers.into_iter().enumerate().filter(|(i, _)| kept.contains(i)).map(|(_, l)| l).collect();
        self.relabel_layers(&places, 0);
        (count - kept.len(), before - self.vectors.len())
    }

    /// Copies a layer with all its shapes just below it in the list; the copy, which goes by `name`, is
    /// the layer drawn on. The copies' numbers.
    pub fn duplicate_layer(&mut self, i: usize, name: String) -> Vec<u64> {
        let Some(mut layer) = self.layers.get(i).cloned() else { return Vec::new() };
        layer.name = name;
        layer.visible = true;
        let new = i + 1;
        self.layers.insert(new, layer);
        let count = self.layers.len() - 1;
        let places: Vec<Option<usize>> = (0..count).map(|k| Some(k + usize::from(k > i))).collect();
        self.relabel_layers(&places, 0);
        let mut pieces: HashMap<u64, u64> = HashMap::new();
        let mut copies: Vec<Vector> = self.vectors.iter().filter(|v| v.layer == i).cloned().collect();
        for c in &mut copies {
            c.each_mut(&mut |m| {
                m.id = self.new_id();
                if m.layer == i {
                    m.layer = new;
                }
                if let Some(p) = m.piece {
                    m.piece = Some(*pieces.entry(p).or_insert_with(|| self.new_id()));
                }
            });
        }
        for (old, fresh) in &pieces {
            if let Some(name) = self.piece_names.get(old).cloned() {
                self.piece_names.insert(*fresh, name);
            }
        }
        self.active_layer = new;
        let ids = copies.iter().map(|v| v.id).collect();
        self.vectors.extend(copies);
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::geom::{rect, Path};
    use crate::project::{Layer, Prim};

    /// Three layers, "Layer 1", "B" and "C", with a square on each of the first two.
    fn layered() -> Doc {
        let mut a = Doc::default();
        for name in ["B", "C"] {
            a.layers.push(Layer::named(name));
        }
        for layer in 0..2 {
            a.active_layer = layer;
            a.add_vector(vec![Path::closed(rect([2.0, 2.0], 1.0, 1.0, 0.0))], Prim::Free);
        }
        a.active_layer = 0;
        a
    }

    fn names(a: &Doc) -> Vec<&str> {
        a.layers.iter().map(|l| l.name.as_str()).collect()
    }

    fn on(a: &Doc) -> Vec<&str> {
        a.vectors.iter().map(|v| a.layers[v.layer].name.as_str()).collect()
    }

    #[test]
    fn shapes_and_toolpath_filters_follow_a_layer_moved_in_the_list() {
        let mut a = layered();
        let tool = crate::cam::toolpath::default_tools().remove(0);
        let mut op = crate::cam::toolpath::blank_op(crate::cam::toolpath::OpKind::Pocket, "Pocket".into(), tool, 1.0, Vec::new());
        op.selector = Some(crate::cam::toolpath::VectorFilter { layers: vec![1], ..Default::default() });
        a.toolpaths.push(crate::project::Toolpath {
            group: None,
            op,
            visible: true,
            color: [0; 3],
            moves: Default::default(),
            kept_moves: None,
            kept_steps: None,
            face: 0,
            sheet: 0,
        });
        let (first, shapes) = (a.layers[0].name.clone(), on(&a).len());
        a.move_layer(1, 0);
        assert_eq!(names(&a), ["B", first.as_str(), "C"]);
        assert_eq!((on(&a), shapes), (vec![first.as_str(), "B"], 2));
        assert_eq!(a.toolpaths[0].op.selector.as_ref().unwrap().layers, [0]);
        assert_eq!(a.active_layer, 1, "still drawing on the first");
        a.move_layer(0, 2);
        assert_eq!(names(&a), [first.as_str(), "C", "B"]);
        assert_eq!(on(&a), [first.as_str(), "B"]);
    }

    #[test]
    fn a_duplicated_layer_brings_its_shapes() {
        let mut a = layered();
        let copies = a.duplicate_layer(1, "B copy".into());
        assert_eq!(names(&a)[1..], ["B", "B copy", "C"]);
        assert_eq!(on(&a)[1..], ["B", "B copy"]);
        assert_eq!(copies, [a.vectors[2].id]);
        assert_ne!(a.vectors[1].id, a.vectors[2].id);
        assert_eq!(a.active_layer, 2);
    }

    #[test]
    fn deleting_layers_takes_their_shapes_and_leaves_at_least_one_layer() {
        let mut a = layered();
        let first = a.layers[0].name.clone();
        a.delete_layers(&[2]);
        assert_eq!((names(&a), a.vectors.len()), (vec![first.as_str(), "B"], 2), "an empty one");
        a.layers[0].visible = false;
        a.delete_layers(&[0]);
        assert_eq!((names(&a), on(&a)), (vec!["B"], vec!["B"]));
        a.delete_layers(&[0]);
        assert_eq!((names(&a), a.vectors.len()), (vec!["B"], 0));
    }

    #[test]
    fn a_removed_layers_shapes_stay_in_the_drawing() {
        let mut a = layered();
        let first = a.layers[0].name.clone();
        a.remove_layer(1);
        assert_eq!((names(&a), on(&a)), (vec![first.as_str(), "C"], vec![first.as_str(), first.as_str()]));
    }
}
