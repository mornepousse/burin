//! Writing files on a computer.

use super::write;

#[test]
fn a_file_written_again_is_replaced_whole_and_nothing_is_left_beside() {
    let folder = std::env::temp_dir().join(format!("burin-write-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("job.nc");
    write(&file, "a long first version\n").unwrap();
    write(&file, "short\n").unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "short\n");
    let names: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, ["job.nc"], "nothing beside it");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_write_that_fails_leaves_nothing_behind() {
    let folder = std::env::temp_dir().join(format!("burin-write-missing-{}", std::process::id()));
    assert!(write(folder.join("job.nc"), "x").is_err(), "the folder isn't there");
    assert!(!folder.exists());
}
