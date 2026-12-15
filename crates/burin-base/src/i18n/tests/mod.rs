//! The languages: their files, their wordings, and the texts the code asks for.

mod files;
mod invented;
mod reading;
mod source;
mod texts;

use super::*;

#[test]
fn what_was_filled_in_goes_to_the_right_blanks() {
    set_language_here(Lang::from_code("fr").unwrap());
    assert_eq!(fill("Could not read {}: {e}", "Could not read a.svg: gone".into()), "Impossible de lire a.svg\u{a0}: gone");
    assert_eq!(
        fill("Some sheets weren't saved:\n\n{}", "Some sheets weren't saved:\n\nb.nc".into()),
        "Certaines feuilles n'ont pas été enregistrées\u{a0}:\n\nb.nc"
    );
    // A named blank can change places.
    assert_eq!(
        fill(
            "Moved the selection by {} {}. Shift: x10, Ctrl: x100, Alt: x0.1, Ctrl+Shift: fixed.",
            "Moved the selection by 1 mm. Shift: x10, Ctrl: x100, Alt: x0.1, Ctrl+Shift: fixed.".into()
        ),
        "Sélection déplacée de 1 mm. Maj\u{a0}: x10, Ctrl\u{a0}: x100, Alt\u{a0}: x0,1, Ctrl+Maj\u{a0}: distance fixe."
    );
    assert_eq!(tr("Save"), "Enregistrer");
    assert_eq!(tr("Nothing like this is in the table"), "Nothing like this is in the table");
    set_language_here(Lang::english());
    assert_eq!(fill("Could not read {}: {e}", "Could not read a.svg: gone".into()), "Could not read a.svg: gone");
    assert_eq!(tr("Save"), "Save");
}

#[test]
fn text_that_doesnt_fit_its_template_comes_through_as_it_is() {
    set_language_here(Lang::from_code("fr").unwrap());
    assert_eq!(fill("Could not read {}: {e}", "something else".into()), "something else");
}

#[test]
fn the_computer_s_own_language_is_found_by_its_name_there() {
    let found = |name: &str| Lang::from_computer(name).map(Lang::code);
    for french in ["fr", "fr_FR.UTF-8", "fr-CA", "fr_BE@euro"] {
        assert_eq!(found(french), Some("fr"), "{french}");
    }
    assert_eq!(found("en_US.UTF-8"), Some("en"));
    for other in ["C", "C.UTF-8", "POSIX", "", "fro", "zz_ZZ"] {
        assert_eq!(found(other), None, "{other}");
    }
}
