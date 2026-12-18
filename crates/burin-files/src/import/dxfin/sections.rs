//! A DXF file's sections: its unit, its hidden layers, its blocks and the entities drawn.

use super::entity::{entity_at, Block, Entity};
use std::collections::{HashMap, HashSet};

/// The longest name of a layer or a block, in letters, as the DXF format allows.
const LONGEST_NAME: usize = 255;

/// What the sections of a DXF file hold that the drawing is made from. Names of layers and blocks
/// are the same in small and big letters: they are kept here in big ones.
#[derive(Default)]
pub(super) struct Sections<'a> {
    /// `$INSUNITS`, the unit of the numbers.
    pub(super) unit_code: Option<i64>,
    /// `$MEASUREMENT`: whether the drawing is metric.
    pub(super) metric: Option<bool>,
    /// The layers turned off: what is on them doesn't show.
    pub(super) off: HashSet<String>,
    /// The layers frozen: what is inserted on them doesn't show either, whatever its own layer.
    pub(super) frozen: HashSet<String>,
    pub(super) blocks: HashMap<String, Block<'a>>,
    pub(super) top: Vec<Entity<'a>>,
}

impl<'a> Sections<'a> {
    pub(super) fn of(pairs: &[(i32, &'a str)]) -> Sections<'a> {
        let mut out = Sections::default();
        let mut section = "";
        let mut i = 0;
        while i < pairs.len() {
            match (section, pairs[i]) {
                (_, (0, "SECTION")) => {
                    section = pairs.get(i + 1).filter(|p| p.0 == 2).map_or("", |p| p.1);
                    i += 2;
                }
                (_, (0, "ENDSEC")) => {
                    section = "";
                    i += 1;
                }
                ("HEADER", (9, "$INSUNITS")) => {
                    out.unit_code = pairs.get(i + 1).filter(|p| p.0 == 70).and_then(|p| p.1.parse().ok());
                    i += 1;
                }
                ("HEADER", (9, "$MEASUREMENT")) => {
                    out.metric = pairs.get(i + 1).filter(|p| p.0 == 70).map(|p| p.1 == "1");
                    i += 1;
                }
                ("TABLES", (0, "LAYER")) => {
                    let (layer, next) = entity_at(pairs, i);
                    out.add_layer(&layer);
                    i = next.max(i + 1);
                }
                ("BLOCKS", (0, "BLOCK")) => i = out.add_block(pairs, i),
                ("ENTITIES", (0, _)) => {
                    let (e, next) = entity_at(pairs, i);
                    out.top.push(e);
                    i = next.max(i + 1);
                }
                _ => i += 1,
            }
        }
        out
    }

    fn add_layer(&mut self, layer: &Entity) {
        let name = key(layer.text(2).unwrap_or(""));
        if layer.num(62, 7.0) < 0.0 {
            self.off.insert(name.clone());
        }
        if layer.num(70, 0.0) as i64 & 1 == 1 {
            self.frozen.insert(name);
        }
    }

    /// The block starting at pair `i`, and where the reading goes on after it.
    fn add_block(&mut self, pairs: &[(i32, &'a str)], mut i: usize) -> usize {
        let (header, next) = entity_at(pairs, i);
        let name = key(header.text(2).unwrap_or(""));
        let base = [header.num(10, 0.0), header.num(20, 0.0)];
        let mut entities = Vec::new();
        i = next;
        while i < pairs.len() && !(pairs[i].0 == 0 && (pairs[i].1 == "ENDBLK" || pairs[i].1 == "ENDSEC")) {
            let (e, next) = entity_at(pairs, i);
            entities.push(e);
            i = next.max(i + 1);
        }
        self.blocks.insert(name, Block { base, entities });
        i
    }
}

/// A layer's or a block's name, the same in small and big letters.
pub(super) fn key(name: &str) -> String {
    layer_name(name).to_uppercase()
}

/// A name as it is kept: no longer than the DXF format allows, cut there when a file gives a
/// longer one.
pub(super) fn layer_name(name: &str) -> &str {
    match name.char_indices().nth(LONGEST_NAME) {
        Some((cut, _)) => name.get(..cut).unwrap_or(name),
        None => name,
    }
}
