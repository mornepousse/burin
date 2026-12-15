//! The 32-bit enhanced metafile (.emf): records of a 32-bit number and size, the first a header
//! giving the drawing's frame in hundredths of a millimetre and the size of the device it was
//! made for, both in millimetres and in device units.

use super::mapping::Mapping;
use super::player::Player;
use super::record::Record;
use super::shapes::ArcEnd;
use super::types::{Object, Played};
use crate::import::LeftOut;

/// The header's mark, at its 40th byte: " EMF".
const MARK: u32 = 0x464D_4520;
/// The mark of a comment holding records of the newer form: "EMF+".
const NEWER_MARK: u32 = 0x2B46_4D45;
/// The newer form's header record, and its flag saying the other records draw the same.
const NEWER_HEADER: u16 = 0x4001;
/// A device unit when the header gives no size of its own: a 96th of an inch, in millimetres.
const UNSAID_DEVICE_MM: f64 = 25.4 / 96.0;

/// Whether the bytes are an enhanced metafile.
pub(super) fn is_one(bytes: &[u8]) -> bool {
    let r = Record::new(0, bytes);
    r.u32(0) == Some(1) && r.u32(40) == Some(MARK)
}

/// A device unit in millimetres: from the device's size in micrometres or millimetres over its
/// size in device units, or else from the frame over the drawing's bounds.
fn device_mm(header: &Record) -> f64 {
    let size = header.u32(4).unwrap_or(0);
    let units = header.point32(72).map_or(0.0, |p| p[0]);
    let micrometres = if size >= 108 { header.point32(100).map_or(0.0, |p| p[0] / 1000.0) } else { 0.0 };
    let millimetres = header.point32(80).map_or(0.0, |p| p[0]);
    let by_frame = header.box32(8).zip(header.box32(24)).map_or(0.0, |(b, f)| (f[1][0] - f[0][0]) / 100.0 / (b[1][0] - b[0][0] + 1.0));
    [micrometres / units, millimetres / units, by_frame].into_iter().find(|k| k.is_finite() && *k > 0.0).unwrap_or(UNSAID_DEVICE_MM)
}

/// Plays an enhanced metafile's records. `per_mm` is the job's units in a millimetre, `sag` how
/// far a curve's steps may stray from it in those units.
pub(super) fn read(bytes: &[u8], per_mm: f64, sag: f64) -> Played {
    let mut player = Player::new(Mapping::new(device_mm(&Record::new(1, bytes)), per_mm), sag);
    let (mut at, mut newer_records, mut newer_only) = (0, 0, true);
    while let Some(r) = next_record(bytes, &mut at) {
        match r.kind {
            14 => break,
            70 if r.u32(12) == Some(NEWER_MARK) => {
                newer_records += 1;
                if r.u16(16) == Some(NEWER_HEADER) && r.u16(18).is_some_and(|flags| flags & 1 != 0) {
                    newer_only = false;
                }
            }
            _ => play(&mut player, &r),
        }
    }
    let (lines, left_out) = player.finish();
    Played { lines, left_out, sized: true, newer_records, newer_only }
}

/// The record at `at`, and `at` moved past it; none at the end or when its size can't be.
fn next_record<'a>(bytes: &'a [u8], at: &mut usize) -> Option<Record<'a>> {
    let head = Record::new(0, bytes.get(*at..)?);
    let (kind, size) = (head.u32(0)?, usize::try_from(head.u32(4)?).ok()?);
    if size < 8 {
        return None;
    }
    let end = at.checked_add(size)?.min(bytes.len());
    let record = Record::new(kind, bytes.get(*at..end)?);
    *at = end;
    Some(record)
}

/// Does what one record says.
fn play(player: &mut Player, r: &Record) {
    if play_lines(player, r).is_none() && play_shapes(player, r).is_none() {
        play_setting(player, r);
    }
}

/// A record of points: lines, polygons and curves, of 32 or 16-bit numbers. None when it is
/// another.
fn play_lines(player: &mut Player, r: &Record) -> Option<()> {
    let (kind, wide) = match r.kind {
        2..=8 => (r.kind, true),
        85..=91 => (r.kind - 83, false),
        _ => return None,
    };
    if kind == 7 || kind == 8 {
        poly_poly(player, r, wide, kind == 8);
        return Some(());
    }
    let count = usize::try_from(r.u32(24)?).ok()?;
    let pts = r.points(28, count, wide);
    match kind {
        2 => player.curves(&pts),
        3 | 4 => player.polyline(&pts, kind == 3),
        5 => player.curves_to(&pts),
        _ => player.lines_to(&pts),
    }
    Some(())
}

/// Lines or polygons of their own: how many, all their points, the number of points of each, then
/// the points.
fn poly_poly(player: &mut Player, r: &Record, wide: bool, polygons: bool) {
    let Some(count) = r.u32(24).and_then(|n| usize::try_from(n).ok()) else { return };
    let Some(mut at) = count.checked_mul(4).and_then(|n| n.checked_add(32)) else { return };
    let size = if wide { 8 } else { 4 };
    for k in 0..count {
        let Some(n) = r.u32(32 + 4 * k).and_then(|n| usize::try_from(n).ok()) else { return };
        player.polyline(&r.points(at, n, wide), polygons);
        let Some(next) = n.checked_mul(size).and_then(|n| n.checked_add(at)) else { return };
        at = next;
    }
}

/// A record that draws a shape, a path or leaves something out. None when it is another.
fn play_shapes(player: &mut Player, r: &Record) -> Option<()> {
    match r.kind {
        27 => player.move_to(r.point32(8)?),
        54 => player.line_to(r.point32(8)?),
        42 => player.ellipse(r.box32(8)?),
        43 => player.rectangle(r.box32(8)?),
        44 => player.round_rectangle(r.box32(8)?, r.point32(24)?),
        45 => player.arc(r.box32(8)?, r.point32(24)?, r.point32(32)?, ArcEnd::Open),
        46 => player.arc(r.box32(8)?, r.point32(24)?, r.point32(32)?, ArcEnd::Chord),
        47 => player.arc(r.box32(8)?, r.point32(24)?, r.point32(32)?, ArcEnd::Pie),
        55 => player.arc_to(r.box32(8)?, r.point32(24)?, r.point32(32)?),
        59 => player.begin_path(),
        60 => player.end_path(),
        61 => player.close_figure(),
        62 | 63 => player.paint_path(true),
        64 => player.paint_path(false),
        67 | 68 => player.drop_path(),
        83 | 84 | 96 | 97 | 108 => player.leave_out(LeftOut::Text),
        76..=81 | 114 | 116 => player.leave_out(LeftOut::Picture),
        41 | 56 | 92 => player.leave_out(LeftOut::Other),
        _ => return None,
    }
    Some(())
}

/// A record that changes what is in force: the units, the transforms, the objects, what is saved.
fn play_setting(player: &mut Player, r: &Record) -> Option<()> {
    match r.kind {
        9 => player.mapping().set_window_ext(r.point32(8)?),
        10 => player.mapping().set_window_org(r.point32(8)?),
        11 => player.mapping().set_viewport_ext(r.point32(8)?),
        12 => player.mapping().set_viewport_org(r.point32(8)?),
        17 => player.mapping().set_mode(r.u32(8)?),
        33 => player.save(),
        34 => player.restore(r.i32(8)? as i64),
        35 => player.mapping().set_world(transform(r)?),
        36 => player.mapping().modify_world(transform(r)?, r.u32(32)?),
        57 => player.set_clockwise(r.u32(8)? == 2),
        37 => player.select(r.u32(8)?),
        40 => player.delete(r.u32(8)?),
        38 => player.make(Some(r.u32(8)?), Object::Pen((r.u32(12)? & 0x0F != 5).then_some(r.u32(24)?))),
        39 => player.make(Some(r.u32(8)?), Object::Brush((r.u32(12)? != 1).then_some(r.u32(16)?))),
        95 => {
            let draws = r.u32(28)? & 0x0F != 5 && r.u32(36)? != 1;
            player.make(Some(r.u32(8)?), Object::Pen(draws.then_some(r.u32(40)?)));
        }
        49 | 82 | 93 | 94 | 99 | 122 => player.make(Some(r.u32(8)?), Object::Other),
        _ => {}
    }
    Some(())
}

/// The six numbers of a transform, from the record's eighth byte, unless one is impossible.
fn transform(r: &Record) -> Option<[f64; 6]> {
    let m = [r.f32(8)?, r.f32(12)?, r.f32(16)?, r.f32(20)?, r.f32(24)?, r.f32(28)?];
    m.iter().all(|v| v.is_finite()).then_some(m)
}
