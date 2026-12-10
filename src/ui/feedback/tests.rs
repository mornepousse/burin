//! Tests of the feedback folder.

use super::*;

#[test]
fn an_address_cannot_be_made_to_say_more_than_it_should() {
    let (address, long) = draft_address("https://example.org/issues/new", "Cut &labels=secret #? é", "body\n&assignees=someone");
    assert!(!long);
    assert!(address.starts_with("https://example.org/issues/new?title=Cut%20%26labels%3Dsecret%20%23%3F%20%C3%A9&body="), "{address}");
    assert!(!address.contains("&labels") && !address.contains("&assignees"));
    let (short, long) = draft_address("https://example.org/issues/new", "t", &"é".repeat(5000));
    assert!(long && short.len() < LONGEST_ADDRESS);
}

#[test]
fn the_text_is_kept_to_a_size_on_a_character_boundary() {
    let form = FeedbackForm {
        kind: Kind::Idea,
        title: " Hello ".into(),
        text: "é".repeat(LONGEST_TEXT),
        with_details: false,
        crash: None,
        picture: Default::default(),
        said: None,
        sending: None,
        sent: false,
    };
    assert_eq!(form.title_of_draft(), "[Idea] Hello");
    let body = form.body("");
    assert!(body.len() < LONGEST_TEXT + 40 && body.ends_with("(cut short)\n"));
}

#[test]
fn details_are_only_there_when_asked_for() {
    let mut form = FeedbackForm {
        kind: Kind::Problem,
        title: "x".into(),
        text: "It broke".into(),
        with_details: true,
        crash: None,
        picture: Default::default(),
        said: None,
        sending: None,
        sent: false,
    };
    assert!(form.body("the details").contains("the details"));
    form.with_details = false;
    assert!(!form.body("the details").contains("the details"));
    form.crash = Some(Report { message: "boom".into(), ..Default::default() });
    assert_eq!(form.title_of_draft(), "[Crash] x");
    assert!(form.body("the details").contains("boom"));
}
