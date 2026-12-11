//! Tests of dimensions' handles.

use super::*;

#[test]
fn lines_say_where_the_dimension_is_after_it_is_moved_and_turned() {
    let mark = Mark { decimals: 2, ..Default::default() };
    let span = Span { a: [1.0, 1.0], b: [4.0, 5.0], dir: [1.0, 0.0], off: 6.0, size: 0.5 };
    let mut paths = span.paths(&mark);
    assert_eq!(span.length(), 3.0);
    for p in paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        *p = [10.0 - p[1], p[0] * 1.0 + 2.0];
    }
    let found = Span::of(&paths).expect("still a dimension");
    assert!((found.length() - 3.0).abs() < 1e-9 && (found.off - 6.0).abs() < 1e-9 && (found.size - 0.5).abs() < 1e-9, "{found:?}");
    // Stretched out of square, it's only lines.
    for p in paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        p[0] += p[1] * 0.3;
    }
    assert_eq!(Span::of(&paths), None);
}

#[test]
fn an_end_pulled_past_the_other_keeps_the_line_in_place() {
    let mark = Mark::default();
    let span = Span { a: [0.0, 0.0], b: [4.0, 0.0], dir: [1.0, 0.0], off: 2.0, size: 0.5 };
    let turned = span.between([6.0, 1.0], span.b, &mark).unwrap();
    assert_eq!(turned.length(), 2.0);
    let (p, q) = turned.line();
    assert!((p[1] - 2.0).abs() < 1e-9 && (q[1] - 2.0).abs() < 1e-9, "{p:?} {q:?}");
    assert_eq!(span.between(span.b, span.b, &mark), None);
}
