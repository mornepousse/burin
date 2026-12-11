//! Backups, work brought back, crash reports and feedback.

use super::*;

#[test]
fn support_details_say_what_helps_and_nothing_private() {
    let mut h = job_with_square([3.0, 3.0]);
    a_layer_and_a_toolpath(&mut h);
    h.state_mut().work.path = Some("/somewhere/private/wheel.burin".into());
    let text = h.state().support_text();
    for part in ["Burin ", "System:", "3D quality", "Whole preview", "1 toolpaths"] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert!(!text.contains("private") && !text.contains("wheel"), "{text}");
    h.state_mut().help.support_open = true;
    h.run();
    click(&mut h, "Copy These Details");
    assert!(h.state().work.notices.status.contains("Copied"));
}

#[test]
fn after_a_crash_it_says_so_and_a_report_can_be_read_and_sent_on() {
    let dir = scratch_folder("after");
    a_saved_crash(&dir);
    let mut h = harness();
    h.state_mut().files.data_dir = Some(dir.clone());
    h.state_mut().help.crashes.checked = false;
    h.state_mut().help.report.issues_page = Some("https://example.org/issues/new".into());
    // The draft on the project's page, as in a copy built without a mail address.
    h.state_mut().help.report.address = None;
    h.run();
    h.get_by_label("Burin didn't close normally last time. A report is on this computer, and nothing has been sent.");
    click(&mut h, "See the Report...");
    assert!(h.state().help.crashes.open);
    assert_eq!(h.state().help.crashes.unseen, 0);
    h.run();
    assert!(crate::ui::crash::list_in(&dir.join("crashes"))[0].seen, "told once");

    click(&mut h, "Report This...");
    assert!(!h.state().help.crashes.open);
    {
        let form = h.state().help.report.form.as_ref().unwrap();
        assert_eq!(form.title_of_draft(), "[Crash] index out of bounds");
    }
    click(&mut h, "Open a Draft in the Browser");
    let address = h.state().help.report.last_draft.clone().unwrap();
    assert!(address.starts_with("https://example.org/issues/new?title=%5BCrash%5D%20index"), "{address}");
    assert!(address.contains("src%2Fa.rs"), "the report is in it: {address}");
    assert!(h.state().help.report.form.is_some(), "the form stays open");

    // A second start has nothing new to say.
    let mut again = harness();
    again.state_mut().files.data_dir = Some(dir.clone());
    again.state_mut().help.crashes.checked = false;
    again.run();
    assert!(again.query_by_label("See the Report...").is_none());

    // And it can be deleted.
    let mut h = harness();
    h.state_mut().files.data_dir = Some(dir.clone());
    h.state_mut().help.crashes.checked = false;
    h.state_mut().help.crashes.open = true;
    h.run();
    click(&mut h, "Delete");
    assert!(crate::ui::crash::list_in(&dir.join("crashes")).is_empty());
    h.get_by_label("No crash reports.");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn feedback_needs_a_title_and_shows_exactly_what_would_go() {
    let mut h = job_with_square([3.0, 3.0]);
    h.state_mut().help.report.issues_page = Some("https://example.org/issues/new".into());
    // The draft on the project's page, as in a copy built without a mail address.
    h.state_mut().help.report.address = None;
    h.state_mut().work.path = Some("/somewhere/private/wheel.burin".into());
    let ctx = h.ctx.clone();
    h.state_mut().help.report.open_feedback(&ctx, None);
    h.run();
    assert!(h.state().help.report.want_picture.is_some(), "a picture from before the form is asked for");
    click(&mut h, "Open a Draft in the Browser");
    assert!(h.state().help.report.last_draft.is_none(), "not with no title");

    {
        let form = h.state_mut().help.report.form.as_mut().unwrap();
        form.title = "Holes".into();
        form.text = "A hole is missing".into();
    }
    h.run();
    click(&mut h, "An idea");
    click(&mut h, "Open a Draft in the Browser");
    let address = h.state().help.report.last_draft.clone().unwrap();
    assert!(address.contains("title=%5BIdea%5D%20Holes"), "{address}");
    assert!(address.contains("A%20hole%20is%20missing") && address.contains("Details"), "{address}");
    assert!(!address.contains("private") && !address.contains("wheel"), "{address}");
    click(&mut h, "Add the technical details below");
    click(&mut h, "Open a Draft in the Browser");
    assert!(!h.state().help.report.last_draft.clone().unwrap().contains("Details"));

    // With nowhere to send it, the text can still be copied.
    h.state_mut().help.report.issues_page = None;
    h.run();
    assert!(h.query_by_label("Open a Draft in the Browser").is_none());
    h.get_by_label("This copy of Burin doesn't know where to send drafts. Copy the text instead.");
    click(&mut h, "Copy the Text");
    h.get_by_label("Copied.");
}

#[test]
fn unsaved_work_is_copied_and_can_be_brought_back() {
    let dir = scratch_folder("recovery");
    let mut h = job_with_square([3.0, 3.0]);
    h.state_mut().files.data_dir = Some(dir.clone());
    h.state_mut().help.crashes.checked = true;
    h.state_mut().files.unsaved.every = Some(0);
    h.state_mut().work.path = Some("/nowhere/wheel.burin".into());
    h.state_mut().work.dirty = true;
    h.run();
    let found = crate::ui::files::recovery::find(&dir).expect("copied");
    assert_eq!(found.project.as_deref(), Some(std::path::Path::new("/nowhere/wheel.burin")));
    assert!(found.saved_at.starts_with("20"));

    // A new start offers it, and takes it back unsaved under the same name.
    let mut next = harness();
    next.state_mut().files.data_dir = Some(dir.clone());
    next.state_mut().help.crashes.checked = false;
    next.run();
    next.get_by_label("Get It Back");
    assert!(next.query_by_label("See the Report...").is_none());
    click(&mut next, "Get It Back");
    assert_eq!(next.state().work.doc.vectors.len(), 1);
    assert_eq!(next.state().work.path.as_deref(), Some(std::path::Path::new("/nowhere/wheel.burin")));
    assert!(next.state().work.dirty);

    // Saving makes the copy pointless.
    let saved = dir.join("wheel.burin");
    next.state_mut().save_to(saved).unwrap();
    next.run();
    assert!(crate::ui::files::recovery::find(&dir).is_none());

    // Put off, it stays for next time and isn't written over.
    crate::ui::files::recovery::write(&dir, &next.state().work.doc, None).unwrap();
    let before = std::fs::read(dir.join("recovery.burin")).unwrap();
    let mut later = harness();
    later.state_mut().files.data_dir = Some(dir.clone());
    later.state_mut().help.crashes.checked = false;
    later.run();
    later.get_by_label("Delete It");
    later.state_mut().files.unsaved.every = Some(0);
    later.state_mut().files.unsaved.left = true;
    later.state_mut().files.unsaved.found = None;
    later.state_mut().load_sample();
    later.state_mut().work.dirty = true;
    later.run();
    assert_eq!(std::fs::read(dir.join("recovery.burin")).unwrap(), before);

    // Refused, it's gone.
    let mut last = harness();
    last.state_mut().files.data_dir = Some(dir.clone());
    last.state_mut().help.crashes.checked = false;
    last.run();
    click(&mut last, "Delete It");
    assert!(crate::ui::files::recovery::find(&dir).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saving_keeps_the_earlier_version_and_it_can_be_opened_again() {
    let dir = scratch_folder("versions");
    let file = dir.join("wheel.burin");
    let mut h = job_with_square([3.0, 3.0]);
    h.state_mut().save_to(file.clone()).unwrap();
    assert!(crate::ui::files::backups::list(&file).is_empty(), "nothing before the first save");
    let id = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([6.0, 6.0], 1.0))], Prim::Free);
    h.state_mut().save_to(file.clone()).unwrap();
    let versions = crate::ui::files::backups::list(&file);
    assert_eq!(versions.len(), 1);
    assert!(!std::fs::read_to_string(&versions[0].file).unwrap().contains(&format!("\"id\":{id},")), "the version before the circle");

    // From the window: the old one comes back unsaved, under the project's own name.
    h.state_mut().work.dirty = false;
    h.state_mut().files.backups_open = true;
    h.run();
    click(&mut h, "Open This Version");
    assert_eq!(h.state().work.doc.vectors.len(), 1);
    assert!(h.state().work.dirty);
    assert_eq!(h.state().work.path.as_ref(), Some(&file));
    assert!(!h.state().files.backups_open);

    // Saving it keeps the one with the circle, so nothing is lost either way.
    h.state_mut().save_to(file.clone()).unwrap();
    let versions = crate::ui::files::backups::list(&file);
    assert_eq!(versions.len(), 2);
    let texts: Vec<String> = versions.iter().map(|v| std::fs::read_to_string(&v.file).unwrap()).collect();
    assert!(texts.iter().any(|t| t.contains(&format!("\"id\":{id},"))));

    // Unsaved changes aren't thrown away by opening a version.
    h.state_mut().work.dirty = true;
    h.state_mut().files.backups_open = true;
    h.run();
    let shapes = h.state().work.doc.vectors.len();
    h.get_all_by_label("Open This Version").next().unwrap().click();
    h.run();
    assert_eq!(h.state().work.doc.vectors.len(), shapes);
    assert!(h.state().work.notices.message.as_ref().unwrap().contains("first"));

    // Turned off, nothing more is kept.
    h.state_mut().work.notices.message = None;
    h.state_mut().files.backup_settings.on = false;
    h.state_mut().work.doc.vectors.clear();
    h.state_mut().save_to(file.clone()).unwrap();
    assert_eq!(crate::ui::files::backups::list(&file).len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_backups_window_says_what_to_do_without_a_file() {
    let mut h = job_with_square([3.0, 3.0]);
    h.state_mut().files.backups_open = true;
    h.run();
    h.get_by_label("Save the project first: its backups are kept beside its file.");
    h.get_by_label("Keep the earlier version each time a project is saved");
}

/// With an address for reports, the feedback form's button opens a message to it in the mail
/// program, with the title and the text the form shows; a text too long for a mail link is
/// copied and the message asks for it to be pasted.
#[test]
fn feedback_goes_by_mail_when_the_release_has_an_address() {
    let (link, long) = crate::ui::feedback::mail_link("reports@example.org", "Burin: [Problem] Cut stops", "It stopped at 50%.");
    assert!(!long);
    assert!(link.starts_with("mailto:reports@example.org?subject=Burin%3A%20%5BProblem%5D%20Cut%20stops&body=It%20stopped"), "{link}");
    let (_, long) = crate::ui::feedback::mail_link("reports@example.org", "t", &"x".repeat(3000));
    assert!(long, "too long for a mail link");
    let mut h = harness();
    h.state_mut().help.report.address = Some("reports@example.org".into());
    h.state_mut().help.report.issues_page = Some("https://example.org/issues/new".into());
    let ctx = h.ctx.clone();
    h.state_mut().help.report.open_feedback(&ctx, None);
    h.run();
    h.get_all_by_value("").next().unwrap().focus();
    h.run();
    h.get_all_by_value("").next().unwrap().type_text("Cut stops");
    h.run();
    h.get_by_label("Send by Mail").click();
    h.run();
    let sent = h.state().help.report.last_draft.clone().unwrap();
    assert!(sent.starts_with("mailto:reports@example.org?subject=Burin%3A%20%5BProblem%5D%20Cut%20stops"), "{sent}");
    assert!(h.query_by_label("Open a Draft in the Browser").is_none(), "by mail only");
}

/// Send posts the report the form shows to the relay, and says when it has gone; a refusal for
/// too many reports is said in plain words.
#[test]
fn feedback_is_sent_straight_to_the_relay() {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/api/report", server.local_addr().unwrap());
    let heard = std::thread::spawn(move || {
        let (mut conn, _) = server.accept().unwrap();
        conn.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        let mut got = Vec::new();
        let mut buf = [0u8; 4096];
        // Headers, then as much body as they announce.
        loop {
            let n = conn.read(&mut buf).unwrap_or(0);
            got.extend_from_slice(&buf[..n]);
            let text = String::from_utf8_lossy(&got).to_string();
            if let Some(end) = text.find("\r\n\r\n") {
                let length = text
                    .lines()
                    .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                    .unwrap_or(0);
                if got.len() >= end + 4 + length || n == 0 {
                    break;
                }
            }
            if n == 0 {
                break;
            }
        }
        conn.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}",
        )
        .unwrap();
        String::from_utf8_lossy(&got).to_string()
    });
    let mut h = harness();
    h.state_mut().help.report.relay = Some(url);
    h.state_mut().help.report.address = Some("reports@example.org".into());
    let ctx = h.ctx.clone();
    h.state_mut().help.report.open_feedback(&ctx, None);
    h.run();
    h.get_all_by_value("").next().unwrap().focus();
    h.run();
    h.get_all_by_value("").next().unwrap().type_text("Cut stops");
    h.run();
    h.get_by_label("Send").click();
    h.step();
    let request = heard.join().unwrap();
    assert!(request.starts_with("POST /api/report"), "{request}");
    let body = &request[request.find("\r\n\r\n").unwrap() + 4..];
    let sent: serde_json::Value = serde_json::from_str(body).unwrap();
    assert_eq!(sent["kind"], "Problem");
    assert_eq!(sent["title"], "Cut stops");
    assert!(sent["text"].as_str().unwrap().contains("### Details"), "the details shown go too");
    // The answer comes back on another thread.
    for _ in 0..100 {
        h.step();
        if h.state().help.report.form.as_ref().is_some_and(|f| f.sent) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    h.run();
    h.get_by_label("Sent. Thank you!");
    // Mail stays as another way; the browser draft isn't offered.
    h.get_by_label("Send by Mail");
    assert!(h.query_by_label("Open a Draft in the Browser").is_none());
    assert!(crate::ui::feedback::relay_answer(429, true).unwrap_err().contains("last hour"));
    assert!(crate::ui::feedback::relay_answer(0, false).unwrap_err().contains("internet"));
}
