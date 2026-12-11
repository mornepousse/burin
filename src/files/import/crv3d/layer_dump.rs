//! A probe for looking at a job's layers.

/// For looking at a job's layers: BURIN_LAYER_DUMP=<file> cargo test layer_dump -- --nocapture --ignored
#[test]
#[ignore = "probe: set BURIN_LAYER_DUMP=<job file> and run with --ignored"]
fn layer_dump() {
    let Ok(f) = std::env::var("BURIN_LAYER_DUMP") else { return };
    let p = super::read(&std::fs::read(f).unwrap()).unwrap();
    for (k, l) in p.layers.iter().enumerate() {
        let paths: Vec<crate::geometry::geom::Path> = p.shapes.iter().filter(|(i, _)| *i == k).map(|(_, s)| s.clone()).collect();
        let texts = p.shapes.iter().zip(&p.marks).filter(|((i, _), m)| *i == k && p.texts.contains(m)).count();
        println!("layer {k} '{}' shapes {} text letters {} box {:?}", l.name, paths.len(), texts, crate::geometry::geom::bbox(&paths));
    }
}
