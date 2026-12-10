//! The boxes to fill in for each kind of content.

use super::contents_form::Filled;
use super::{ContentKind, ContentsForm};
use crate::codes::contents::WifiSecurity;
use crate::i18n::tr;
use crate::ui::{number, pills};
use egui::{RichText, TextEdit, Ui};

pub(super) fn contents_fields(ui: &mut Ui, form: &mut ContentsForm) {
    let kind = form.kind();
    let f = &mut form.filled;
    match kind {
        ContentKind::Text => {}
        ContentKind::Web => text_box(ui, tr("Address"), &mut f.web, "www.example.org"),
        ContentKind::Wifi => wifi_fields(ui, f),
        ContentKind::Contact => contact_fields(ui, f),
        ContentKind::Phone => text_box(ui, tr("Number"), &mut f.phone, "+33 6 12 34 56 78"),
        ContentKind::Message => {
            text_box(ui, tr("Number"), &mut f.phone, "+33 6 12 34 56 78");
            long_box(ui, tr("Message"), &mut f.message);
        }
        ContentKind::Email => {
            text_box(ui, tr("E-mail"), &mut f.email, "name@example.org");
            text_box(ui, tr("Subject"), &mut f.subject, "");
            long_box(ui, tr("Message"), &mut f.message);
        }
        ContentKind::Place => place_fields(ui, f),
        ContentKind::Event => event_fields(ui, f),
        ContentKind::Payment => payment_fields(ui, f),
    }
}

/// A name over its box.
fn text_box(ui: &mut Ui, name: &str, text: &mut String, hint: &str) {
    let label = ui.label(RichText::new(name).size(12.0));
    ui.add(TextEdit::singleline(text).hint_text(hint).desired_width(f32::INFINITY)).labelled_by(label.id);
}

fn long_box(ui: &mut Ui, name: &str, text: &mut String) {
    let label = ui.label(RichText::new(name).size(12.0));
    ui.add(TextEdit::multiline(text).desired_rows(2).desired_width(f32::INFINITY)).labelled_by(label.id);
}

/// Two short boxes side by side.
fn two_boxes(ui: &mut Ui, left: (&str, &mut String, &str), right: (&str, &mut String, &str)) {
    ui.columns(2, |columns| {
        for (ui, (name, text, hint)) in columns.iter_mut().zip([left, right]) {
            text_box(ui, name, text, hint);
        }
    });
}

fn wifi_fields(ui: &mut Ui, f: &mut Filled) {
    text_box(ui, tr("Name of the network"), &mut f.wifi.name, "");
    let kinds = [WifiSecurity::Wpa, WifiSecurity::Wep, WifiSecurity::Open];
    let now = kinds.iter().position(|k| *k == f.wifi.security).unwrap_or(0);
    if let Some(k) = pills(ui, &["WPA", "WEP", tr("No password")], now) {
        f.wifi.security = kinds[k];
    }
    if f.wifi.security != WifiSecurity::Open {
        text_box(ui, tr("Password"), &mut f.wifi.password, "");
    }
    ui.checkbox(&mut f.wifi.hidden, tr("The network doesn't show its name"));
}

fn contact_fields(ui: &mut Ui, f: &mut Filled) {
    let c = &mut f.contact;
    two_boxes(ui, (tr("First name"), &mut c.first_name, ""), (tr("Last name"), &mut c.last_name, ""));
    if !f.short {
        two_boxes(ui, (tr("Company"), &mut c.company, ""), (tr("Job title"), &mut c.job, ""));
    }
    text_box(ui, tr("Phone"), &mut c.phone, "+33 6 12 34 56 78");
    text_box(ui, tr("E-mail"), &mut c.email, "name@example.org");
    text_box(ui, tr("Web address"), &mut c.web, "www.example.org");
    text_box(ui, tr("Street"), &mut c.street, "");
    two_boxes(ui, (tr("Postcode"), &mut c.postcode, ""), (tr("Town"), &mut c.city, ""));
    two_boxes(ui, (tr("Country"), &mut c.country, ""), (tr("Note"), &mut c.note, ""));
    ui.checkbox(&mut f.short, tr("Shorter, for a smaller code")).on_hover_text(tr("Leaves out the company and the job title."));
}

fn place_fields(ui: &mut Ui, f: &mut Filled) {
    for (name, value) in [(tr("Latitude"), &mut f.latitude), (tr("Longitude"), &mut f.longitude)] {
        ui.horizontal(|ui| {
            ui.label(name);
            number(ui, value, 90.0);
        });
    }
    super::note(ui, tr("In degrees, as a map on a phone or a computer gives them."), crate::ui::theme::MUTED());
}

fn event_fields(ui: &mut Ui, f: &mut Filled) {
    let e = &mut f.event;
    text_box(ui, tr("Name"), &mut e.name, "");
    let [day, time] = &mut e.start;
    two_boxes(ui, (tr("First day"), day, "24/12/2026"), (tr("Starts at"), time, "18:30"));
    let [day, time] = &mut e.end;
    two_boxes(ui, (tr("Last day"), day, "24/12/2026"), (tr("Ends at"), time, "20:00"));
    super::note(ui, tr("Without times, whole days."), crate::ui::theme::MUTED());
    text_box(ui, tr("Place"), &mut e.place, "");
    text_box(ui, tr("Note"), &mut e.note, "");
}

fn payment_fields(ui: &mut Ui, f: &mut Filled) {
    let p = &mut f.payment;
    text_box(ui, tr("Paid to"), &mut p.name, "");
    text_box(ui, tr("Account (IBAN)"), &mut p.iban, "");
    ui.horizontal(|ui| {
        ui.label(tr("Amount"));
        number(ui, &mut p.euros, 70.0);
        ui.label("€");
    });
    text_box(ui, tr("Message"), &mut p.message, "");
}
