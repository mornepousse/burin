//! Tests of the names given to files that would overwrite others.

/// A taken name gets the first free number, for a folder as for a file; a free one stays.
#[test]
fn a_taken_name_gets_the_next_free_number() {
    let dir = std::env::temp_dir().join(format!("burin-unused-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("pieces")).unwrap();
    std::fs::create_dir_all(dir.join("pieces-2")).unwrap();
    std::fs::write(dir.join("part.step"), "x").unwrap();
    assert_eq!(super::unused_path(dir.join("pieces")), dir.join("pieces-3"));
    assert_eq!(super::unused_path(dir.join("part.step")), dir.join("part-2.step"));
    assert_eq!(super::unused_path(dir.join("free")), dir.join("free"));
    std::fs::remove_dir_all(&dir).unwrap();
}
