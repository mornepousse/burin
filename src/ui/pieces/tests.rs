//! Tests of the pieces folder.

use super::*;
use std::path::PathBuf;

#[test]
fn file_names_are_made_safe() {
    assert_eq!(file_stem_of("Roue avant 2"), "Roue avant 2");
    assert_eq!(file_stem_of("a/b:c"), "a_b_c");
    assert_eq!(file_stem_of(r#"1:2"3/4'5<6>7?8*9|0^1\2"#), "1_2_3_4_5_6_7_8_9_0_1_2");
    assert_eq!(file_stem_of("Découpe (6 mm) 1.5"), "Découpe (6 mm) 1.5", "only those");
    assert_eq!(file_stem_of("  "), "toolpaths");
}

#[test]
fn a_file_with_no_extension_gets_the_post_processors() {
    assert_eq!(with_extension(PathBuf::from("/a/plate"), "tap"), PathBuf::from("/a/plate.tap"));
    assert_eq!(with_extension(PathBuf::from("/a/plate.nc"), "tap"), PathBuf::from("/a/plate.nc"));
}
