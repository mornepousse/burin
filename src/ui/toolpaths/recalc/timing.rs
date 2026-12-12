//! A timing of working out every toolpath of a job kept on this computer.

use super::*;

/// How long Recalculate takes on the local job named by BURIN_TIME_JOB (never in the repository).
#[test]
#[ignore = "timing probe: set BURIN_TIME_JOB=<project file> and run with --ignored"]
fn time_recalculate_all_on_a_local_job() {
    let Ok(job) = std::env::var("BURIN_TIME_JOB") else { return };
    let mut a = App::for_tests();
    a.open_path(std::path::PathBuf::from(job)).unwrap();
    for tp in &mut a.work.doc.toolpaths {
        tp.forget_kept_moves();
    }
    a.machining.background_recalc = true;
    let started = Instant::now();
    a.recalculate_all();
    while a.machining.recalc.is_some() {
        a.poll_recalc();
        std::thread::sleep(Duration::from_millis(2));
    }
    let total: usize = a.work.doc.toolpaths.iter().map(|t| t.moves().len()).sum();
    let print = format!("{:?}", a.work.doc.toolpaths.iter().map(|t| t.moves().clone()).collect::<Vec<_>>());
    let sum = print.bytes().fold(0u64, |h, b| h.wrapping_mul(1099511628211).wrapping_add(b as u64));
    eprintln!("TIMING {} toolpaths, {total} moves, {:.2} s, moves {sum:x}", a.work.doc.toolpaths.len(), started.elapsed().as_secs_f64());
}
