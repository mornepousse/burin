//! Telling the author something: a fault, an idea, a question, or a crash report. Nothing leaves
//! until the person presses a button, and only the text the form shows. Send posts it to the
//! author's relay on Burin's site (`relay/`), which passes it on by mail; the mail program, or a draft
//! on the project's page in the browser, stay as other ways.

use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::crash::{self, Report};
use crate::ui::dialog;
use crate::ui::model::view3d::SurfaceState;
use crate::ui::support;
use crate::ui::theme;
use egui::RichText;
use std::sync::{Arc, Mutex};

mod crash_windows;
mod sending;
#[cfg(test)]
mod tests;

// Only the tests name this one.
pub(super) use sending::mail_link;
#[cfg(test)]
pub(super) use sending::relay_answer;
use sending::{draft_address, post_report, relay_message};

/// The page for new reports, written in at build time from where the code is kept. A copy built by
/// hand has none, and offers to copy the text instead.
pub(super) const ISSUES_PAGE: Option<&str> = option_env!("BURIN_ISSUES_URL");

/// Where reports go by mail, only when a build is given one (BURIN_REPORT_EMAIL). Releases have
/// none: they send through the relay, with a draft on the project's page as the other way.
const REPORT_ADDRESS: Option<&str> = option_env!("BURIN_REPORT_EMAIL");

/// Where Send posts a report: the relay on Burin's site, which passes it on to the author by mail.
/// A build can name another with BURIN_REPORT_RELAY. Tests and the web version send nothing.
const RELAY: Option<&str> = if cfg!(test) || crate::platform::WEB {
    None
} else {
    match option_env!("BURIN_REPORT_RELAY") {
        Some(url) => Some(url),
        None => Some("https://burin.cc/api/report"),
    }
};

/// Past this a mail link gets cut off by some mail programs, so the text goes by the clipboard.
const LONGEST_MAIL_LINK: usize = 1900;

/// Past this an address gets refused, so the text goes by the clipboard instead.
const LONGEST_ADDRESS: usize = 6000;

/// The longest report sent, in bytes: past this the text is cut short and says so.
const LONGEST_TEXT: usize = 24000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Problem,
    Idea,
    Question,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Problem => tr("A problem"),
            Kind::Idea => tr("An idea"),
            Kind::Question => tr("A question"),
        }
    }
    /// How a draft's title starts. In English, for the list of issues.
    fn tag(self) -> &'static str {
        match self {
            Kind::Problem => "Problem",
            Kind::Idea => "Idea",
            Kind::Question => "Question",
        }
    }
}

/// How sending a report went: nothing yet, or done, or why not.
type SendOutcome = Result<(), String>;

pub(super) struct FeedbackForm {
    kind: Kind,
    pub title: String,
    pub text: String,
    with_details: bool,
    /// The crash report it's about.
    crash: Option<Report>,
    /// The window as it was before this form opened.
    picture: Arc<Mutex<Option<egui::ColorImage>>>,
    said: Option<String>,
    /// A report on its way to the relay: how it went, once it has.
    sending: Option<Arc<Mutex<Option<SendOutcome>>>>,
    pub sent: bool,
}

impl FeedbackForm {
    pub(super) fn title_of_draft(&self) -> String {
        match &self.crash {
            Some(_) => format!("[Crash] {}", self.title.trim()),
            None => format!("[{}] {}", self.kind.tag(), self.title.trim()),
        }
    }

    /// Everything that would go in the draft: all of it shows in the form before anything leaves.
    fn body(&self, details: &str) -> String {
        let mut out = self.text.trim().to_string();
        if let Some(report) = &self.crash {
            out.push_str("\n\n### Crash report\n\n```text\n");
            out.push_str(&report.text().replace("```", "'''"));
            out.push_str("```\n");
        } else if self.with_details {
            out.push_str("\n\n### Details\n\n```text\n");
            out.push_str(&details.replace("```", "'''"));
            out.push_str("```\n");
        }
        if out.len() > LONGEST_TEXT {
            let mut end = LONGEST_TEXT;
            while !out.is_char_boundary(end) {
                end -= 1;
            }
            out.truncate(end);
            out.push_str("\n... (cut short)\n");
        }
        out
    }
}

/// Telling the author something: the form, and where what it makes goes.
pub(super) struct ReportState {
    /// The form for telling the author something, and where drafts go.
    pub form: Option<crate::ui::feedback::FeedbackForm>,
    pub issues_page: Option<String>,
    /// Where reports go by mail (`feedback::REPORT_ADDRESS`).
    pub address: Option<String>,
    /// Where Send posts reports (`feedback::RELAY`).
    pub relay: Option<String>,
    /// The last draft's address, for checking what it would say.
    pub last_draft: Option<String>,
    pub want_picture: Option<std::sync::Arc<std::sync::Mutex<Option<egui::ColorImage>>>>,
}

impl Default for ReportState {
    fn default() -> Self {
        ReportState {
            form: None,
            issues_page: crate::ui::feedback::ISSUES_PAGE.map(str::to_string),
            address: crate::ui::feedback::REPORT_ADDRESS.map(str::to_string),
            relay: crate::ui::feedback::RELAY.map(str::to_string),
            last_draft: None,
            want_picture: None,
        }
    }
}

impl ReportState {
    pub(super) fn open_feedback(&mut self, ctx: &egui::Context, crash: Option<Report>) {
        let picture = Arc::new(Mutex::new(None));
        let title = crash.as_ref().map_or(String::new(), Report::headline);
        let text = if crash.is_some() { tr("What were you doing when it stopped?").to_string() } else { String::new() };
        self.form = Some(FeedbackForm {
            kind: Kind::Problem,
            title,
            text,
            with_details: true,
            crash,
            picture: picture.clone(),
            said: None,
            sending: None,
            sent: false,
        });
        // Taken at once, so the picture shows the work rather than this form.
        self.want_picture = Some(picture);
        ctx.request_repaint();
    }

    /// What is said under the draft about where it goes, and that nothing goes by itself.
    fn sending_note(&self) -> &'static str {
        let by_mail = self.address.clone();
        let relay = self.relay.clone();
        if relay.is_some() {
            tr("Nothing leaves until you press Send. Then exactly the text shown above goes to Burin's author over the internet, and nothing else: your job and its file names are never in it.")
        } else if by_mail.is_some() {
            tr("Burin sends nothing by itself. The message opens in your mail program, addressed to Burin's author, and goes nowhere until you send it. Your job and its file names are never in it.")
        } else {
            tr("Burin sends nothing by itself. The draft opens in your browser and goes nowhere until you submit it. Your job and its file names are never in it.")
        }
    }

    /// The button that sends the report through the relay, and the wait for its answer.
    fn send_button(&mut self, ui: &mut egui::Ui, form: &mut FeedbackForm, body: &str, ready: bool) {
        let on_its_way = form.sending.is_some();
        if let Some(url) = self.relay.clone() {
            let label = if form.sent { tr("Sent") } else { tr("Send") };
            if ui
                .add_enabled(
                    ready && !on_its_way && !form.sent,
                    egui::Button::new(RichText::new(label).strong().color(theme::ON_ACCENT)).fill(theme::ACCENT),
                )
                .clicked()
            {
                crash::note("Send");
                let kind = if form.crash.is_some() { "Crash" } else { form.kind.tag() };
                let message = relay_message(kind, form.title.trim(), body);
                let answer = Arc::new(Mutex::new(None));
                form.sending = Some(answer.clone());
                form.said = None;
                self.last_draft = Some(message.clone());
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    let result = post_report(&url, &message);
                    if let Ok(mut a) = answer.lock() {
                        *a = Some(result);
                    }
                    ctx.request_repaint();
                });
            }
            if on_its_way {
                ui.spinner();
                ui.label(tr("Sending..."));
            }
        }
    }

    /// The button that opens the report as a message in the mail program.
    fn mail_button(&mut self, ui: &mut egui::Ui, form: &mut FeedbackForm, body: &str, ready: bool) {
        if let Some(to) = self.address.clone() {
            let button = if self.relay.is_some() {
                egui::Button::new(tr("Send by Mail"))
            } else {
                egui::Button::new(RichText::new(tr("Send by Mail")).strong().color(theme::ON_ACCENT)).fill(theme::ACCENT)
            };
            if ui.add_enabled(ready, button).clicked() {
                crash::note("Send by Mail");
                let (link, too_long) = mail_link(&to, &format!("Burin: {}", form.title_of_draft()), body);
                if too_long {
                    ui.ctx().copy_text(body.to_string());
                    form.said = Some(
                        tr("The text is too long for a mail link, so it has been copied. Paste it into the message, then send it.")
                            .to_string(),
                    );
                } else {
                    form.said = Some(tr("The message is open in your mail program. Send it when you're happy with it.").to_string());
                }
                self.last_draft = Some(link.clone());
                ui.ctx().open_url(egui::OpenUrl::same_tab(link));
            }
        }
    }

    /// The button that opens the report as a draft on the project's page, when there is no address to mail.
    fn browser_button(&mut self, ui: &mut egui::Ui, form: &mut FeedbackForm, body: &str, ready: bool) {
        if let Some(page) = self.issues_page.clone().filter(|_| self.address.is_none()) {
            if ui.add_enabled(ready, egui::Button::new(tr("Open a Draft in the Browser"))).clicked() {
                crash::note("Open a Draft in the Browser");
                let (address, too_long) = draft_address(&page, &form.title_of_draft(), body);
                if too_long {
                    ui.ctx().copy_text(body.to_string());
                    form.said =
                        Some(tr("The text is too long for the address, so it has been copied. Paste it into the draft.").to_string());
                } else {
                    form.said = Some(tr("The draft is open in your browser. Submit it there when you're happy with it.").to_string());
                }
                self.last_draft = Some(address.clone());
                ui.ctx().open_url(egui::OpenUrl::new_tab(address));
            }
        }
    }
}

impl HelpAndKeys {
    pub(super) fn feedback_window(&mut self, work: &Work, surface: &SurfaceState, ctx: &egui::Context) {
        let Some(mut form) = self.report.form.take() else { return };
        let details = support::support_text(&work.doc, surface);
        let mut open = true;
        dialog::tool_window(ctx, tr("Send Feedback"), "feedback", &mut open).resizable(true).default_width(560.0).show(ctx, |ui| {
            feedback_fields(ui, &mut form);
            let body = form.body(&details);
            draft_preview(ui, &body);
            ui.add_space(4.0);
            ui.label(RichText::new(self.report.sending_note()).size(12.0).color(theme::MUTED()));
            ui.add_space(6.0);
            relay_answered(&mut form);
            ui.horizontal_wrapped(|ui| {
                let ready = !form.title.trim().is_empty();
                self.report.send_button(ui, &mut form, &body, ready);
                self.report.mail_button(ui, &mut form, &body, ready);
                self.report.browser_button(ui, &mut form, &body, ready);
                copy_and_picture_buttons(ui, &mut form, &body);
            });
            if self.report.issues_page.is_none() && self.report.address.is_none() && self.report.relay.is_none() {
                ui.label(
                    RichText::new(tr("This copy of Burin doesn't know where to send drafts. Copy the text instead."))
                        .size(12.0)
                        .color(theme::MUTED()),
                );
            }
            if let Some(said) = &form.said {
                ui.label(RichText::new(said).color(theme::ACCENT));
            }
        });
        if open {
            self.report.form = Some(form);
        }
    }
}

/// What the person fills in: the kind of message, its title and its text.
fn feedback_fields(ui: &mut egui::Ui, form: &mut FeedbackForm) {
    if form.crash.is_none() {
        ui.horizontal(|ui| {
            for kind in [Kind::Problem, Kind::Idea, Kind::Question] {
                ui.radio_value(&mut form.kind, kind, kind.name());
            }
        });
    }
    ui.add_space(4.0);
    ui.label(tr("In a few words"));
    ui.add(egui::TextEdit::singleline(&mut form.title).desired_width(f32::INFINITY));
    ui.add_space(4.0);
    ui.label(tr("Tell us more"));
    ui.add(egui::TextEdit::multiline(&mut form.text).desired_width(f32::INFINITY).desired_rows(5));
    ui.add_space(4.0);
    if form.crash.is_none() {
        ui.checkbox(&mut form.with_details, tr("Add the technical details below"));
    }
}

/// The text of the draft, to read before sending.
fn draft_preview(ui: &mut egui::Ui, body: &str) {
    egui::CollapsingHeader::new(tr("Exactly what would be in the draft")).id_salt("draft-text").show(ui, |ui| {
        egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
            let mut shown = body;
            ui.add(egui::TextEdit::multiline(&mut shown).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
        });
    });
}

/// How a report sent to the relay went.
fn relay_answered(form: &mut FeedbackForm) {
    if let Some(answer) = form.sending.as_ref().and_then(|s| s.lock().ok().and_then(|mut a| a.take())) {
        form.sending = None;
        match answer {
            Ok(()) => {
                form.sent = true;
                form.said = Some(tr("Sent. Thank you!").to_string());
            }
            Err(why) => form.said = Some(why),
        }
    }
}

/// The buttons that copy the text and save a picture of the window.
fn copy_and_picture_buttons(ui: &mut egui::Ui, form: &mut FeedbackForm, body: &str) {
    if ui.button(tr("Copy the Text")).clicked() {
        ui.ctx().copy_text(format!("{}\n\n{body}", form.title_of_draft()));
        form.said = Some(tr("Copied.").to_string());
    }
    let has_picture = form.picture.lock().is_ok_and(|p| p.is_some());
    if ui
        .add_enabled(has_picture, egui::Button::new(tr("Save a Picture of the Window...")))
        .on_hover_text(tr("Pictures can show your work, so none goes in the draft. Add this one yourself if you want to."))
        .clicked()
    {
        if let Some(path) = crate::platform::FileDialog::new().add_filter("PNG", &["png"]).set_file_name("burin.png").save_file() {
            let image = form.picture.lock().ok().and_then(|p| p.clone());
            form.said = image.map(|image| match crate::write_png(&crate::ui::pieces::with_extension(path, "png"), &image) {
                Ok(()) => tr("Saved.").to_string(),
                Err(e) => e,
            });
        }
    }
}
