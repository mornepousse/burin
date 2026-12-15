//! What everything else leans on and leans on nothing: the interface's languages, what differs
//! between a computer and a browser, the sums typed in boxes, how a length shows, the spelling of texts.

// First: its macros (`tf!`, `tn!`) are for all the others.
#[macro_use]
pub mod i18n;
pub mod formula;
pub mod lengths;
pub mod platform;
pub mod sets;
pub mod spelling;
