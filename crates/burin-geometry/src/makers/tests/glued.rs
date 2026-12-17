//! With the Assembly it starts with (glued for all but the crate, which starts stacked with hand holes), every model
//! builds exactly the pieces it built before the assembly options existed.

use crate::makers::{catalogue, Common, Values};

/// A fingerprint (FNV-1a, 64 bits) of the pieces each model builds at its start values, 18 mm board, 6 mm
/// cutter, 0.1 mm play, taken before screws, bolts and handles were added.
const GLUED_PIECES: [(&str, u64); 66] = [
    ("open_box", 0x301ac00de100f01b),
    ("angled_box", 0x516fec0adc767368),
    ("polygon_box", 0x4d44f87636fe02ff),
    ("sliding_lid_box", 0x987f13691d5a3753),
    ("drawer", 0x4ed5d91934f218e5),
    ("stackable_crate", 0x7b5b811d4331410e),
    ("two_part_box", 0x72cb4529f0f2a75f),
    ("half_box", 0xe56fcddacfd59a52),
    ("uneven_box", 0xb780576d8412833a),
    ("electronics_box", 0x3ab309e4abfe490b),
    ("notes_holder", 0xb2b3124fa58d2c76),
    ("hole_pattern", 0x1918fea58ad900fe),
    ("gear", 0x9e72bfad4b0d28d5),
    ("pulley", 0x0e3a23e2de0598f7),
    ("concave_knob", 0xc4943ca0c8d96d1c),
    ("wavy_knob", 0x466b593b4d4063d1),
    ("l_beam", 0xb5669fa179876f8f),
    ("z_beam", 0xf26b13f3188a12df),
    ("motor_mount", 0x1987b5cf014da516),
    ("front_panel", 0xe7a4be8727d7e6a3),
    ("joined_panel", 0x47d6f4767494c0f2),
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
    ("key_holder", 0xb7425b663332e541),
    ("wall_hook", 0xe5b159766525a294),
    ("chisel_holder", 0xa7e4881e11ffcba7),
    ("pliers_holder", 0x525602c3270f216b),
    ("wrench_holder", 0xfae2ae4134131f65),
    ("roll_holder", 0x0d62ccfd2371e6b5),
    ("wall_rack", 0x39fbda52a946f6e0),
    ("slotted_holder", 0x57bbe478c3b084b0),
    ("wall_stairs", 0xbbeea6e6443b7e14),
    ("pegboard", 0x89928a930b8c9429),
    ("wall_bin", 0xad7b404f241b1adb),
    ("caliper_holder", 0x61df80ab87aa4805),
    ("bird_house", 0x511d1eab93071941),
    ("fat_ball_feeder", 0x7b1c645b165e79f3),
    ("desk_sign", 0x9c3524347ffb9078),
    ("photo_frame", 0xc76aa029b551f09e),
    ("engraving_frame", 0x4ea07739dc4e05f1),
    ("book_stand", 0xc6d4e1550e2b79c9),
    ("laptop_stand", 0xf7a1ce69ba78b9ff),
    ("phone_stand", 0x1192ab9b265206e8),
    ("leaflet_display", 0xff141f39453ec70c),
    ("shadow_box", 0x4abd0e741384a700),
    ("clock", 0xcd3ace2bd4b6eeb7),
    ("coin_bank", 0x9a886f262665c483),
    ("ramp", 0x700d084cb8646a6c),
    ("drill_gauge", 0xbed02c005a0c33ae),
    ("drill_stand", 0x714fd024792882cb),
    ("spool", 0x4dd16369df6c9406),
    ("dice_tower", 0xa668b7d64303d51c),
    ("dice_box", 0x92ce3d12d2d39f06),
    ("block_puzzle", 0xaf9902a18a298aaa),
    ("royal_game", 0x56ea00a2e0482662),
    ("jigsaw", 0x0687408e316c3cd3),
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
    let mut changed: Vec<String> = Vec::new();
    for maker in catalogue() {
        let common = Common::new(18.0, 6.0, 0.1).with_assembly(maker.assembly);
        let pieces = maker.pieces(&Values::starting(maker.settings), &common);
        let text = format!("{pieces:?}");
        let found = GLUED_PIECES.iter().find(|(key, _)| *key == maker.key);
        let Some((_, wanted)) = found else { panic!("{}: no fingerprint", maker.key) };
        let now = fingerprint(&text);
        if now != *wanted {
            changed.push(format!("{}: its glued pieces changed, now {now:#018x}", maker.key));
        }
    }
    assert!(changed.is_empty(), "{changed:#?}");
    assert_eq!(catalogue().len(), GLUED_PIECES.len());
}
