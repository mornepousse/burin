//! For trying real files by hand.

/// For trying real files: BURIN_PRINTED=<file> cargo test try_printed -- --ignored --nocapture
#[test]
#[ignore = "reads local files: set BURIN_PRINTED=<PDF file> and run with --ignored"]
fn try_printed() {
    let Some(f) = std::env::var_os("BURIN_PRINTED") else { return };
    let t = std::time::Instant::now();
    match super::read(&std::fs::read(&f).unwrap(), 25.4) {
        Ok(d) => {
            let all: Vec<crate::geometry::geom::Path> = d.objects.iter().flatten().cloned().collect();
            eprintln!(
                "shapes {} outlines {} closed {} box {:?} left out {:?} in {:?}",
                d.objects.len(),
                all.len(),
                all.iter().filter(|p| p.closed).count(),
                crate::geometry::geom::bbox(&all),
                d.left_out,
                t.elapsed()
            );
        }
        Err(e) => eprintln!("error {e}"),
    }
}
