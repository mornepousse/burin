//! Tests of the spelling.

use super::*;
use std::path::Path;

/// A small invented rules file: the flags, a replacement, one beginning and two endings.
const AFF: &str = "SET UTF-8\nTRY esianrtolé\nFLAG long\nNEEDAFFIX ()\nFORBIDDENWORD {}\nREP 1\nREP ^Ca$ Ça\n\
    PFX L' Y 1\nPFX L' 0 l' [aeiou]\nSFX S. Y 2\nSFX S. 0 0 .\nSFX S. 0 s [^sxz]\nSFX V. Y 1\nSFX V. er ons/S. [^g]er\n";
/// The invented word list that goes with it.
const DIC: &str = "6\natelier/S.()L'\nbois\nscier/V.\nfaux{}/{}\nélan/S.\nParis\n";

fn small() -> Speller {
    Speller::parse(AFF.as_bytes(), DIC.as_bytes()).unwrap()
}

#[test]
fn words_are_known_with_their_endings() {
    let s = small();
    for right in ["atelier", "ateliers", "l'atelier", "l’atelier", "L'atelier", "BOIS", "Bois", "scions", "Paris", "PARIS", "bois-ateliers"]
    {
        assert!(s.knows(right), "{right}");
    }
    for wrong in ["attelier", "boiss", "scieons", "faux", "paris", "l'attelier"] {
        assert!(!s.knows(wrong), "{wrong}");
    }
    assert_eq!(s.proposals("ateleir"), ["atelier"]);
    assert_eq!(s.proposals("Elan"), ["Élan"]);
    assert_eq!(s.proposals("BIOS"), ["BOIS"]);
    assert!(s.proposals("zzzz").is_empty());
}

#[test]
fn the_words_of_a_text_are_found() {
    let said: Vec<&str> = words("L'atelier d'Anne, ##nom## 12 mm M8 'bois'\nà a ## rien").iter().map(|w| w.1).collect();
    assert_eq!(said, ["L'atelier", "d'Anne", "mm", "bois"]);
    let text = "été ##x## neige";
    for (at, w) in words(text) {
        assert_eq!(&text[at..at + w.len()], w);
    }
    assert!(words("").is_empty());
}

#[test]
fn what_is_no_dictionary_is_refused() {
    assert!(Speller::parse(b"", b"").is_err());
    assert!(Speller::parse(b"SET KOI8-R", b"2\na\nb").is_err());
    assert!(Speller::open(Path::new("/nowhere/at/all.dic")).is_err());
    for odd in ["SFX", "SFX a", "SFX a Y 1\nSFX a 0", "FLAG long\nSFX a", "AF 1\nAF", "PFX \u{e9}\u{e9} Y", "SFX a Y 1\nSFX a 0 b [^"] {
        let _ = Speller::parse(odd.as_bytes(), "2\na/\nb/99\n/x\n".as_bytes()).map(|s| s.knows("ab"));
    }
}

/// With a real dictionary of this computer: `cargo test real_dictionary -- --ignored --nocapture`
#[test]
#[ignore = "reads local files: the spelling dictionaries installed on this computer"]
fn real_dictionary() {
    for (name, dic) in installed() {
        let began = std::time::Instant::now();
        let s = Speller::open(&dic).unwrap();
        println!("{name}: {} words, {:?}", s.words.len(), began.elapsed());
        for w in [
            "l'atelier",
            "chevaux",
            "fabriquons",
            "Bienvenue",
            "qu'elles",
            "aujourd'hui",
            "workshop",
            "boards",
            "doesn't",
            "bienvenu",
            "attelier",
            "chéval",
            "maison",
            "recieve",
        ] {
            let began = std::time::Instant::now();
            let p = if s.knows(w) { vec![] } else { s.proposals(w) };
            println!("  {w} {} {p:?} {:?}", s.knows(w), began.elapsed());
        }
    }
}
