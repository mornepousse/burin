//! Post processor files (.pp): text files that describe how a machine wants its file written.
//!
//! A file has settings (`UNITS = "MM"`), number formats (`VAR X_POSITION = [X|C| X|1.3]`),
//! and blocks of quoted lines (`begin RAPID_MOVE`) with fields in square brackets.

mod fields;
mod number_format;
mod post_def;
mod post_job;
#[cfg(test)]
mod tests;
mod writer;

pub use post_def::PostDef;
pub use post_job::PostJob;
pub use writer::render;

/// Today's date and time, in universal time.
pub fn now_strings() -> (String, String) {
    let secs = crate::platform::SystemTime::now().duration_since(crate::platform::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days to a calendar date.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (format!("{year:04}-{month:02}-{day:02}"), format!("{:02}:{:02}", rest / 3600, rest / 60 % 60))
}
