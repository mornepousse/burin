//! Machine files put together the way the program does when it saves one, by each writer.

use super::*;

/// A job whose toolpaths are what matters, not how they are written: one file, in Burin's own G-code.
pub(crate) const OWN_ONLY: &[&str] = &["own"];

/// The ways a job is written: Burin's own G-code plain and with arcs, five of the post processor
/// files that come with it.
pub(crate) const WRITERS: [&str; 7] = ["own", "own-arcs-other-unit", "linuxcnc", "fanuc-inch", "shopbot-mm", "sinumerik-mm", "planetcnc"];

/// The post processor file a writer stands for, if it is one.
pub(crate) fn post_of(writer: &str) -> Option<&'static PostDef> {
    let name = match writer {
        "linuxcnc" => "LinuxCNC (*.ngc)",
        "fanuc-inch" => "Fanuc / Haas style (inch) (*.nc)",
        "shopbot-mm" => "ShopBot (mm) (*.sbp)",
        "planetcnc" => "PlanetCNC (mm) (*.gcode)",
        "sinumerik-mm" => "Siemens Sinumerik (MM) (*.mpf)",
        _ => return None,
    };
    Some(burin_cam::postp::library::library().iter().find(|d| d.name == name).expect("this post processor comes with Burin"))
}

/// From the job's unit to a file's.
pub(crate) fn scale(job_metric: bool, file_metric: bool) -> f64 {
    match (job_metric, file_metric) {
        (true, false) => 1.0 / 25.4,
        (false, true) => 25.4,
        _ => 1.0,
    }
}

/// A toolpath's way through one machine file: its moves, its true arcs when they were kept, and
/// where it slows down near corners.
pub(crate) struct Route {
    moves: Vec<Move>,
    steps: Option<Vec<Step>>,
    slow: Option<SlowMoves>,
}

/// One job's machine file, put together the way the program does when it saves one.
pub(crate) fn written(job: &Job, made: &[Vec<Move>], exact: &[Option<Vec<Step>>], writer: &str) -> String {
    let z_shift = if job.z_on_bed { job.size.thickness() } else { 0.0 };
    let tolerance = if job.metric { 0.012 } else { 0.0005 };
    let blend = |file_metric: bool| if file_metric { toolpath::BLEND_TOLERANCE_MM } else { toolpath::BLEND_TOLERANCE_MM / 25.4 };
    // Burin's own G-code leaves from the home position and goes back to it; a post processor
    // file says so itself.
    let own = writer.starts_with("own");
    let routes: Vec<Route> = job
        .ops
        .iter()
        .zip(made)
        .enumerate()
        .map(|(k, (op, moves))| {
            let (moves, steps) =
                toolpath::route_in_file(moves, exact[k].as_deref(), job.machine.home(), own && k == 0, own && k + 1 == made.len());
            match job.corner_share {
                Some(share) => {
                    let (moves, slow) = toolpath::slow_corners(&moves, op.tool.dia, share, toolpath::CORNER_REACH);
                    Route { moves, steps, slow: Some(slow) }
                }
                None => Route { moves, steps, slow: None },
            }
        })
        .collect();
    let items: Vec<PostPath> = job
        .ops
        .iter()
        .zip(&routes)
        .map(|(op, route)| PostPath {
            name: &op.name,
            tool: &op.tool,
            moves: &route.moves,
            dwell: op.dwell,
            steps: route.steps.as_deref(),
            notes: &op.notes,
            slow: route.slow.as_ref(),
        })
        .collect();
    if let Some(def) = post_of(writer) {
        let file_metric = def.metric.unwrap_or(job.metric);
        let info = PostJob {
            origin: job.origin,
            z_shift,
            scale: scale(job.metric, file_metric),
            metric: file_metric,
            job_metric: job.metric,
            blend: (writer == "linuxcnc").then(|| blend(file_metric)),
            size: [job.size.width(), job.size.height(), job.size.thickness()],
            home: job.machine.home(),
            safe_z: job.machine.safe_z(),
            file_name: job.name,
            notes: "An invented job (to compare machine files)",
            date: "2026-01-02".into(),
            time: "03:04".into(),
        };
        return postp::render(def, &items, &info, Some(tolerance));
    }
    // Plain in the job's own unit; with arcs and a corner tolerance in the other one.
    let file_metric = job.metric == (writer == "own");
    let arcs = writer != "own";
    toolpath::gcode(
        &items,
        &PostSettings {
            inches: !file_metric,
            job_metric: job.metric,
            origin: job.origin,
            z_shift,
            scale: scale(job.metric, file_metric),
            arcs: arcs.then_some(tolerance),
            blend: arcs.then(|| blend(file_metric)),
            home: job.machine.home(),
            spin_up: toolpath::SPIN_UP_SECONDS,
        },
    )
}

/// Every machine file of every job, by the name it is kept under.
pub(crate) fn machine_files() -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    for job in jobs() {
        let given = |k: usize| job.given.iter().find(|(place, ..)| *place == k);
        let made: Vec<Vec<Move>> = job
            .ops
            .iter()
            .enumerate()
            .map(|(k, op)| {
                if let Some((_, moves, _)) = given(k) {
                    return moves.clone();
                }
                let of_model = op.photo.as_ref().is_some_and(|p| p.from_model);
                let model = job.model.as_ref().filter(|_| op.kind.uses_model() || op.project || of_model);
                generate(op, job.machine, &job.size, model).unwrap_or_else(|why| panic!("{}, {}: not made: {why}", job.name, op.name))
            })
            .collect();
        let exact: Vec<Option<Vec<Step>>> = (0..job.ops.len()).map(|k| given(k).and_then(|(_, _, steps)| steps.clone())).collect();
        for writer in job.writers {
            files.insert(format!("{}.{writer}.txt", job.name), written(&job, &made, &exact, writer));
        }
    }
    files
}

/// Where two texts first differ: the line's number and the line in each, line ends shown.
pub(crate) fn first_difference(expected: &str, got: &str) -> String {
    let (mut a, mut b) = (expected.split_inclusive('\n'), got.split_inclusive('\n'));
    let mut line = 1;
    loop {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) if x == y => line += 1,
            (None, None) => return "no difference".into(),
            (x, y) => {
                let show = |l: Option<&str>| l.map_or("(the file ends)".to_string(), |l| format!("{l:?}"));
                return format!("line {line}\n    expected {}\n    got      {}", show(x), show(y));
            }
        }
    }
}
