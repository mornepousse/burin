//! The earlier versions of a project on the disk: their names, which are kept and which thinned out.

use super::folder_for;
use super::Settings;
use super::Version;
use super::DAY_SECONDS;
use super::PROJECT_EXTENSION;
use std::path::{Path, PathBuf};

/// Within this many seconds, every version stays; then one an hour for a day, one a day for 30 days,
/// one a week.
const RECENT_SECONDS: u64 = 3600;

/// Thirty days, in seconds.
const MONTH_SECONDS: u64 = 30 * DAY_SECONDS;

/// A week, in seconds.
const WEEK_SECONDS: u64 = 7 * DAY_SECONDS;

pub(super) fn name_at(stem: &str, time: u64) -> String {
    let stamp = crate::ui::crash::stamp(time);
    let (date, clock) = stamp.split_once(' ').unwrap_or((&stamp, ""));
    format!("{stem} {date} {}.{PROJECT_EXTENSION}", clock.replace(':', ""))
}

/// The versions of a project, the newest first.
pub(crate) fn list(project: &Path) -> Vec<Version> {
    let stem = stem_of(project);
    let Ok(entries) = std::fs::read_dir(folder_for(project)) else { return Vec::new() };
    let mut out: Vec<Version> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = path.file_stem()?.to_string_lossy().to_string();
            if path.extension()? != PROJECT_EXTENSION || !name.starts_with(&stem) {
                return None;
            }
            Some(Version { time: time_in_name(&name)?, size: e.metadata().ok()?.len(), file: path })
        })
        .collect();
    out.sort_by(|a, b| b.time.cmp(&a.time).then(b.file.cmp(&a.file)));
    out
}

/// Which versions to let go, newest first in `versions`: in each span of time only the newest of
/// each slot stays, then the oldest go until they fit in `most_bytes`. The newest always stays.
pub(super) fn to_remove(versions: &[Version], now: u64, most_bytes: u64) -> Vec<usize> {
    let mut seen: Vec<(u8, u64)> = Vec::new();
    let mut keep: Vec<usize> = Vec::new();
    for (i, v) in versions.iter().enumerate() {
        let age = now.saturating_sub(v.time);
        let slot = if age < RECENT_SECONDS {
            (0, i as u64)
        } else if age < DAY_SECONDS {
            (1, v.time / 3600)
        } else if age < MONTH_SECONDS {
            (2, v.time / DAY_SECONDS)
        } else {
            (3, v.time / WEEK_SECONDS)
        };
        if i == 0 || !seen.contains(&slot) {
            seen.push(slot);
            keep.push(i);
        }
    }
    let mut total: u64 = keep.iter().map(|i| versions[*i].size).sum();
    while total > most_bytes && keep.len() > 1 {
        // More than one is kept, checked by the loop.
        let oldest = keep.pop().unwrap();
        total -= versions[oldest].size;
    }
    (0..versions.len()).filter(|i| !keep.contains(i)).collect()
}

/// Keeps the file as it is now, before `new` is saved over it. Nothing is kept for a file that isn't
/// there yet, that isn't changing, or that's the same as the last version kept.
pub(crate) fn keep_before_saving(project: &Path, new: &[u8], now: u64, settings: Settings) -> Result<Option<PathBuf>, String> {
    if !settings.on || project.extension().is_none_or(|e| e != PROJECT_EXTENSION) || !project.exists() {
        return Ok(None);
    }
    let bytes = crate::platform::read(project).map_err(|e| e.to_string())?;
    if bytes == new {
        return Ok(None);
    }
    let versions = list(project);
    if versions.first().and_then(|v| crate::platform::read(&v.file).ok()).is_some_and(|last| last == bytes) {
        return Ok(None);
    }
    let folder = folder_for(project);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let mut time = now;
    // Saved twice within a second: the second goes a second on, so neither is lost.
    while folder.join(name_at(&stem_of(project), time)).exists() {
        time += 1;
    }
    let file = folder.join(name_at(&stem_of(project), time));
    let beside = file.with_extension("saving");
    crate::platform::write(&beside, &bytes).and_then(|()| std::fs::rename(&beside, &file)).map_err(|e| e.to_string())?;
    let versions = list(project);
    for i in to_remove(&versions, now, settings.most_mb * 1024 * 1024) {
        let _ = std::fs::remove_file(&versions[i].file);
    }
    Ok(Some(file))
}

fn stem_of(project: &Path) -> String {
    project.file_stem().map_or_else(|| "project".to_string(), |s| s.to_string_lossy().to_string())
}

/// `2026-11-07 090512` back to seconds, from the end of a version's name.
pub(super) fn time_in_name(name: &str) -> Option<u64> {
    let tail = name.get(name.len().checked_sub(17)?..)?;
    let (date, clock) = tail.split_once(' ')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>());
    let (y, m, day) = (d.next()?.ok()?, d.next()?.ok()?, d.next()?.ok()?);
    if clock.len() != 6 || !(1..=12).contains(&m) || !(1..=31).contains(&day) {
        return None;
    }
    let (h, min, s) = (clock[0..2].parse::<u64>().ok()?, clock[2..4].parse::<u64>().ok()?, clock[4..6].parse::<u64>().ok()?);
    // Days from a date, the other way round from `crash::stamp`.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let year_of_era = y - era * 400;
    let day_of_year = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146097 + day_of_era - 719468;
    Some(u64::try_from(days).ok()? * DAY_SECONDS + h * 3600 + min * 60 + s)
}
