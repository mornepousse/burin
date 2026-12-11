//! The short names a PostScript file gives to drawing commands, as `/l {lineto} bind def`.

use std::collections::HashMap;

/// The commands a short name may stand for.
const KNOWN: [&[u8]; 26] = [
    b"moveto",
    b"lineto",
    b"curveto",
    b"rmoveto",
    b"rlineto",
    b"rcurveto",
    b"closepath",
    b"newpath",
    b"stroke",
    b"fill",
    b"eofill",
    b"clip",
    b"eoclip",
    b"gsave",
    b"grestore",
    b"arc",
    b"arcn",
    b"concat",
    b"translate",
    b"scale",
    b"rotate",
    b"rectfill",
    b"rectstroke",
    b"show",
    b"image",
    b"rectclip",
];

/// The short names met so far, and the commands each stands for.
#[derive(Default)]
pub(super) struct ShortNames(HashMap<Vec<u8>, Vec<Vec<u8>>>);

impl ShortNames {
    /// A procedure given a name: kept when it only strings commands together. Its name then
    /// stands for them; a procedure that works things out leaves the name as it was.
    pub(super) fn define(&mut self, name: &[u8], body: &[u8]) {
        let Some(name) = name.strip_prefix(b"/").filter(|n| !n.is_empty()) else { return };
        let mut commands = Vec::new();
        for word in body.split(u8::is_ascii_whitespace).filter(|w| !w.is_empty() && *w != b"bind") {
            if KNOWN.contains(&word) {
                commands.push(word.to_vec());
            } else if let Some(others) = self.0.get(word) {
                commands.extend(others.iter().cloned());
            } else {
                return;
            }
        }
        if !commands.is_empty() && commands.len() < 64 {
            self.0.insert(name.to_vec(), commands);
        }
    }

    /// The commands a word stands for.
    pub(super) fn commands(&self, word: &[u8]) -> Option<Vec<Vec<u8>>> {
        self.0.get(word).cloned()
    }
}
