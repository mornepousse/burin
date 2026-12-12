//! A toolpath to work out somewhere else, as bytes: what `generate` is given, and what it gives
//! back. The web version sends them to a worker of its own, so the page goes on answering while a
//! long toolpath is worked out.
//!
//! An order is a header in JSON (the settings, the machine, the material's size), then the 3D
//! model, if any, as plain numbers: a model has a million of them, too many for JSON. A result is
//! the moves as plain numbers, or why there are none, or that the order could not be read there (a
//! setting that is no number has no JSON): then it is worked out where it was asked.

use super::{generate, JobSize, Machine, Move, Op};
use burin_model3d::relief::Grid;
use serde::{Deserialize, Serialize};

/// The first byte of every order and result, so that bytes of another kind are refused.
const MARK: u8 = 0xB7;
/// The second byte of a result whose order could not be read.
const UNREAD: u8 = 2;

/// The settings, the machine and the material's size of an order.
#[derive(Serialize, Deserialize)]
struct Header {
    op: Op,
    machine: Machine,
    size: [f64; 3],
}

/// Bytes read from the front, each read saying when there are not enough.
struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.bytes.len() < n {
            return Err("a work order cut short".to_string());
        }
        let (front, rest) = self.bytes.split_at(n);
        self.bytes = rest;
        Ok(front)
    }

    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn f64(&mut self) -> Result<f64, String> {
        let b = self.take(8)?;
        Ok(f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
    }

    fn f32(&mut self) -> Result<f32, String> {
        let b = self.take(4)?;
        Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
}

/// What `generate` would be given, as bytes.
pub fn order_bytes(op: &Op, machine: Machine, job: &JobSize, model: Option<&Grid>) -> Vec<u8> {
    let header = Header { op: op.clone(), machine, size: [job.width(), job.height(), job.thickness()] };
    let json = serde_json::to_vec(&header).unwrap_or_default();
    let mut out = vec![MARK];
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(&json);
    match model {
        Some(g) => {
            out.push(1);
            out.extend_from_slice(&(g.nx as u32).to_le_bytes());
            out.extend_from_slice(&(g.ny as u32).to_le_bytes());
            out.extend_from_slice(&g.cell.to_le_bytes());
            out.reserve(g.data.len() * 4);
            for v in &g.data {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        None => out.push(0),
    }
    out
}

/// Works out the toolpath an order asks for: the result as bytes (`result_of_bytes` reads them).
pub fn run_order_bytes(order: &[u8]) -> Vec<u8> {
    match read_order(order) {
        Ok((op, machine, job, model)) => result_bytes(&generate(&op, machine, &job, model.as_ref())),
        Err(_) => vec![MARK, UNREAD],
    }
}

/// The moves a result holds, or why there are none; None when the order could not be read where
/// it was sent, or the result itself is damaged: then it is to be worked out here.
pub fn result_of_bytes(bytes: &[u8]) -> Option<Result<Vec<Move>, String>> {
    read_result(bytes).ok()?
}

fn read_result(bytes: &[u8]) -> Result<Option<Result<Vec<Move>, String>>, String> {
    let mut r = Reader { bytes };
    if r.byte()? != MARK {
        return Err("not the result of a work order".to_string());
    }
    match r.byte()? {
        UNREAD => return Ok(None),
        0 => return Ok(Some(Err(String::from_utf8_lossy(r.bytes).into_owned()))),
        _ => {}
    }
    let count = r.u32()? as usize;
    // Each move is 25 bytes: refused at once if fewer are there, rather than read in vain.
    if r.bytes.len() < count.saturating_mul(25) {
        return Err("a work order's result cut short".to_string());
    }
    let mut moves = Vec::with_capacity(count);
    for _ in 0..count {
        let p = [r.f64()?, r.f64()?, r.f64()?];
        let flags = r.byte()?;
        moves.push(Move { p, rapid: flags & 1 != 0, join: flags & 2 != 0 });
    }
    Ok(Some(Ok(moves)))
}

/// The settings, machine, size and model an order holds.
fn read_order(bytes: &[u8]) -> Result<(Op, Machine, JobSize, Option<Grid>), String> {
    let mut r = Reader { bytes };
    if r.byte()? != MARK {
        return Err("not a work order".to_string());
    }
    let len = r.u32()? as usize;
    let header: Header = serde_json::from_slice(r.take(len)?).map_err(|e| e.to_string())?;
    let model = match r.byte()? {
        0 => None,
        _ => {
            let (nx, ny, cell) = (r.u32()? as usize, r.u32()? as usize, r.f64()?);
            let cells = nx.checked_mul(ny).filter(|n| r.bytes.len() >= n.saturating_mul(4)).ok_or("a work order's model cut short")?;
            let data = (0..cells).map(|_| r.f32()).collect::<Result<Vec<f32>, String>>()?;
            Some(Grid { nx, ny, cell, data })
        }
    };
    let [w, h, t] = header.size;
    Ok((header.op, header.machine, JobSize::new(w, h, t), model))
}

/// A result as bytes: the moves, or why there are none.
fn result_bytes(result: &Result<Vec<Move>, String>) -> Vec<u8> {
    let mut out = vec![MARK];
    match result {
        Ok(moves) => {
            out.push(1);
            out.extend_from_slice(&(moves.len() as u32).to_le_bytes());
            out.reserve(moves.len() * 25);
            for m in moves {
                for v in m.p {
                    out.extend_from_slice(&v.to_le_bytes());
                }
                out.push(u8::from(m.rapid) | (u8::from(m.join) << 1));
            }
        }
        Err(why) => {
            out.push(0);
            out.extend_from_slice(why.as_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolpath::{blank_op, default_tools, OpKind};
    use burin_geometry::geom::{circle, rect, Path};

    /// Worked out from its bytes, a toolpath has the very moves worked out here.
    fn same_both_ways(op: &Op, model: Option<&Grid>) {
        let (machine, job) = (Machine::new(5.0, [0.0, 0.0, 20.0], 2.0), JobSize::new(100.0, 80.0, 12.0));
        let here = generate(op, machine, &job, model);
        let there = result_of_bytes(&run_order_bytes(&order_bytes(op, machine, &job, model)));
        assert_eq!(Some(here), there, "{:?}", op.kind);
    }

    #[test]
    fn a_toolpath_worked_out_from_its_order_has_the_same_moves() {
        let tool = default_tools().into_iter().find(|t| t.metric).unwrap_or_else(|| default_tools()[0].clone());
        let square = vec![Path::closed(rect([40.0, 40.0], 30.0, 20.0, 2.0)), Path::closed(circle([40.0, 40.0], 4.0))];
        same_both_ways(&blank_op(OpKind::Pocket, "Pocket".into(), tool.clone(), 3.0, square.clone()), None);
        same_both_ways(&blank_op(OpKind::Profile, "Profile".into(), tool.clone(), 12.0, square), None);
        let mut hill = Grid::new(100.0, 80.0, 20_000, 0.0);
        for (i, v) in hill.data.iter_mut().enumerate() {
            *v = ((i % hill.nx) as f32 * 0.05).sin().max(0.0) * 3.0;
        }
        same_both_ways(&blank_op(OpKind::Finish3D, "Finish".into(), tool, 0.0, Vec::new()), Some(&hill));
    }

    #[test]
    fn a_toolpath_that_cannot_be_made_says_why_from_afar_too() {
        let op = blank_op(OpKind::Pocket, "Pocket".into(), default_tools()[0].clone(), 3.0, Vec::new());
        same_both_ways(&op, None);
    }

    #[test]
    fn a_setting_that_is_no_number_is_left_to_be_worked_out_here() {
        let mut op = blank_op(OpKind::Pocket, "Pocket".into(), default_tools()[0].clone(), 3.0, Vec::new());
        op.tool.dia = f64::NAN;
        let order = order_bytes(&op, Machine::new(5.0, [0.0, 0.0, 20.0], 2.0), &JobSize::new(10.0, 10.0, 1.0), None);
        assert_eq!(result_of_bytes(&run_order_bytes(&order)), None);
    }

    #[test]
    fn damaged_bytes_are_refused_with_a_reason() {
        let op = blank_op(OpKind::Pocket, "Pocket".into(), default_tools()[0].clone(), 3.0, vec![Path::closed(circle([5.0, 5.0], 3.0))]);
        let order = order_bytes(&op, Machine::new(5.0, [0.0, 0.0, 20.0], 2.0), &JobSize::new(10.0, 10.0, 1.0), None);
        for len in [0, 1, 3, 10, order.len() - 1] {
            assert_eq!(result_of_bytes(&run_order_bytes(&order[..len])), None, "cut at {len}");
        }
        assert_eq!(result_of_bytes(&[MARK, 1, 255, 255, 255, 255]), None, "a count with nothing behind it");
        assert_eq!(result_of_bytes(b"other"), None);
    }
}
