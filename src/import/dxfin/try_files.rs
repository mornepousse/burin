//! For trying real files by hand.

/// BURIN_DXF_LIST=<file of paths> cargo test try_dxf -- --ignored --nocapture
#[test]
#[ignore = "reads local files: set BURIN_DXF_LIST=<file listing DXF paths> and run with --ignored"]
fn try_dxf() {
    let Some(list) = std::env::var_os("BURIN_DXF_LIST") else { return };
    for f in std::fs::read_to_string(list).unwrap().lines() {
        let Ok(bytes) = std::fs::read(f) else { continue };
        let text = String::from_utf8_lossy(&bytes);
        let new = super::read(&text, crate::geom::ARC_SAG_MM);
        let old = crate::geom::dxf_read(&text);
        let mut layers: Vec<&str> = new.iter().map(|s| s.layer.as_str()).collect();
        layers.sort();
        layers.dedup();
        let inserts = text.matches("\nINSERT").count();
        eprintln!(
            "{} | old {} new {} layers {:?} inserts {}",
            f.rsplit('/').next().unwrap_or(f),
            old.len(),
            new.len(),
            &layers[..layers.len().min(6)],
            inserts
        );
    }
}
