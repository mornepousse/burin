//! Glued, with the default Assembly, every model builds exactly the pieces it built before the assembly
//! options existed.

use crate::makers::{catalogue, Common, Values};

/// A fingerprint (FNV-1a, 64 bits) of the pieces each model builds at its start values, 18 mm board, 6 mm
/// cutter, 0.1 mm play, taken before screws, bolts and handles were added.
const GLUED_PIECES: [(&str, u64); 14] = [
    ("open_box", 0x301ac00de100f01b),
    ("hole_pattern", 0x1918fea58ad900fe),
    ("compartment_tray", 0xa5a8d7e8eb0dad4a),
    ("divider_tray", 0x2bde5ed12472d09a),
    ("slanted_tray", 0x0655823423247d38),
    ("stepped_tray", 0x2a52fdbf2bbea1de),
    ("card_holder", 0xd6aa8809cfec4297),
    ("drill_box", 0x30a8207c4f1e45c2),
    ("pen_holder", 0xc2ffae189ba00b5a),
    ("paint_box", 0xbbb5942df5985cdb),
    ("storage_shelf", 0x8a1d440023b885ea),
    ("spice_rack", 0xe020496f76d0675f),
    ("can_rack", 0xfd755ec2c0e07e33),
    ("bottle_stack", 0xdc725c784af066cd),
];

fn fingerprint(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

#[test]
fn glued_models_build_the_pieces_they_always_built() {
    let common = Common::new(18.0, 6.0, 0.1);
    for maker in catalogue() {
        let pieces = maker.pieces(&Values::starting(maker.settings), &common);
        let text = format!("{pieces:?}");
        let found = GLUED_PIECES.iter().find(|(key, _)| *key == maker.key);
        let Some((_, wanted)) = found else { panic!("{}: no fingerprint", maker.key) };
        assert_eq!(fingerprint(&text), *wanted, "{}: its glued pieces changed", maker.key);
    }
    assert_eq!(catalogue().len(), GLUED_PIECES.len());
}
