//! Tests of the ready-made contents. The texts wanted are those of the Python library segno,
//! where it writes them.

use super::*;
use crate::cam::codes::{CodeKind, CodeOptions, Symbol};

fn wifi(name: &str, password: &str, security: WifiSecurity, hidden: bool) -> Result<String, ContentError> {
    Wifi { name: name.into(), password: password.into(), security, hidden }.text()
}

fn ann() -> Contact {
    Contact {
        first_name: "Ann".into(),
        last_name: "Doe".into(),
        company: "Company, Inc".into(),
        job: "Boss".into(),
        phone: "+33 1 23 45 67 89".into(),
        email: "a@example.org".into(),
        web: "example.org".into(),
        street: "1 rue X".into(),
        postcode: "69001".into(),
        city: "Lyon".into(),
        country: "France".into(),
        note: "one\ntwo; three".into(),
    }
}

#[test]
fn a_web_address_gets_its_start() {
    assert_eq!(web(" example.org/a?b=c ").unwrap(), "https://example.org/a?b=c");
    assert_eq!(web("http://example.org").unwrap(), "http://example.org");
    for wrong in ["", "https://", "an address", "/a", "a\nb"] {
        assert_eq!(web(wrong), Err(ContentError::Address), "{wrong}");
    }
}

#[test]
fn a_network_is_joined() {
    let wpa = WifiSecurity::Wpa;
    assert_eq!(wifi("My;Net", "pa:ss\"\\,w", wpa, false).unwrap(), "WIFI:T:WPA;S:My\\;Net;P:pa\\:ss\\\"\\\\\\,w;;");
    assert_eq!(wifi("Net", "secret12", wpa, true).unwrap(), "WIFI:T:WPA;S:Net;P:secret12;H:true;;");
    assert_eq!(wifi("Net", "abcde", WifiSecurity::Wep, false).unwrap(), "WIFI:T:WEP;S:Net;P:abcde;;");
    assert_eq!(wifi("Net", "ignored", WifiSecurity::Open, false).unwrap(), "WIFI:T:nopass;S:Net;;");
    assert_eq!(wifi("", "secret12", wpa, false), Err(ContentError::Network));
    assert_eq!(wifi("Net", "short", wpa, false), Err(ContentError::Password));
}

#[test]
fn a_person_is_kept() {
    let lines = [
        "BEGIN:VCARD",
        "VERSION:3.0",
        "N:Doe;Ann;;;",
        "FN:Ann Doe",
        "ORG:Company\\, Inc",
        "TITLE:Boss",
        "TEL:+33123456789",
        "EMAIL:a@example.org",
        "URL:https://example.org",
        "ADR:;;1 rue X;Lyon;;69001;France",
        "NOTE:one\\ntwo\\; three",
        "END:VCARD",
        "",
    ];
    assert_eq!(ann().vcard().unwrap(), lines.join("\r\n"));
    assert_eq!(
        ann().mecard().unwrap(),
        "MECARD:N:Doe,Ann;TEL:+33123456789;EMAIL:a@example.org;URL:https\\://example.org;\
         ADR:,,1 rue X,Lyon,,69001,France;MEMO:one two\\; three;;"
    );
    let firm = Contact { company: "Company".into(), ..Default::default() };
    assert_eq!(firm.vcard().unwrap(), "BEGIN:VCARD\r\nVERSION:3.0\r\nN:;;;;\r\nFN:Company\r\nORG:Company\r\nEND:VCARD\r\n");
    assert_eq!(firm.mecard().unwrap(), "MECARD:N:Company;;");
    assert_eq!(Contact::default().vcard(), Err(ContentError::Name));
    assert_eq!(Contact { email: "nobody".into(), ..ann() }.mecard(), Err(ContentError::Email));
}

#[test]
fn a_number_is_called_or_written_to() {
    assert_eq!(phone("+33 (0)1.23.45.67-89").unwrap(), "tel:+33123456789");
    assert_eq!(phone("01 23 45 67 89").unwrap(), "tel:0123456789");
    assert_eq!(text_message("0123456789", "Hello, you").unwrap(), "SMSTO:0123456789:Hello, you");
    for wrong in ["", "+", "1", "a number", "1234567890123456", "++33"] {
        assert_eq!(phone(wrong), Err(ContentError::Phone), "{wrong}");
    }
}

#[test]
fn an_e_mail_is_written() {
    assert_eq!(email("a@example.org", "", "").unwrap(), "mailto:a@example.org");
    let whole = "mailto:a@example.org?subject=H%C3%A9%20%26%20ho&body=One%20two";
    assert_eq!(email("a@example.org", "Hé & ho", "One two").unwrap(), whole);
    assert_eq!(email("a@example.org", "", "x").unwrap(), "mailto:a@example.org?body=x");
    for wrong in ["", "a", "@example.org", "a@b", "a b@example.org", "a@b@example.org", "a@.org", "a?b@example.org", "a@é"] {
        assert_eq!(email(wrong, "", ""), Err(ContentError::Email), "{wrong}");
    }
}

#[test]
fn a_place_is_shown() {
    assert_eq!(place(45.75, 4.85).unwrap(), "geo:45.75,4.85");
    assert_eq!(place(-38.897_676_3, -77.036_529_7).unwrap(), "geo:-38.897676,-77.03653");
    assert_eq!(place(-0.0, 0.0).unwrap(), "geo:0,0");
    for (north, east) in [(91.0, 0.0), (0.0, -181.0), (f64::NAN, 0.0)] {
        assert_eq!(place(north, east), Err(ContentError::Place));
    }
}

#[test]
fn an_event_goes_in_the_calendar() {
    let day = |year, month, day| Day { year, month, day };
    let at = |hour, minute| Some(Time { hour, minute });
    let event = |start, end| Event { name: "Fair, spring".into(), place: "Lyon".into(), note: String::new(), start, end };
    let text = event((day(2027, 4, 3), at(9, 30)), (day(2027, 4, 3), at(18, 0))).text().unwrap();
    let lines = [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "BEGIN:VEVENT",
        "SUMMARY:Fair\\, spring",
        "DTSTART:20270403T093000",
        "DTEND:20270403T180000",
        "LOCATION:Lyon",
        "END:VEVENT",
        "END:VCALENDAR",
        "",
    ];
    assert_eq!(text, lines.join("\r\n"));
    for (last, after) in [(day(2027, 4, 30), "20270501"), (day(2027, 12, 31), "20280101"), (day(2028, 2, 28), "20280229")] {
        let text = event((day(2027, 4, 3), None), (last, None)).text().unwrap();
        assert!(text.contains(&format!("DTSTART;VALUE=DATE:20270403\r\nDTEND;VALUE=DATE:{after}\r\n")), "{text}");
    }
    let start = (day(2027, 4, 3), at(9, 0));
    assert_eq!(event(start, start).text(), Err(ContentError::Order));
    for wrong in [(day(2027, 2, 29), at(9, 0)), (day(2027, 13, 1), at(9, 0)), (day(2027, 4, 3), at(24, 0)), (day(2027, 4, 4), None)] {
        assert_eq!(event(start, wrong).text(), Err(ContentError::Date), "{wrong:?}");
    }
}

#[test]
fn a_payment_is_filled_in() {
    let payment = Payment {
        name: "Ann Doe".into(),
        iban: "FR14 2004 1010 0505 0001 3M02 606".into(),
        bic: "psstfrppxxx".into(),
        euros: 12.5,
        message: "Invoice 7".into(),
    };
    let text = "BCD\n002\n1\nSCT\nPSSTFRPPXXX\nAnn Doe\nFR1420041010050500013M02606\nEUR12.50\n\n\nInvoice 7";
    assert_eq!(payment.text().unwrap(), text);
    let short = Payment { bic: String::new(), message: String::new(), ..payment.clone() };
    assert_eq!(short.text().unwrap(), "BCD\n002\n1\nSCT\n\nAnn Doe\nFR1420041010050500013M02606\nEUR12.50");
    for iban in ["", "FR1420041010050500013M02607", "FR14", "FR14é0041010050500013M02606", "1414"] {
        assert_eq!(Payment { iban: iban.into(), ..payment.clone() }.text(), Err(ContentError::Iban), "{iban}");
    }
    for euros in [0.0, 0.004, -1.0, f64::NAN, f64::INFINITY, 1e9] {
        assert_eq!(Payment { euros, ..payment.clone() }.text(), Err(ContentError::Amount), "{euros}");
    }
    assert_eq!(Payment { bic: "ABC".into(), ..payment.clone() }.text(), Err(ContentError::Bic));
    assert_eq!(Payment { message: "x".repeat(141), ..payment }.text(), Err(ContentError::Length));
}

#[test]
fn contents_fit_a_qr_code() {
    for text in [ann().vcard().unwrap(), ann().mecard().unwrap(), wifi("Net", "secret12", WifiSecurity::Wpa, false).unwrap()] {
        assert!(Symbol::new(CodeKind::Qr, &text, &CodeOptions::default()).is_ok());
    }
}

#[test]
fn every_reason_is_said() {
    crate::base::i18n::set_language_here(crate::base::i18n::Lang::from_code("fr").unwrap());
    assert_eq!(ContentError::Network.text(), "Il manque le nom du réseau.");
    crate::base::i18n::set_language_here(crate::base::i18n::Lang::english());
}

/// What is filled in for each copy goes through as it is written.
#[test]
fn contents_keep_what_is_to_be_filled_in() {
    let contact = Contact { last_name: "##last:4##".into(), phone: "##phone##".into(), email: "{mail}".into(), ..Default::default() };
    let card = contact.vcard().unwrap();
    assert!(card.contains("N:##last:4##;") && card.contains("TEL:##phone##") && card.contains("EMAIL:{mail}"), "{card}");
    assert!(contact.mecard().unwrap().contains("MECARD:N:##last:4##;"));
    let wifi = Wifi { name: "Room {a:2};".into(), password: "##p##".into(), ..Default::default() };
    assert_eq!(wifi.text().unwrap(), "WIFI:T:WPA;S:Room {a:2}\\;;P:##p##;;");
    assert_eq!(web("##site##").unwrap(), "##site##");
    assert_eq!(web("example.org/{a:4}").unwrap(), "https://example.org/{a:4}");
    assert_eq!(email("##mail##", "No {a:2}!", "").unwrap(), "mailto:##mail##?subject=No%20{a:2}%21");
}
