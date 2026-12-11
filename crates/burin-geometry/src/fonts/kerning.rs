//! The kerning of a font that has it in its `GPOS` table, as most made this century do.

use ab_glyph::GlyphId;
use ttf_parser::gpos::{PairAdjustment, PositioningSubtable};
use ttf_parser::{Face, Tag};

/// The pairs of letters a font brings closer or sets apart: lists added to each other, each of them in
/// parts of which the first to know a pair counts.
pub(super) struct Kerning<'a> {
    lists: Vec<Vec<PairAdjustment<'a>>>,
}

impl<'a> Kerning<'a> {
    /// What the font in `bytes` (face `index` of them) has. None when its `GPOS` table has no kerning.
    pub(super) fn of(bytes: &'a [u8], index: u32) -> Option<Kerning<'a>> {
        let gpos = Face::parse(bytes, index).ok()?.tables().gpos?;
        let mut wanted: Vec<u16> =
            gpos.features.into_iter().filter(|f| f.tag == Tag::from_bytes(b"kern")).flat_map(|f| f.lookup_indices).collect();
        wanted.sort_unstable();
        wanted.dedup();
        let pairs = |part| match part {
            PositioningSubtable::Pair(pairs) => Some(pairs),
            _ => None,
        };
        let lists: Vec<Vec<PairAdjustment>> =
            wanted.into_iter().filter_map(|i| Some(gpos.lookups.get(i)?.subtables.into_iter().filter_map(pairs).collect())).collect();
        (!lists.is_empty()).then_some(Kerning { lists })
    }

    /// How much further apart two letters are, in the font's units: less than 0 when closer.
    pub(super) fn between(&self, first: GlyphId, second: GlyphId) -> f64 {
        let (a, b) = (ttf_parser::GlyphId(first.0), ttf_parser::GlyphId(second.0));
        self.lists.iter().filter_map(|parts| parts.iter().find_map(|part| in_part(part, a, b))).map(f64::from).sum()
    }
}

/// What one part of a list says of a pair; None when it doesn't know it.
fn in_part(part: &PairAdjustment, a: ttf_parser::GlyphId, b: ttf_parser::GlyphId) -> Option<i16> {
    let at = part.coverage().get(a)?;
    let (first, _) = match part {
        PairAdjustment::Format1 { sets, .. } => sets.get(at)?.get(b)?,
        PairAdjustment::Format2 { classes, matrix, .. } => matrix.get((classes.0.get(a), classes.1.get(b)))?,
    };
    Some(first.x_advance)
}
