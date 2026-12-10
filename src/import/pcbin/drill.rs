//! An Excellon drill file: its holes as circles and its slots, one layer per drill size.

use super::loops::{combine, round, stadium};
use super::{coordinate, stem_of, Board, ROUNDNESS_MM};
use crate::geom::{Path, P};
use i_overlay::core::overlay_rule::OverlayRule;
use std::collections::HashMap;

/// An Excellon drill file: its holes and slots.
pub(super) fn read_drill(name: &str, text: &str, per_mm: f64) -> Board {
    let stem = stem_of(name);
    let tol = ROUNDNESS_MM * per_mm;
    let mut metric = false;
    let mut format: Option<(usize, usize)> = None;
    // Excellon's LZ means the leading zeros are written, so the trailing ones may be left out.
    let mut lead_omitted = true;
    let mut tools: HashMap<u32, f64> = HashMap::new();
    let mut tool = 0u32;
    let mut at: P = [0.0, 0.0];
    let mut routing = false;
    let mut down = false;
    let mut route: Vec<P> = Vec::new();
    let mut holes: Vec<(u32, P)> = Vec::new();
    let mut slots: Vec<(u32, Vec<P>)> = Vec::new();
    let mut unknown_tool = 0usize;
    for raw in text.lines() {
        let line = raw.trim();
        if let Some(comment) = line.strip_prefix(';') {
            if let Some(f) = comment.trim().strip_prefix("FILE_FORMAT=") {
                let mut it = f.split(':').filter_map(|v| v.trim().parse::<usize>().ok());
                if let (Some(a), Some(b)) = (it.next(), it.next()) {
                    format = Some((a, b));
                }
            }
            continue;
        }
        let upper = line.to_ascii_uppercase();
        if upper.starts_with("METRIC") || upper.starts_with("INCH") || upper == "M71" || upper == "M72" {
            metric = upper.starts_with("METRIC") || upper == "M71";
            for part in upper.split(',').skip(1) {
                match part {
                    "LZ" => lead_omitted = false,
                    "TZ" => lead_omitted = true,
                    pattern if pattern.contains('.') && pattern.bytes().all(|b| b == b'0' || b == b'.') => {
                        let (a, b) = pattern.split_once('.').unwrap_or((pattern, ""));
                        format = Some((a.len(), b.len()));
                    }
                    _ => {}
                }
            }
            continue;
        }
        let (digits, decimals) = format.unwrap_or(if metric { (3, 3) } else { (2, 4) });
        let to_mm = if metric { 1.0 } else { 25.4 };
        // Tools: T1C0.8 defines one (in the header or the body); T1 alone picks it.
        if let Some(rest) = upper.strip_prefix('T') {
            let n: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(number) = n.parse::<u32>() {
                if let Some(c) = rest.find('C') {
                    let size: String = rest[c + 1..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
                    if let Ok(d) = size.parse::<f64>() {
                        tools.insert(number, d * to_mm);
                    }
                } else {
                    tool = number;
                }
                continue;
            }
        }
        match upper.as_str() {
            "M15" => {
                down = true;
                route = vec![at];
                continue;
            }
            "M16" | "M17" => {
                if down && route.len() >= 2 {
                    slots.push((tool, std::mem::take(&mut route)));
                }
                down = false;
                continue;
            }
            _ => {}
        }
        if upper.starts_with("G00") {
            routing = true;
        } else if upper.starts_with("G05") || upper.starts_with("G81") {
            routing = false;
        }
        // Coordinates: X..Y.., maybe with G85 and a slot's other end.
        let point = |s: &str, at: P| -> Option<P> {
            let mut p = at;
            let mut found = false;
            for (axis, k) in [('X', 0), ('Y', 1)] {
                if let Some(i) = s.find(axis) {
                    let v: String = s[i + 1..].chars().take_while(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '.')).collect();
                    if let Some(v) = coordinate(&v, digits, decimals, lead_omitted) {
                        p[k] = v * to_mm * per_mm;
                        found = true;
                    }
                }
            }
            found.then_some(p)
        };
        let (first, second) = match upper.find("G85") {
            Some(i) => (&upper[..i], Some(&upper[i + 3..])),
            None => (upper.as_str(), None),
        };
        let Some(p) = point(first, at) else { continue };
        if let Some(end) = second {
            let q = point(end, p).unwrap_or(p);
            slots.push((tool, vec![p, q]));
            at = q;
        } else if routing || upper.starts_with("G01") || upper.starts_with("G00") {
            if down && !upper.starts_with("G00") {
                route.push(p);
            }
            at = p;
        } else {
            holes.push((tool, p));
            at = p;
        }
    }
    let mut sizes: Vec<u32> = holes.iter().map(|h| h.0).chain(slots.iter().map(|s| s.0)).collect();
    sizes.sort();
    sizes.dedup();
    let mut board = Board::default();
    for t in sizes {
        let Some(&d) = tools.get(&t) else {
            unknown_tool += holes.iter().filter(|h| h.0 == t).count() + slots.iter().filter(|s| s.0 == t).count();
            continue;
        };
        let r = d * per_mm / 2.0;
        let layer = format!("{stem} {}", size_name(d, per_mm));
        for (_, c) in holes.iter().filter(|h| h.0 == t) {
            board.objects.push((layer.clone(), vec![Path::closed(round(*c, r, tol))]));
        }
        let slot_layer = tf!("{} slots {}", stem, size_name(d, per_mm));
        for (_, line) in slots.iter().filter(|s| s.0 == t) {
            let loops: Vec<Vec<P>> = line.windows(2).map(|w| stadium(w[0], w[1], 2.0 * r, tol)).collect();
            for l in combine(&[], &loops, OverlayRule::Union) {
                board.objects.push((slot_layer.clone(), vec![Path::closed(l)]));
            }
        }
    }
    if unknown_tool > 0 {
        board.notes.push(tf!("{} holes use a drill size the file doesn't give: they were left out.", unknown_tool));
    }
    board
}

/// The size a layer is named after, in the job's unit.
fn size_name(diameter_mm: f64, per_mm: f64) -> String {
    if (per_mm - 1.0).abs() < crate::geom::SAME {
        format!("Ø{:.2} mm", diameter_mm)
    } else {
        format!("Ø{:.4} in", diameter_mm / 25.4)
    }
}
