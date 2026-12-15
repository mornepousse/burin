//! The 16-bit vector metafile (.wmf): an optional 22-byte header giving the drawing's box and its
//! units in an inch, a header of 18 bytes, then records of a 32-bit size (in 16-bit words), a
//! 16-bit number and 16-bit values, the last given first.

use super::mapping::Mapping;
use super::player::Player;
use super::record::Record;
use super::shapes::ArcEnd;
use super::types::{Object, Played};
use crate::import::LeftOut;
use burin_geometry::geom::P;

/// The first four bytes of the header that gives the drawing's box and units.
const BOXED_KEY: u32 = 0x9AC6_CDD7;
/// That header's size, in bytes.
const BOXED_SIZE: usize = 22;
/// The header every such file has, in bytes.
const HEADER_SIZE: usize = 18;
/// The units in an inch when the file doesn't say: a twentieth of a typographic point.
pub(super) const UNSAID_PER_INCH: f64 = 1440.0;
/// Where a record's values begin, after its size and number.
const VALUES: usize = 6;

/// Whether the bytes are a 16-bit metafile.
pub(super) fn is_one(bytes: &[u8]) -> bool {
    header(bytes).is_some()
}

/// Where the records begin, the drawing's box in its units when the file gives it, and its units
/// in an inch.
fn header(bytes: &[u8]) -> Option<(usize, Option<[P; 2]>, f64)> {
    let whole = Record::new(0, bytes);
    let (start, frame, per_inch) = if whole.u32(0) == Some(BOXED_KEY) {
        let frame = [[whole.i16(6)?, whole.i16(8)?], [whole.i16(10)?, whole.i16(12)?]];
        let per_inch = f64::from(whole.u16(14)?);
        (BOXED_SIZE, Some(frame), if per_inch > 0.0 { per_inch } else { UNSAID_PER_INCH })
    } else {
        (0, None, UNSAID_PER_INCH)
    };
    let kind = whole.u16(start)?;
    ((kind == 1 || kind == 2) && whole.u16(start + 2)? == 9).then_some((start + HEADER_SIZE, frame, per_inch))
}

/// Plays a 16-bit metafile's records. `per_mm` is the job's units in a millimetre, `sag` how far
/// a curve's steps may stray from it in those units.
pub(super) fn read(bytes: &[u8], per_mm: f64, sag: f64) -> Played {
    let Some((mut at, frame, per_inch)) = header(bytes) else { return Played::default() };
    let device_mm = 25.4 / per_inch;
    let mapping = match frame {
        Some(frame) => Mapping::framed(frame, device_mm, per_mm),
        None => Mapping::new(device_mm, per_mm),
    };
    let mut player = Player::new(mapping, sag);
    while let Some(record) = next_record(bytes, &mut at) {
        if record.kind == 0 {
            break;
        }
        play(&mut player, &record);
    }
    let sized = frame.is_some() || player.mapping().fixed_size();
    let (lines, left_out) = player.finish();
    Played { lines, left_out, sized, ..Played::default() }
}

/// The record at `at`, and `at` moved past it; none at the end or when its size can't be.
fn next_record<'a>(bytes: &'a [u8], at: &mut usize) -> Option<Record<'a>> {
    let head = Record::new(0, bytes.get(*at..)?);
    let size = usize::try_from(head.u32(0)?).ok()?.checked_mul(2)?;
    let kind = head.u16(4)?;
    if size < VALUES {
        return None;
    }
    let end = at.checked_add(size)?.min(bytes.len());
    let record = Record::new(u32::from(kind), bytes.get(*at..end)?);
    *at = end;
    Some(record)
}

/// A point given as y, then x.
fn yx(r: &Record, at: usize) -> Option<P> {
    Some([r.i16(at + 2)?, r.i16(at)?])
}

/// A box given as bottom, right, top, left.
fn sides(r: &Record, at: usize) -> Option<[P; 2]> {
    Some([[r.i16(at + 6)?, r.i16(at + 4)?], [r.i16(at + 2)?, r.i16(at)?]])
}

/// Does what one record says.
fn play(player: &mut Player, r: &Record) {
    if play_drawing(player, r).is_none() {
        play_setting(player, r);
    }
}

/// A record that draws, or leaves something out. None when it is another.
fn play_drawing(player: &mut Player, r: &Record) -> Option<()> {
    match r.kind {
        0x0214 => player.move_to(yx(r, VALUES)?),
        0x0213 => player.line_to(yx(r, VALUES)?),
        0x0325 | 0x0324 => {
            let count = usize::from(r.u16(VALUES)?);
            player.polyline(&r.points(VALUES + 2, count, false), r.kind == 0x0324);
        }
        0x0538 => poly_polygon(player, r),
        0x041B => player.rectangle(sides(r, VALUES)?),
        0x0418 => player.ellipse(sides(r, VALUES)?),
        0x061C => player.round_rectangle(sides(r, VALUES + 4)?, yx(r, VALUES)?),
        0x0817 | 0x081A | 0x0830 => {
            let how = match r.kind {
                0x0817 => ArcEnd::Open,
                0x081A => ArcEnd::Pie,
                _ => ArcEnd::Chord,
            };
            player.arc(sides(r, VALUES + 8)?, yx(r, VALUES + 4)?, yx(r, VALUES)?, how);
        }
        0x0521 | 0x0A32 => player.leave_out(LeftOut::Text),
        0x0922 | 0x0B23 | 0x0940 | 0x0B41 | 0x0F43 | 0x0D33 => player.leave_out(LeftOut::Picture),
        _ => return None,
    }
    Some(())
}

/// Polygons of their own: how many, the number of points of each, then all their points.
fn poly_polygon(player: &mut Player, r: &Record) {
    let Some(count) = r.u16(VALUES) else { return };
    let mut at = VALUES + 2 + 2 * usize::from(count);
    for k in 0..usize::from(count) {
        let Some(n) = r.u16(VALUES + 2 + 2 * k) else { return };
        let n = usize::from(n);
        player.polyline(&r.points(at, n, false), true);
        at += 4 * n;
    }
}

/// A record that changes what is in force: the units, the objects, what is saved.
fn play_setting(player: &mut Player, r: &Record) -> Option<()> {
    match r.kind {
        0x0103 => player.mapping().set_mode(u32::from(r.u16(VALUES)?)),
        0x020B => player.mapping().set_window_org(yx(r, VALUES)?),
        0x020C => player.mapping().set_window_ext(yx(r, VALUES)?),
        0x020D => player.mapping().set_viewport_org(yx(r, VALUES)?),
        0x020E => player.mapping().set_viewport_ext(yx(r, VALUES)?),
        0x001E => player.save(),
        0x0127 => player.restore(r.i16(VALUES)? as i64),
        0x02FA => {
            let style = r.u16(VALUES)?;
            player.make(None, Object::Pen((style & 0x0F != 5).then_some(r.u32(VALUES + 6)?)));
        }
        0x02FC => {
            let style = r.u16(VALUES)?;
            player.make(None, Object::Brush((style != 1).then_some(r.u32(VALUES + 2)?)));
        }
        0x02FB | 0x00F7 | 0x01F9 | 0x0142 | 0x06FF => player.make(None, Object::Other),
        0x012D => player.select(u32::from(r.u16(VALUES)?)),
        0x01F0 => player.delete(u32::from(r.u16(VALUES)?)),
        _ => {}
    }
    Some(())
}
