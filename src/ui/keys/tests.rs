//! Tests of the keys folder.

use super::*;
use crate::i18n::Lang;

#[test]
fn every_action_is_in_the_list_once() {
    let listed: Vec<Action> = SECTIONS.iter().flat_map(|s| s.1.iter().copied()).collect();
    assert_eq!(listed.len(), ACTION_COUNT);
    for (i, a) in ACTIONS.iter().enumerate() {
        assert_eq!(a.0 as usize, i);
        assert!(listed.contains(&a.0));
    }
}

#[test]
fn no_two_actions_start_on_the_same_key() {
    let keys = Keys::default();
    for a in ACTIONS {
        if let Some(key) = a.3 {
            assert_eq!(keys.taken_by(key, a.0), None, "{}", a.1);
            assert!(!reserved(key.key));
        }
    }
}

#[test]
fn the_file_keeps_changed_keys_and_the_language() {
    let mut keys = Keys::default();
    keys.set(Action::Group, Some(ctrl_shift(Key::K)));
    keys.set(Action::Save, None);
    keys.set(Action::TurnLeft, Some(plain(Key::F5)));
    let text = to_text(Lang::from_code("fr").unwrap(), keys);
    assert!(!text.contains("key.undo"), "only what changed: {text}");
    let read = from_text(&text);
    assert_eq!(read.language, Some(Lang::from_code("fr").unwrap()));
    assert_eq!(read.keys, keys);
}

#[test]
fn a_bad_line_in_the_file_changes_nothing() {
    let read = from_text("nonsense\nlanguage=xx\nkey.nothing=K\nkey.group=ctrl+NotAKey\nkey.save=Space\n");
    assert_eq!(read.language, None);
    assert_eq!(read.keys, Keys::default());
}

#[test]
fn keys_are_written_in_the_language() {
    crate::set_language(Lang::from_code("fr").unwrap());
    assert_eq!(ctrl_shift(Key::U).text(), "Ctrl+Maj+U");
    crate::set_language(Lang::english());
    assert_eq!(ctrl_shift(Key::U).text(), "Ctrl+Shift+U");
    assert_eq!(plain(Key::Num9).text(), "9");
}
