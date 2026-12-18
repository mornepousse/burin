//! The small types the writer keeps: what it last wrote, and the arc in hand.

/// What the last line written was, as far as the choice of the next block goes.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Wrote {
    Header,
    ToolChange,
    Segment,
    Rapid,
    Feed,
    Plunge,
    Retract,
    Clockwise,
    CounterClockwise,
}

/// The numbers of an arc being written: its centre, how far that is from where it starts, its radius.
#[derive(Clone, Copy)]
pub(super) struct ArcFields {
    pub(super) centre: [f64; 2],
    pub(super) from_start: [f64; 2],
    pub(super) radius: f64,
}
