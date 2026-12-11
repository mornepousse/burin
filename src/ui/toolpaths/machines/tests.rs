//! Tests of what a machine says of a job and of a tool.

use super::machine_profile::job_fits;
use super::machine_profile::profile_problems;
use super::machine_profile::tool_fits;
use super::machine_profile::MachineProfile;
use crate::project::{Job, Units};

#[test]
fn a_machine_finds_what_the_job_asks_too_much() {
    let mut m = MachineProfile::new("Small", "GRBL (mm) (*.gcode)");
    m.travel = [300.0, 200.0, 60.0];
    let mut job = Job { units: Units::Mm, ..Job::default() };
    (job.width, job.height, job.thickness) = (400.0, 150.0, 18.0);
    let said = job_fits(&m, &job, 0.0, &[]);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("400") && said[0].contains("X"));
    m.travel[0] = 0.0;
    assert!(job_fits(&m, &job, 0.0, &[]).is_empty(), "0 isn't checked");
    // The material fits in Z, but not with the clearance height above it.
    let said = job_fits(&m, &job, 50.0, &[]);
    assert!(said.len() == 1 && said[0].contains("68"), "{said:?}");
}

#[test]
fn a_tool_and_a_machine_say_what_does_not_fit() {
    let mut m = MachineProfile::new("Small", "GRBL (mm) (*.gcode)");
    let mut tool = crate::cam::toolpath::default_tools().remove(0);
    (tool.metric, tool.feed, tool.rpm) = (true, 2000.0, 18000.0);
    assert!(tool_fits(&m, &tool).is_empty());
    m.max_feed = 1000.0;
    m.spindle = [8000.0, 12000.0];
    let said = tool_fits(&m, &tool);
    assert_eq!(said.len(), 2, "{said:?}");
    // A tool in inches is compared in millimetres: 50 in/min is 1270 mm/min.
    (tool.metric, tool.feed, tool.rpm) = (false, 50.0, 10000.0);
    assert!(tool_fits(&m, &tool)[0].contains("1270"));
    assert!(profile_problems(&m).is_empty());
    (m.spindle, m.max_feed) = ([20000.0, 10000.0], 9000.0);
    assert_eq!(profile_problems(&m).len(), 2);
}
