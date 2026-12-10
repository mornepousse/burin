//! Tests of the earlier versions kept of a project.

use super::versions::keep_before_saving;
use super::versions::list;
use super::versions::name_at;
use super::versions::time_in_name;
use super::versions::to_remove;
use super::*;

fn v(time: u64, size: u64) -> Version {
    Version { file: PathBuf::from(format!("{time}")), time, size }
}

#[test]
fn names_carry_their_time_both_ways() {
    for t in [0, 951782400, 1794041400, 1794041459] {
        let name = name_at("my wheel 2", t);
        assert_eq!(time_in_name(name.trim_end_matches(".burin")), Some(t), "{name}");
    }
    assert_eq!(name_at("wheel", 1794041400), "wheel 2026-11-07 085000.burin");
    assert_eq!(time_in_name("wheel"), None);
    assert_eq!(time_in_name("wheel 2026-13-07 085000"), None);
}

#[test]
fn older_versions_thin_out_by_age() {
    let now = 100 * DAY_SECONDS;
    // Every minute for the last 2 hours, newest first.
    let versions: Vec<Version> = (0..120).map(|m| v(now - m * 60, 1)).collect();
    let gone = to_remove(&versions, now, u64::MAX);
    let kept: Vec<u64> = (0..versions.len()).filter(|i| !gone.contains(i)).map(|i| (now - versions[i].time) / 60).collect();
    assert_eq!(kept[0], 0, "the newest stays");
    assert_eq!(kept.iter().filter(|m| **m < 60).count(), 60, "all of the last hour: {kept:?}");
    assert!(kept.iter().filter(|m| **m >= 60).count() <= 2, "one an hour after that: {kept:?}");

    // A version a day for 90 days: daily for a month, then weekly.
    let versions: Vec<Version> = (0..90).map(|d| v(now - d * DAY_SECONDS, 1)).collect();
    let gone = to_remove(&versions, now, u64::MAX);
    let kept = versions.len() - gone.len();
    assert!((30 + 8..=30 + 10).contains(&kept), "{kept}");
}

#[test]
fn the_size_limit_drops_the_oldest_but_never_the_newest() {
    let now = 10 * DAY_SECONDS;
    let versions: Vec<Version> = (0..5).map(|d| v(now - d * DAY_SECONDS, 100)).collect();
    assert_eq!(to_remove(&versions, now, 250), [2, 3, 4]);
    assert_eq!(to_remove(&versions, now, 1), [1, 2, 3, 4]);
}

#[test]
fn a_version_is_kept_before_each_save_but_not_twice() {
    let dir = std::env::temp_dir().join(format!("burin-backups-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let project = dir.join("my wheel.burin");
    let on = Settings::default();
    assert_eq!(keep_before_saving(&project, b"new", 1000, on).unwrap(), None, "nothing there yet");
    crate::platform::write(&project, "one").unwrap();
    let first = keep_before_saving(&project, b"new", 2000, on).unwrap().unwrap();
    assert_eq!(crate::platform::read_to_string(&first).unwrap(), "one");
    assert!(first.starts_with(dir.join("my wheel-backups")));
    assert_eq!(keep_before_saving(&project, b"new", 2001, on).unwrap(), None, "the same again isn't kept");
    assert_eq!(keep_before_saving(&project, b"one", 2002, on).unwrap(), None, "not changing, nothing kept");
    crate::platform::write(&project, "two").unwrap();
    keep_before_saving(&project, b"new", 2000, on).unwrap().unwrap();
    assert_eq!(list(&project).len(), 2, "same second, both kept");
    assert_eq!(keep_before_saving(&project, b"new", 3000, Settings { on: false, ..on }).unwrap(), None);
    assert_eq!(keep_before_saving(&dir.join("other.nc"), b"new", 3000, on).unwrap(), None);
    let _ = std::fs::remove_dir_all(&dir);
}
