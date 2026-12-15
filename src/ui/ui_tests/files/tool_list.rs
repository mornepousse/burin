//! The tool list: groups, choosing a tool, rates for a material or a machine.

use super::*;

#[test]
fn tools_can_be_kept_in_a_group_of_their_own() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().machining.right_open = true;
    h.run();
    click(&mut h, "Profile toolpath");
    click(&mut h, "Change...");
    click(&mut h, "End Mill (0.5 inch)");
    click(&mut h, "New Group");
    // The name starts as "New Group"; Apply puts the chosen tool in it.
    h.get_all_by_value("New Group").next().unwrap().focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_all_by_value("New Group").next().unwrap().type_text("Roughing");
    h.run();
    click(&mut h, "Apply");
    // An empty group at first, as New Group makes; tools are dragged onto it.
    assert!(h.query_by_label("Roughing").is_some(), "shown as a folder of its own");
    let tools = h.state().machining.tool_list.edit.clone().unwrap();
    assert!(tools.iter().all(|t| t.group.is_empty()), "nothing in it yet");
    let from = h.get_all_by_label("End Mill (0.5 inch)").map(|n| n.rect().center()).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    let to = h.get_all_by_label("Roughing").map(|n| n.rect().center()).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    drag(&mut h, from, to);
    let tools = h.state().machining.tool_list.edit.clone().unwrap();
    assert_eq!(tools.iter().find(|t| t.label() == "End Mill (0.5 inch)").unwrap().group, "Roughing");
    // Dragged onto the group's folder, another tool joins it.
    let from = h.get_all_by_label("End Mill (0.25 inch)").map(|n| n.rect().center()).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    let to = h.get_all_by_label("Roughing").map(|n| n.rect().center()).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    drag(&mut h, from, to);
    let tools = h.state().machining.tool_list.edit.clone().unwrap();
    assert_eq!(tools.iter().find(|t| t.label() == "End Mill (0.25 inch)").unwrap().group, "Roughing", "dragged in");
    // And dragged back onto the units' folder, it leaves.
    let from = h.get_all_by_label("End Mill (0.25 inch)").map(|n| n.rect().center()).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    let to = h.get_by_label("Imperial Tools").rect().center();
    drag(&mut h, from, to);
    let tools = h.state().machining.tool_list.edit.clone().unwrap();
    assert_eq!(tools.iter().find(|t| t.label() == "End Mill (0.25 inch)").unwrap().group, "", "dragged out");
    let tree = h.get_all_by_label("End Mill (0.5 inch)").map(|n| n.rect().center()).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    click_at(&mut h, tree);
    h.run();
    click(&mut h, "Use This Tool");
    assert!(h.state().work.doc.tools.iter().any(|t| t.group == "Roughing"), "kept with the tools");
    assert_eq!(h.state().work.doc.tool_groups, ["Roughing"], "and the group with the project");
    let text = serde_json::to_string(&h.state().work.doc.tools).unwrap();
    assert_eq!(text.matches("\"group\"").count(), 1, "only grouped tools say so");
}

#[test]
fn the_tool_list_chooses_a_tool_for_the_form() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().machining.right_open = true;
    h.run();
    click(&mut h, "Profile toolpath");
    click(&mut h, "Change...");
    assert!(h.state().machining.tool_list.open);
    click(&mut h, "End Mill (0.5 inch)");
    click(&mut h, "Use This Tool");
    assert!(!h.state().machining.tool_list.open);
    match &h.state().machining.right {
        RightMode::Op { op, .. } => assert_eq!(op.tool.label(), "End Mill (0.5 inch)"),
        other => panic!("{other:?}"),
    }
}

/// Groups go inside groups: New Group with a group chosen makes one inside it, New makes a tool
/// in it, and a group dragged onto another goes inside with everything it holds.
#[test]
fn tool_groups_can_hold_groups() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().machining.right_open = true;
    h.state_mut().open_tool_list(None);
    h.state_mut().machining.tool_list.groups_edit = vec!["Roughing".into()];
    h.run();
    click(&mut h, "Roughing");
    assert_eq!(h.state().machining.tool_list.group_picked.as_deref(), Some("Roughing"));
    click(&mut h, "New Group");
    h.get_all_by_value("New Group").next().unwrap().focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_all_by_value("New Group").next().unwrap().type_text("Big");
    h.run();
    click(&mut h, "Apply");
    assert!(
        h.state().machining.tool_list.groups_edit.contains(&"Roughing/Big".to_string()),
        "{:?}",
        h.state().machining.tool_list.groups_edit
    );
    assert!(h.query_by_label("Big").is_some(), "shown inside Roughing");
    click(&mut h, "Big");
    click(&mut h, "New ...");
    let tools = h.state().machining.tool_list.edit.clone().unwrap();
    assert_eq!(tools.last().unwrap().group, "Roughing/Big", "the new tool goes into the chosen group");
}

/// Web addresses in a tool's notes become links.
#[test]
fn web_addresses_in_tool_notes_are_found() {
    let found = crate::ui::toolpaths::tool_list::web_links(
        "Bought at https://example.com/bits/6mm. Data: http://example.org/sheet.pdf, and nothing else www.no.com",
    );
    assert_eq!(found, ["https://example.com/bits/6mm", "http://example.org/sheet.pdf"]);
}

/// The job's material picks a tool's own rates for it when the tool is chosen for a toolpath.
#[test]
fn a_tool_chosen_for_a_toolpath_takes_its_rates_for_the_job_material() {
    let mut h = square_with_profile();
    let mut tool = h.state().work.doc.tools[0].clone();
    tool.feed = 77.0;
    crate::cam::rates::keep_for(&mut tool, crate::cam::rates::Material::Mdf, None);
    tool.feed = 11.0;
    h.state_mut().work.doc.cut_material = Some("mdf".into());
    h.state_mut().edit_toolpath();
    h.state_mut().machining.tool_list.picked = Some((0, tool));
    h.run();
    let crate::ui::app::RightMode::Op { op, .. } = &h.state().machining.right else { panic!("the form") };
    let k = if op.tool.metric == h.state().work.doc.tools[0].metric {
        1.0
    } else if op.tool.metric {
        25.4
    } else {
        1.0 / 25.4
    };
    assert!((op.tool.feed - 77.0 * k).abs() < 1e-9, "{}", op.tool.feed);
}

/// With a CNC machine in use, a tool's rates kept for that machine win over those for any machine;
/// the tool list offers to keep them for it alone.
#[test]
fn a_tool_takes_the_rates_kept_for_the_machine_in_use() {
    let mut h = square_with_profile();
    let mut tool = h.state().work.doc.tools[0].clone();
    tool.feed = 77.0;
    crate::cam::rates::keep_for(&mut tool, crate::cam::rates::Material::Mdf, None);
    tool.feed = 99.0;
    crate::cam::rates::keep_for(&mut tool, crate::cam::rates::Material::Mdf, Some("Big router"));
    tool.feed = 11.0;
    h.state_mut().machining.machine_files.machines.list.push(crate::project::MachineProfile::new("Big router", "G-Code (inch) (*.tap)"));
    h.state_mut().machining.machine_files.machines.chosen = Some(0);
    h.state_mut().work.doc.cut_material = Some("mdf".into());
    h.state_mut().edit_toolpath();
    h.state_mut().machining.tool_list.picked = Some((0, tool));
    h.run();
    let crate::ui::app::RightMode::Op { op, .. } = &h.state().machining.right else { panic!("the form") };
    let k = if op.tool.metric == h.state().work.doc.tools[0].metric {
        1.0
    } else if op.tool.metric {
        25.4
    } else {
        1.0 / 25.4
    };
    assert!((op.tool.feed - 99.0 * k).abs() < 1e-9, "{}", op.tool.feed);
    // The tool list has the choice.
    h.state_mut().machining.right = RightMode::List;
    h.state_mut().open_tool_list(None);
    h.run();
    h.get_by_label("Only on Big router");
}

/// The tool list can show only the tools set for the job's material.
#[test]
fn the_tool_list_keeps_to_the_tools_set_for_the_material() {
    let mut h = square_with_profile();
    h.state_mut().work.doc.cut_material = Some("mdf".into());
    let names: Vec<String> = h.state().work.doc.tools.iter().map(|t| t.name.clone()).collect();
    crate::cam::rates::keep_for(&mut h.state_mut().work.doc.tools[1], crate::cam::rates::Material::Mdf, None);
    h.state_mut().open_tool_list(None);
    h.run();
    assert!(h.query_by_label(&names[2]).is_some(), "every tool at first");
    h.state_mut().machining.tool_list.for_material = true;
    h.run();
    h.run();
    assert!(h.query_by_label(&names[1]).is_some(), "the one set for MDF");
    assert!(h.query_by_label(&names[2]).is_none(), "the others not");
}

/// A table of tools from another program comes into the tool list in the unit chosen under Import,
/// each new cutter a row of its own, and stays with the project after OK.
#[test]
fn a_table_of_tools_comes_into_the_tool_list() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().open_tool_list(None);
    h.run();
    // The table doesn't say its unit: inches, as chosen under the buttons (the tool's own unit is
    // on the right, in its form).
    let left = h.get_all_by_label("inches").map(|n| n.rect().center()).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    click_at(&mut h, left);
    h.run();
    assert!(h.state().machining.tool_list.import_inch);
    let table = "Name;Type;Diameter;Angle;Feed\nFine V;V-bit;0,375;60;70\nQuarter;end mill;0.25;;100\nThreader;thread mill;0.5;;40\n";
    let app = h.state_mut();
    let mut tools = app.machining.tool_list.edit.take().unwrap();
    let before = tools.len();
    app.machining.tool_list.take_in(&mut app.work.notices, &mut tools, table.as_bytes());
    app.machining.tool_list.edit = Some(tools);
    let status = h.state().work.notices.status.clone();
    assert!(status.starts_with("1 tool came in."), "{status}");
    assert!(status.contains("1 already in the list") && status.contains("1 of a kind"), "{status}");
    h.run();
    let list = &h.state().machining.tool_list;
    assert_eq!(list.edit.as_ref().unwrap()[list.index].name, "Fine V", "the first one in is chosen, its form shown");
    click(&mut h, "OK");
    let doc = &h.state().work.doc;
    assert_eq!(doc.tools.len(), before + 1);
    let fine = doc.tools.iter().find(|t| t.name == "Fine V").unwrap();
    assert!(!fine.metric && (fine.dia - 0.375).abs() < 1e-9 && (fine.angle - 60.0).abs() < 1e-9);
}

/// With no job open, the tool database and the post processors can be reached from the start screen.
#[test]
fn the_tool_database_opens_with_no_job() {
    let mut h = harness();
    assert!(h.state().layout.screen == crate::ui::app::Screen::Start);
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Toolpaths").next().unwrap().click();
    h.run();
    h.get_by_label("Install Post Processor...");
    click(&mut h, "Tool Database...");
    assert!(h.state().machining.tool_list.open, "the tool list is open");
}
