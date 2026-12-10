//! `Report`: one report of what went wrong, as kept and as read.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// What every crash report says it is, so that whoever reads it knows how it is laid out.
#[cfg(not(target_arch = "wasm32"))]
pub(super) const REPORT_FORMAT: &str = "burin-crash/1";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(in crate::ui) struct Report {
    pub format: String,
    /// `panic`, `unclean_exit` or `no_window`.
    pub kind: String,
    pub message: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub thread: String,
    #[serde(default)]
    pub backtrace: Vec<String>,
    pub version: String,
    pub system: String,
    #[serde(default)]
    pub graphics: String,
    /// The last thing the program had got to, from its log.
    #[serde(default)]
    pub last_step: String,
    #[serde(default)]
    pub seconds_running: u64,
    #[serde(default)]
    pub recent_actions: Vec<String>,
    /// How big the job was. Never what's in it.
    #[serde(default)]
    pub job: String,
    pub signature: String,
    pub count: u32,
    pub first_seen: String,
    pub last_seen: String,
    /// Has the person been told about it?
    #[serde(default)]
    pub seen: bool,
    /// The file it's kept in.
    #[serde(skip)]
    pub file: PathBuf,
}

impl Report {
    /// What it was in a few words, for a list or a title.
    pub(in crate::ui) fn headline(&self) -> String {
        let first = self.message.lines().next().unwrap_or("");
        let short: String = first.chars().take(90).collect();
        if short.chars().count() < first.chars().count() {
            format!("{short}...")
        } else {
            short
        }
    }

    /// The report as text a person can read and check.
    pub(in crate::ui) fn text(&self) -> String {
        let mut out = format!("{}\nKind: {}\nVersion: {}\nSystem: {}\n", self.message, self.kind, self.version, self.system);
        for (label, value) in [
            ("Where", &self.location),
            ("Thread", &self.thread),
            ("Graphics", &self.graphics),
            ("Last step", &self.last_step),
            ("Job", &self.job),
        ] {
            if !value.is_empty() {
                out.push_str(&format!("{label}: {value}\n"));
            }
        }
        out.push_str(&format!(
            "Running for: {} s\nTimes seen: {} (first {}, last {})\n",
            self.seconds_running, self.count, self.first_seen, self.last_seen
        ));
        if !self.recent_actions.is_empty() {
            out.push_str("\nLast actions:\n");
            for a in &self.recent_actions {
                out.push_str(&format!("  {a}\n"));
            }
        }
        if !self.backtrace.is_empty() {
            out.push_str("\nBacktrace:\n");
            for f in &self.backtrace {
                out.push_str(&format!("  {f}\n"));
            }
        }
        out
    }
}
