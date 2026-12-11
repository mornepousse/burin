//! The machined parts sent to SolidCraft: the script, the design built in the background, and its opening.

use crate::i18n::tr;
use crate::ui::app::*;

impl App {
    /// The machined parts as a SolidCraft script, in millimetres.
    pub(in crate::ui) fn solidcraft_script(&self) -> Option<serde_json::Value> {
        let scale = if self.work.doc.job.units == crate::project::Units::Mm { 1.0 } else { 25.4 };
        let parts: Vec<crate::ui::solidcraft::Part> = self
            .named_parts("parts")
            .into_iter()
            .map(|(_, name, outline, removals)| crate::ui::solidcraft::Part { name, outline, removals })
            .collect();
        (!parts.is_empty()).then(|| crate::ui::solidcraft::script(&parts, self.work.doc.job.thickness, scale))
    }

    /// Asks where, then writes the parts there as a SolidCraft design and opens it in SolidCraft.
    /// SolidCraft builds the design in the background; without its command line on this computer,
    /// the script is kept instead, for SolidCraft to replay. Burin's own.
    pub(in crate::ui) fn open_in_solidcraft(&mut self) {
        // Tests never start another program on the person's screen.
        if cfg!(test) {
            return;
        }
        let Some(script) = self.solidcraft_script() else {
            self.work.notices.message = Some(tr("No part to export: a part is a shape cut right through by a profile.").into());
            return;
        };
        let stem = self.work.path.as_ref().and_then(|p| p.file_stem()).map_or("parts".to_string(), |s| s.to_string_lossy().to_string());
        if crate::ui::solidcraft::command_line().is_none() {
            let Some(path) = crate::platform::FileDialog::new()
                .add_filter(tr("SolidCraft script"), &["json"])
                .set_file_name(format!("{stem}.json"))
                .save_file()
            else {
                return;
            };
            match crate::platform::write(&path, serde_json::to_vec_pretty(&script).unwrap_or_default()) {
                Ok(()) => self.work.notices.message = Some(tf!("SolidCraft isn't on this computer: the parts were saved as a SolidCraft script, {}. Once SolidCraft is installed, it turns it into a design with: solidcraft-cli run {} --save parts.sc", path.display(), path.display())),
                Err(e) => self.work.notices.message = Some(tf!("Could not write {}: {e}", path.display())),
            }
            return;
        }
        let Some(path) =
            crate::platform::FileDialog::new().add_filter(tr("SolidCraft design"), &["sc"]).set_file_name(format!("{stem}.sc")).save_file()
        else {
            return;
        };
        let path = if path.extension().is_none() { path.with_extension("sc") } else { path };
        let (send, receive) = std::sync::mpsc::channel();
        self.files.solidcraft_job = Some(receive);
        self.work.notices.status = tf!("Building the parts in SolidCraft: {}...", path.display());
        std::thread::spawn(move || {
            let _ = send.send(crate::ui::solidcraft::write_design(&script, &path).map(|()| path));
        });
    }

    /// Once SolidCraft has built the design: opens it there, or says what went wrong.
    pub(in crate::ui) fn poll_solidcraft(&mut self) {
        let Some(job) = &self.files.solidcraft_job else { return };
        let Ok(done) = job.try_recv() else { return };
        self.files.solidcraft_job = None;
        match done {
            Ok(path) => match crate::ui::solidcraft::program() {
                Some(program) => match std::process::Command::new(program)
                    .arg(&path)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                {
                    Ok(_) => self.work.notices.status = tf!("Opened {} in SolidCraft", path.display()),
                    Err(e) => self.work.notices.message = Some(tf!("Could not open {}: {e}", path.display())),
                },
                None => self.work.notices.status = tf!("Wrote {}", path.display()),
            },
            Err(why) => self.work.notices.message = Some(tf!("SolidCraft could not build the parts: {why}")),
        }
    }
}
