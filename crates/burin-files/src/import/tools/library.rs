//! JSON tool libraries: a list of tools, or an object holding one ("data", "tools"), each tool an
//! object whose keys may be grouped (its shape in one object, its rates in a list of presets).

use super::fields::{field_of, normalized};
use super::row::Row;
use serde_json::{Map, Value};
use std::collections::VecDeque;

/// Keys whose objects describe something else than the cutter: what holds it.
const NOT_THE_CUTTER: [&str; 3] = ["holder", "shaft", "porte outil"];

/// The tools of a library, a row each.
pub(super) fn rows(library: &Value) -> Vec<Row> {
    tool_list(library).iter().filter_map(Value::as_object).map(row_of).collect()
}

/// The list of tools: the library itself, the list under "data" or "tools", or else the first list
/// of objects it holds; one tool on its own is a list of one.
fn tool_list(library: &Value) -> Vec<Value> {
    match library {
        Value::Array(list) => list.clone(),
        Value::Object(map) => {
            for key in ["data", "tools", "outils"] {
                if let Some(Value::Array(list)) = map.get(key) {
                    return list.clone();
                }
            }
            if let Some(list) = map.values().find_map(|v| v.as_array().filter(|l| l.iter().any(Value::is_object))) {
                return list.clone();
            }
            vec![library.clone()]
        }
        _ => Vec::new(),
    }
}

/// One tool's values, its own keys first, then those of the objects inside it, the first of a list.
fn row_of(tool: &Map<String, Value>) -> Row {
    let mut row = Row::new(None);
    let mut waiting: VecDeque<&Map<String, Value>> = VecDeque::from([tool]);
    while let Some(map) = waiting.pop_front() {
        for (key, value) in map {
            match value {
                Value::Object(inner) if !NOT_THE_CUTTER.contains(&normalized(key).as_str()) => waiting.push_back(inner),
                Value::Array(list) => {
                    if let Some(Value::Object(first)) = list.first() {
                        waiting.push_back(first);
                    }
                }
                Value::String(s) => set(&mut row, key, s),
                Value::Number(n) => set(&mut row, key, &n.to_string()),
                _ => {}
            }
        }
    }
    row
}

fn set(row: &mut Row, key: &str, value: &str) {
    if let Some(field) = field_of(key) {
        row.set(field, value);
    }
}
