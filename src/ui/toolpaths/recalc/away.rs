//! Toolpaths worked out away from the page, by the worker the web version's page starts, so the page
//! goes on answering however long one takes. Each order carries a number, which its result brings
//! back: a result for an order given up (the work was stopped) is not taken for another's.
//!
//! On a computer there is no worker: toolpaths are worked out on threads instead (`side_by_side`).

use std::sync::atomic::{AtomicU32, Ordering};

/// The number of the last order sent.
static LAST_SENT: AtomicU32 = AtomicU32::new(0);

/// An order with the worker, and the toolpath it is for. Let go before its result is taken (the
/// work was stopped), it gives the order up.
pub(super) struct Sent {
    number: u32,
    task: Option<super::Task>,
}

impl Sent {
    /// The toolpath and its result, once the worker has given it back.
    pub(super) fn back(&mut self) -> Option<(super::Task, Vec<u8>)> {
        let result = take(self.number)?;
        Some((self.task.take()?, result))
    }
}

impl Drop for Sent {
    fn drop(&mut self) {
        if self.task.is_some() {
            give_up();
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod page {
    use wasm_bindgen::prelude::wasm_bindgen;
    use wasm_bindgen::JsValue;

    // Set by the page (release/web/index.html) once its worker is started.
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(catch, js_namespace = window, js_name = burinWorkSend)]
        pub(super) fn work_send(order: &[u8]) -> Result<bool, JsValue>;
        #[wasm_bindgen(catch, js_namespace = window, js_name = burinWorkTake)]
        pub(super) fn work_take() -> Result<Option<Vec<u8>>, JsValue>;
        #[wasm_bindgen(catch, js_namespace = window, js_name = burinWorkRestart)]
        pub(super) fn work_restart() -> Result<(), JsValue>;
    }
}

/// Hands the order for `task` to the worker; gives the task back when there is no worker to take it.
pub(super) fn send(order: &[u8], task: super::Task) -> Result<Sent, Box<super::Task>> {
    let number = LAST_SENT.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
    let mut numbered = number.to_le_bytes().to_vec();
    numbered.extend_from_slice(order);
    if handed(&numbered) {
        Ok(Sent { number, task: Some(task) })
    } else {
        Err(Box::new(task))
    }
}

/// The result of order `number`, once it is back. Results of orders given up are let go. An
/// empty answer is the worker saying it failed: an empty result, which no one can read, so the
/// toolpath is worked out here.
fn take(number: u32) -> Option<Vec<u8>> {
    while let Some(back) = returned() {
        if back.is_empty() {
            return Some(Vec::new());
        }
        if back.len() >= 4 && back[..4] == number.to_le_bytes() {
            return Some(back[4..].to_vec());
        }
    }
    None
}

/// Gives up the order under way: the worker is put down and a fresh one started, so what comes
/// next needn't wait for an order no one wants.
fn give_up() {
    #[cfg(target_arch = "wasm32")]
    let _ = page::work_restart();
}

/// What the worker runs: an order with its number in front, the result with the same number in front.
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn run_numbered(order: &[u8]) -> Vec<u8> {
    let (number, order) = order.split_at(order.len().min(4));
    let mut out = number.to_vec();
    out.extend_from_slice(&crate::cam::toolpath::run_order_bytes(order));
    out
}

#[cfg(target_arch = "wasm32")]
fn handed(order: &[u8]) -> bool {
    page::work_send(order).unwrap_or(false)
}

#[cfg(target_arch = "wasm32")]
fn returned() -> Option<Vec<u8>> {
    page::work_take().ok().flatten()
}

#[cfg(not(target_arch = "wasm32"))]
fn handed(_order: &[u8]) -> bool {
    false
}

#[cfg(not(target_arch = "wasm32"))]
fn returned() -> Option<Vec<u8>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cam::toolpath::{blank_op, default_tools, order_bytes, result_of_bytes, JobSize, Machine, OpKind};
    use crate::geom::{circle, Path};

    #[test]
    fn a_numbered_order_comes_back_with_its_number_and_its_moves() {
        let op = blank_op(OpKind::Profile, "Ring".into(), default_tools()[0].clone(), 0.1, vec![Path::closed(circle([2.0, 2.0], 1.0))]);
        let order = order_bytes(&op, Machine::new(0.2, [0.0, 0.0, 1.0], 0.1), &JobSize::new(4.0, 4.0, 0.5), None);
        let mut numbered = 7u32.to_le_bytes().to_vec();
        numbered.extend_from_slice(&order);
        let back = run_numbered(&numbered);
        assert_eq!(back[..4], 7u32.to_le_bytes());
        assert!(result_of_bytes(&back[4..]).is_some_and(|r| r.is_ok_and(|m| !m.is_empty())));
    }

    #[test]
    fn on_a_computer_nothing_is_sent_away() {
        let task = (3, blank_op(OpKind::Profile, "Ring".into(), default_tools()[0].clone(), 0.1, Vec::new()));
        assert!(send(b"anything", task).is_err_and(|t| t.0 == 3), "the toolpath comes back, to be worked out here");
        assert_eq!(take(1), None);
    }
}
