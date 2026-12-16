//! Every model builds, at its start and at the ends of its settings.

use crate::geom::{segment_cross, signed_area, P};
use crate::makers::{catalogue, Common, Maker, Piece, Setting, SettingKind, Values};
use std::collections::HashSet;

fn common() -> Common {
    Common::new(18.0, 6.0, 0.1)
}

/// The two ends of a setting's range.
fn ends(setting: &Setting) -> [f64; 2] {
    match *setting.kind() {
        SettingKind::Length { min, max } | SettingKind::Angle { min, max } => [min, max],
        SettingKind::Count { min, max } => [min as f64, max as f64],
        SettingKind::Check => [0.0, 1.0],
        SettingKind::Choice(choices) => [0.0, choices.len().saturating_sub(1) as f64],
    }
}

/// Whether two lines of a closed loop that don't follow each other meet.
fn crosses_itself(points: &[P]) -> bool {
    let n = points.len();
    (0..n).any(|i| {
        (i + 2..n).any(|j| {
            let neighbours = i == 0 && j == n - 1;
            !neighbours && segment_cross(points[i], points[(i + 1) % n], points[j], points[(j + 1) % n]).is_some()
        })
    })
}

fn check_loop(maker: &Maker, what: &str, points: &[P]) {
    assert!(points.len() >= 3, "{}: {what} of {} points", maker.key, points.len());
    assert!(!crosses_itself(points), "{}: {what} crosses itself", maker.key);
}

#[test]
fn every_maker_builds_at_its_start() {
    for maker in catalogue() {
        let pieces = maker.pieces(&Values::starting(maker.settings), &common());
        assert!(pieces.as_ref().is_ok_and(|p| !p.is_empty()), "{}: {pieces:?}", maker.key);
    }
}

/// The pieces of a model for these values, each closed, not crossing itself, its outline anticlockwise.
fn check_pieces(maker: &Maker, values: &Values, at: &str) {
    let pieces = maker.pieces(values, &common());
    let Ok(pieces) = pieces else { panic!("{} {at}: {pieces:?}", maker.key) };
    check_built(maker, &pieces, at);
}

fn check_built(maker: &Maker, pieces: &[Piece], at: &str) {
    assert!(!pieces.is_empty(), "{} {at}: no pieces", maker.key);
    for piece in pieces {
        check_loop(maker, "an outline", piece.outline());
        assert!(signed_area(piece.outline()) > 0.0, "{} {at}: {} turns clockwise", maker.key, piece.name());
        for cut in piece.cuts() {
            check_loop(maker, "a cut", cut);
        }
        for (pocket, _) in piece.pockets() {
            check_loop(maker, "a pocket", pocket);
        }
    }
}

#[test]
fn every_outline_is_closed_and_does_not_cross_itself() {
    for maker in catalogue() {
        check_pieces(maker, &Values::starting(maker.settings), "at its start");
    }
}

#[test]
fn what_is_built_with_each_length_and_count_at_its_ends_is_closed_and_does_not_cross_itself() {
    for maker in catalogue() {
        for setting in maker.settings.iter().filter(|s| matches!(s.kind(), SettingKind::Length { .. } | SettingKind::Count { .. })) {
            for end in ends(setting) {
                let mut values = Values::starting(maker.settings);
                values.set(setting, end);
                // A problem is an answer too; only what is built is checked.
                if let Ok(pieces) = maker.pieces(&values, &common()) {
                    check_built(maker, &pieces, &format!("with {} at {end}", setting.key()));
                }
            }
        }
    }
}

#[test]
fn every_choice_builds_with_the_other_settings_at_their_start() {
    for maker in catalogue() {
        for setting in maker.settings {
            let SettingKind::Choice(choices) = *setting.kind() else { continue };
            for (k, choice) in choices.iter().enumerate() {
                let mut values = Values::starting(maker.settings);
                values.set(setting, k as f64);
                check_pieces(maker, &values, &format!("with {} at {choice}", setting.key()));
            }
        }
    }
}

#[test]
fn every_setting_at_its_ends_gives_pieces_or_a_problem() {
    for maker in catalogue() {
        for setting in maker.settings {
            for end in ends(setting) {
                let mut values = Values::starting(maker.settings);
                values.set(setting, end);
                assert_eq!(values.get(setting.key()), end, "{}: {}", maker.key, setting.key());
                // Pieces or a problem: either will do, so long as nothing stops.
                let _ = maker.pieces(&values, &common());
            }
        }
    }
}

#[test]
fn keys_are_unique() {
    let mut makers = HashSet::new();
    for maker in catalogue() {
        assert!(makers.insert(maker.key), "two models are {}", maker.key);
        let mut settings = HashSet::new();
        for setting in maker.settings {
            assert!(settings.insert(setting.key()), "{}: two settings are {}", maker.key, setting.key());
        }
    }
}

#[test]
fn every_maker_has_a_name_and_says_what_it_is() {
    for maker in catalogue() {
        assert!(!maker.name.is_empty() && !maker.about.is_empty(), "{}", maker.key);
        assert!(!maker.settings.is_empty(), "{}", maker.key);
    }
}

#[test]
fn every_condition_names_a_choice_of_its_model() {
    for maker in catalogue() {
        for setting in maker.settings {
            let Some((key, choice)) = setting.condition() else { continue };
            let named = maker.settings.iter().find(|s| s.key() == key);
            let Some(SettingKind::Choice(choices)) = named.map(|s| *s.kind()) else {
                panic!("{}: {} is shown with {key}, which is no choice", maker.key, setting.key());
            };
            assert!(choice < choices.len(), "{}: {} is shown with a choice {key} hasn't", maker.key, setting.key());
        }
    }
}
