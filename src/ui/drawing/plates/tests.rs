//! Tests of the plates.

use super::*;
use crate::formula::Separator;

#[test]
fn counters_and_rows_read_as_asked() {
    assert_eq!(counted(1.0, 1.0, 3, 0, 0), "001");
    assert_eq!(counted(1.0, 1.0, 3, 0, 41), "042");
    assert_eq!(counted(0.5, 0.25, 1, 2, 2), "1.00");
    let mut f = PlatesForm {
        margins: [0.0; 4],
        equal_margins: true,
        gaps: [0.0; 2],
        across: 1,
        down: 1,
        auto_count: true,
        data: "Name;Room\nAnna;12\nBob;7\n".into(),
        separator: Separator::Semicolon,
        titles: true,
        texts: Vec::new(),
        chosen_text: 0,
        same_size: true,
        problem: None,
    };
    let (names, rows) = f.rows();
    assert_eq!(names, ["Name", "Room"]);
    assert_eq!(rows, [vec!["Anna".to_string(), "12".to_string()], vec!["Bob".to_string(), "7".to_string()]]);
    f.titles = false;
    assert_eq!(f.rows().1.len(), 3);
}

#[test]
fn plates_fill_the_sheet_from_the_top_left_within_the_margins() {
    let f = PlatesForm {
        margins: [10.0, 10.0, 10.0, 10.0],
        equal_margins: true,
        gaps: [5.0, 5.0],
        across: 1,
        down: 1,
        auto_count: true,
        data: String::new(),
        separator: Separator::Comma,
        titles: false,
        texts: Vec::new(),
        chosen_text: 0,
        same_size: true,
        problem: None,
    };
    let (across, down, spots) = layout([400.0, 400.0], [114.0, 98.0], &f, 13);
    assert_eq!((across, down), (3, 3), "as many as fit");
    assert_eq!(spots[0], ([10.0, 400.0 - 10.0 - 98.0], 0));
    assert_eq!(spots[1].0, [10.0 + 119.0, 292.0]);
    assert_eq!(spots[3].0, [10.0, 292.0 - 103.0]);
    assert_eq!(spots[9].1, 1, "the tenth on the next sheet");
}
