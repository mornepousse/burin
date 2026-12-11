//! Writing a project's own picture in it as base64, and reading it back.

use serde::{Deserialize, Deserializer, Serializer};
use std::sync::Arc;

pub(crate) fn serialize<S: Serializer>(data: &Option<Arc<Vec<u8>>>, s: S) -> Result<S::Ok, S::Error> {
    match data {
        Some(bytes) => s.serialize_str(&crate::files::import::base64::encode(bytes)),
        None => s.serialize_none(),
    }
}

pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Arc<Vec<u8>>>, D::Error> {
    Ok(Option::<String>::deserialize(d)?.and_then(|t| crate::files::import::base64::decode(&t)).map(Arc::new))
}
