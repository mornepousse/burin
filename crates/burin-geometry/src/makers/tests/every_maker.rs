//! Every model builds, at its start and at the ends of its settings.

use crate::geom::{inside_even_odd, signed_area, Path, P};
use crate::makers::screws::crosses_itself;
use crate::makers::{catalogue, Common, Maker, MakerProblem, Piece, Setting, SettingKind, Values};
use std::collections::HashSet;

/// A cutter thin enough for the narrowest cut any model makes at the smallest of its settings, in mm.
const THIN_CUTTER: f64 = 1.0;

/// The (model, setting) pairs whose smallest value a 6 mm cutter can't cut, though a thinner one can, and why the
/// range still goes there.
const CUTTER_ONLY: &[(&str, &str, &str)] =
    &[("drill_gauge", "smallest", "the gauge measures small drills too: its smallest size is any the cutter can cut, down to 1 mm")];

fn common() -> Common {
    Common::new(18.0, 6.0, 0.1)
}

/// The two ends of a setting's range.
pub(super) fn ends(setting: &Setting) -> [f64; 2] {
    match *setting.kind() {
        SettingKind::Length { min, max } | SettingKind::Angle { min, max } => [min, max],
        SettingKind::Count { min, max } => [min as f64, max as f64],
        SettingKind::Check => [0.0, 1.0],
        SettingKind::Choice(choices) => [0.0, choices.len().saturating_sub(1) as f64],
    }
}

fn check_loop(maker: &Maker, what: &str, points: &[P], at: &str) {
    assert!(points.len() >= 3, "{} {at}: {what} of {} points", maker.key, points.len());
    assert!(!crosses_itself(points), "{} {at}: {what} crosses itself", maker.key);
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

pub(super) fn check_built(maker: &Maker, pieces: &[Piece], at: &str) {
    assert!(!pieces.is_empty(), "{} {at}: no pieces", maker.key);
    for piece in pieces {
        check_loop(maker, "an outline", piece.outline(), at);
        assert!(signed_area(piece.outline()) > 0.0, "{} {at}: {} turns clockwise", maker.key, piece.name());
        for cut in piece.cuts() {
            check_loop(maker, "a cut", cut, at);
        }
        for (pocket, _) in piece.pockets() {
            check_loop(maker, "a pocket", pocket, at);
        }
        for (at, _) in piece.drills() {
            assert!(
                inside_even_odd([&Path::closed(piece.outline().to_vec())], *at),
                "{} {at:?}: a drill of {} is off the piece",
                maker.key,
                piece.name()
            );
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

/// What a model builds with one setting at `v` and the others at their start, put together as it starts, on an
/// 18 mm board with this cutter.
fn built_with(maker: &Maker, setting: &Setting, v: f64, cutter: f64) -> Result<Vec<Piece>, MakerProblem> {
    let mut values = Values::starting(maker.settings);
    values.set(setting, v);
    maker.pieces(&values, &Common::new(18.0, cutter, 0.1).with_assembly(maker.assembly))
}

/// Every length, angle and count of every model not jointed with fingers at its smallest, the others at their start,
/// builds pieces on an 18 mm board with a 6 mm cutter, put together as the model starts: no minimum is one the model
/// always refuses. A jointed model's settings go down to what the geometry needs, so at their smallest it may say why
/// it can't build instead (`what_is_built_with_each_length_and_count_at_its_ends…` checks what it builds). The
/// only exceptions are named in [`CUTTER_ONLY`], and each of them builds with a thin cutter. The largest values are
/// not asked to build with the others at their start (a hole pattern's 50 columns need a wider plate); they give
/// pieces or a problem, as `every_setting_at_its_ends_gives_pieces_or_a_problem` checks.
#[test]
fn the_smallest_value_of_every_setting_builds_at_the_others_start() {
    let mut refused: Vec<String> = Vec::new();
    let mut excused: HashSet<(&str, &str)> = HashSet::new();
    for maker in catalogue().iter().filter(|m| !m.joints.has_fingers()) {
        for setting in maker.settings.iter().filter(|s| !matches!(s.kind(), SettingKind::Check | SettingKind::Choice(_))) {
            let [smallest, _] = ends(setting);
            let result = built_with(maker, setting, smallest, 6.0);
            let allowed = CUTTER_ONLY.iter().any(|(m, s, _)| *m == maker.key && *s == setting.key());
            let cutter_only =
                matches!(result, Err(MakerProblem::NarrowerThanCutter { .. })) && built_with(maker, setting, smallest, THIN_CUTTER).is_ok();
            match result {
                Err(_) if allowed && cutter_only => {
                    excused.insert((maker.key, setting.key()));
                }
                Err(problem) => refused.push(format!("{} with {} at {smallest}: {problem:?}", maker.key, setting.key())),
                Ok(_) => {}
            }
        }
    }
    assert!(refused.is_empty(), "{refused:#?}");
    for (maker, setting, _) in CUTTER_ONLY {
        assert!(excused.contains(&(*maker, *setting)), "{maker} {setting} is excused a refusal it no longer has");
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
