//! What a sum can refer to: the document's variables and the job's size, kept for the thread's number boxes.

use serde::{Deserialize, Serialize};
use std::cell::RefCell;

thread_local! {
    /// What the sums typed on this thread can refer to: the document's variables and the job's size.
    static CURRENT_CONTEXT: RefCell<Context> = RefCell::new(Context::default());
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variable {
    pub name: String,
    pub value: f64,
}

/// What a sum can refer to: the document's variables and the job's size.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Context {
    pub variables: Vec<Variable>,
    pub width: f64,
    pub height: f64,
    pub thickness: f64,
    pub metric: bool,
}

/// Set at each frame, so every number box can work out sums with the open document's values.
pub fn set_context(context: Context) {
    CURRENT_CONTEXT.with(|c| *c.borrow_mut() = context);
}

pub fn context() -> Context {
    CURRENT_CONTEXT.with(|c| c.borrow().clone())
}

/// Whether the open document counts in millimetres, without a copy of its variables.
pub fn metric() -> bool {
    CURRENT_CONTEXT.with(|c| c.borrow().metric)
}
