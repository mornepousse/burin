//! Ways of damaging a file, for the tests that readers survive it (damaged.rs beside this folder, and the
//! program's own readers in src/ui/ui_tests/files/damaged.rs).

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::{Duration, Instant};

/// The same "random" numbers every time, so a failure can be found again.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// A file with some bytes changed, pieces taken out or said twice.
fn battered(file: &[u8], dice: &mut Dice) -> Vec<u8> {
    let mut out = file.to_vec();
    for _ in 0..1 + dice.below(8) {
        if out.is_empty() {
            break;
        }
        let at = dice.below(out.len());
        let run = (1 + dice.below(24)).min(out.len() - at);
        match dice.below(6) {
            0 => out[at] = dice.next() as u8,
            1 => out[at..at + run].fill(0xff),
            2 => out[at..at + run].fill(0),
            3 => {
                out.drain(at..at + run);
            }
            4 => {
                let piece = out[at..at + run].to_vec();
                out.splice(at..at, piece);
            }
            _ => out[at] ^= 1 << dice.below(8),
        }
    }
    out
}

/// A text file with a few of its numbers swapped for ones nobody would draw with.
fn absurd(file: &str, dice: &mut Dice) -> String {
    const ODD: [&str; 14] = [
        "0",
        "-1",
        "1e300",
        "-1e300",
        "1e-300",
        "nan",
        "inf",
        "99999999999999999999",
        "-2147483648",
        "4294967295",
        "65536",
        "",
        ".",
        "1000000",
    ];
    let mut spans = Vec::new();
    let mut start = None;
    for (i, c) in file.char_indices().chain([(file.len(), ' ')]) {
        match (c.is_ascii_digit() || c == '.' || c == '-', start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                spans.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    let mut out = file.to_string();
    if spans.is_empty() {
        return out;
    }
    let mut chosen: Vec<(usize, usize)> = (0..1 + dice.below(3)).map(|_| spans[dice.below(spans.len())]).collect();
    chosen.sort_unstable();
    chosen.dedup();
    for (a, b) in chosen.into_iter().rev() {
        out.replace_range(a..b, ODD[dice.below(ODD.len())]);
    }
    out
}

/// The longest reading one damaged file may work, in processor time.
const MOST_WORK: Duration = Duration::from_secs(5);

/// The longest reading one damaged file may last on the clock, however busy the computer is.
const MOST_WAIT: Duration = Duration::from_secs(120);

/// How long this thread has worked on a processor so far, where the system tells it (Linux).
fn time_worked() -> Option<Duration> {
    let stats = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    Some(Duration::from_nanos(stats.split_whitespace().next()?.parse().ok()?))
}

/// Gives `read` every kind of damaged `file`; `text` when it is one, to change its numbers too.
pub fn survives(what: &str, file: &[u8], text: bool, read: impl Fn(&[u8])) {
    survives_some(1, what, file, text, read);
}

/// The same for a reader that takes its time: `fewer` times fewer tries.
pub fn survives_some(fewer: usize, what: &str, file: &[u8], text: bool, read: impl Fn(&[u8])) {
    let many = std::env::var("BURIN_DAMAGE").ok().and_then(|v| v.parse().ok()).unwrap_or(400) / fewer;
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    let mut failed: Option<String> = None;
    let mut try_one = |kind: &str, bytes: &[u8]| {
        if failed.is_some() {
            return;
        }
        let (began, worked_before) = (Instant::now(), time_worked());
        let outcome = catch_unwind(AssertUnwindSafe(|| read(bytes)));
        let waited = began.elapsed();
        // On a busy computer a read waits its turn far longer than it works: the limit is on the
        // work where that can be told, and the wait only catches a read that never comes back.
        let took = match (worked_before, time_worked()) {
            (Some(before), Some(after)) => after.saturating_sub(before),
            _ => waited,
        };
        if outcome.is_err() || took > MOST_WORK || waited > MOST_WAIT {
            let kept = std::env::temp_dir().join(format!("burin-damaged-{}", what.replace([' ', '/'], "-")));
            let _ = std::fs::write(&kept, bytes);
            let why = if outcome.is_err() { "panics".to_string() } else { format!("takes {took:?}") };
            failed = Some(format!("reading a damaged {what} ({kind}) {why}; the file is kept in {}", kept.display()));
        }
    };
    let step = (file.len() / many).max(1);
    for end in (0..file.len()).step_by(step) {
        try_one("cut short", &file[..end]);
    }
    for _ in 0..many {
        try_one("bytes changed", &battered(file, &mut dice));
    }
    if text {
        let whole = String::from_utf8_lossy(file);
        for _ in 0..many {
            try_one("absurd numbers", absurd(&whole, &mut dice).as_bytes());
        }
    }
    for _ in 0..many / 4 {
        let noise: Vec<u8> = (0..dice.below(600)).map(|_| dice.next() as u8).collect();
        try_one("noise", &noise);
        // Noise after a proper beginning gets further in.
        let mut begun = file[..file.len().min(16 + dice.below(64))].to_vec();
        begun.extend(&noise);
        try_one("noise after its beginning", &begun);
    }
    if let Some(why) = failed {
        panic!("{why}");
    }
}

pub fn as_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}
