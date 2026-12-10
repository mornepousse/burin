//! How a `Prim` is written in a project file. A shape turned or stretched since it was drawn is
//! written as plain lines, with what it was beside: a Burin from before that reads it as the
//! lines it would have been there.

use super::Prim;
use crate::geom::Linear;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Serialize)]
struct Written<'a> {
    prim: &'a Prim,
    #[serde(skip_serializing_if = "Option::is_none")]
    placed: Option<WrittenPlaced<'a>>,
}

#[derive(Serialize)]
struct WrittenPlaced<'a> {
    made: &'a Prim,
    by: Linear,
}

#[derive(Deserialize)]
struct Read {
    prim: Prim,
    #[serde(default)]
    placed: Option<ReadPlaced>,
}

#[derive(Deserialize)]
struct ReadPlaced {
    made: Prim,
    by: Linear,
}

pub(in crate::ui::doc) fn serialize<S: Serializer>(prim: &Prim, to: S) -> Result<S::Ok, S::Error> {
    match prim {
        Prim::Placed { made, by } => Written { prim: &Prim::Free, placed: Some(WrittenPlaced { made, by: *by }) }.serialize(to),
        prim => Written { prim, placed: None }.serialize(to),
    }
}

pub(in crate::ui::doc) fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Prim, D::Error> {
    let read = Read::deserialize(from)?;
    Ok(match read.placed {
        Some(ReadPlaced { made, by }) if read.prim == Prim::Free => made.placed(by),
        _ => read.prim,
    })
}
