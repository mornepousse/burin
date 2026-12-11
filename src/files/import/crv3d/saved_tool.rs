//! The tool a saved toolpath was cut with.

use super::bytes::{f64_at, u32_at};

/// The smallest diameter a tool record holds, in millimetres: under it the bytes are a chance match, not a tool.
const SMALLEST_TOOL: f64 = 1e-3;

/// How many kinds of tool there are (0 ball nose ... 10 radiused flat engraving).
const TOOL_KINDS: u8 = 11;

/// How a saved toolpath was cut with.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedTool {
    pub name: String,
    /// The tool's kind as the file writes it, just after the class name: 0 ball nose, 1 end
    /// mill, 3 V-bit (seen in saved jobs; the classes are `mcBallNoseTool`, `mcEndMillTool`,
    /// `mcVBitTool`).
    pub kind: u32,
    /// The radius and the height of the tip, as two floats after the kind: 0 for an end mill, the
    /// radius again for a ball nose, the cone's height for a V-bit, whose angle is
    /// 2 × atan(radius / height).
    pub tip: (f32, f32),
    pub number: u32,
    pub dia: f64,
    pub pass_depth: f64,
    pub stepover: f64,
    /// The stepover V-carve passes clear with, written just after the name.
    pub clear_step: f64,
    pub feed: f64,
    pub plunge: f64,
    pub rpm: u32,
}

/// The tool's record just before a toolpath's moves, the last if there are several.
pub(super) fn read_tool(d: &[u8]) -> Option<SavedTool> {
    let mut found = None;
    let mut i = 0;
    while i + 80 < d.len() {
        // Version 2, the kind (0 ball nose, 1 end mill, 3 V-bit...), the radius and tip height as
        // floats, then the rest. Only end mills were read before: a V-bit's tip height isn't 0.
        let kind = d[i + 4];
        let tip_ok = || {
            let (r, h) =
                // Slices of exactly four bytes, inside `d` as the loop keeps 80 bytes ahead.
                (f32::from_le_bytes(d[i + 8..i + 12].try_into().unwrap()), f32::from_le_bytes(d[i + 12..i + 16].try_into().unwrap()));
            r.is_finite() && h.is_finite() && (0.0..1000.0).contains(&r) && (0.0..1000.0).contains(&h)
        };
        if d[i..i + 4] == [2, 0, 0, 0] && kind < TOOL_KINDS && d[i + 5..i + 8] == [0, 0, 0] && d[i + 17..i + 20] == [0, 0, 0] && tip_ok() {
            let at = i + 21;
            // The byte before the diameter gives the tool's units: 1 millimetres, 0 inches (an
            // inch tool keeps its sizes, rates and tip in inches; the person's flat V-Carve test).
            let k = if d[i + 20] == 0 { crate::base::formula::MM_PER_INCH } else { 1.0 };
            let (dia, pass, step, feed, plunge) =
                (f64_at(d, at)? * k, f64_at(d, at + 8)? * k, f64_at(d, at + 16)? * k, f64_at(d, at + 24)? * k, f64_at(d, at + 32)? * k);
            let number = u32_at(d, at + 40)?;
            let rpm = u32_at(d, at + 44)?;
            let len = u32_at(d, at + 52)? as usize;
            // The same bytes turn up by chance elsewhere, with numbers no tool would have.
            if (SMALLEST_TOOL..1000.0).contains(&dia) && pass >= 0.0 && len < 200 {
                if let Some(raw) = d.get(at + 56..at + 56 + len) {
                    // The file's own text ends in a zero, which must not reach a machine file.
                    let name: String = raw.iter().take_while(|b| **b != 0).map(|b| *b as char).collect();
                    let tip = (
                        // Four bytes, inside `d` as the loop keeps 80 bytes ahead.
                        f32::from_le_bytes(d[i + 8..i + 12].try_into().unwrap()) * k as f32,
                        f32::from_le_bytes(d[i + 12..i + 16].try_into().unwrap()) * k as f32,
                    );
                    // Just after the name, the stepover it clears with between V-carve
                    // passes (every saved tool has one: 0.794 for a 3.175 mm V-bit).
                    let clear_step = f64_at(d, at + 56 + len).filter(|v| v.is_finite() && (0.0..1000.0).contains(v)).unwrap_or(0.0) * k;
                    found = Some(SavedTool {
                        name,
                        kind: kind as u32,
                        tip,
                        number,
                        dia,
                        pass_depth: pass,
                        stepover: step,
                        feed,
                        plunge,
                        rpm,
                        clear_step,
                    });
                    i = at + 56 + len;
                    continue;
                }
            }
        }
        i += 1;
    }
    found
}
