//! The alphabetical order of texts (spec §5.4).

use meloc_core::{execute_module, parse_module};
use std::collections::BTreeMap;
use unicode_normalization::UnicodeNormalization;

/// Every text goes before the ones that follow it.
const IN_ORDER: [&str; 55] = [
    // whitespace, signs, numbers, and letters
    " z",
    "-5",
    "_z",
    "¡Hola!",
    "🍑",
    "10",
    "9",
    // every diacritic of a vowel only breaks ties
    "a",
    "à",
    "á",
    "â",
    "ä",
    "å",
    "ą",
    "åb",
    // the vowels with diacritics equal the vowel, and a text goes before the
    // longer ones that start with it
    "ana",
    "Ana",
    "Ana María",
    "Ana Zoe",
    "Ángel",
    "bea",
    // without diacritics first, and then lowercase first
    "cote",
    "Cote",
    "coté",
    "côte",
    // a consonant with diacritics is another letter, after the consonant
    "czar",
    "ćma",
    "čaj",
    "dzeta",
    "đak",
    "Franco",
    "França",
    "Frank",
    "hz",
    "ħ",
    "Lzz",
    "Łukasz",
    "maria",
    "Maria",
    "María",
    "Nunca",
    "Nunce",
    "Ña",
    "Ñunca",
    "Ñunce",
    "oso",
    "strasse",
    "straße",
    "tz",
    "ŧ",
    "Zoe",
    // the other letters and alphabets go after the Latin ones
    "æble",
    "øl",
    "άλφα",
    "βήτα",
];

fn run(type_expr: &str, formula: &str) -> Result<String, String> {
    let source = format!(
        "doctype: meloc@0.1.0/module\nname: t\noutput:\n  type: {type_expr}\n  formula: {formula}\n"
    );
    let module = parse_module(&source).map_err(|err| err.to_string())?;
    let result = execute_module(&module, &BTreeMap::new()).map_err(|err| err.to_string())?;
    Ok(result.output.expect("the module has an output").to_meloc())
}

#[test]
fn every_text_has_a_single_place() {
    for (i, a) in IN_ORDER.iter().enumerate() {
        for (j, b) in IN_ORDER.iter().enumerate() {
            let formula = format!("\"{a}\".comes-before(\"{b}\")");
            let expected = if i < j { "yes" } else { "no" };
            assert_eq!(
                run("assertion", &formula).as_deref(),
                Ok(expected),
                "{formula}"
            );
        }
    }
}

#[test]
fn lists_follow_the_same_order() {
    let list = |texts: &[&str]| format!("list(\"{}\")", texts.join("\", \""));
    let reversed: Vec<&str> = IN_ORDER.into_iter().rev().collect();
    for (name, from, to) in [
        ("sort-ascending", &reversed[..], &IN_ORDER[..]),
        ("sort-descending", &IN_ORDER[..], &reversed[..]),
    ] {
        let formula = format!("{}.{name}(it)", list(from));
        assert_eq!(run("list(text)", &formula), Ok(list(to)));
    }
}

/// Every letter of Unicode that is a Latin one with diacritics.
#[test]
fn every_diacritic_follows_the_rule() {
    let mut letters = 0;
    for letter in '\u{80}'..=char::MAX {
        let base = letter.nfd().next().expect("a letter");
        // the sign of the kelvin is read as a K, for example
        let is_unified = letter.nfc().eq([letter]);
        if base == letter || !base.is_ascii_alphabetic() || !is_unified {
            continue;
        }
        letters += 1;
        let next = char::from(base as u8 + 1);
        let is_vowel = "aeiouy".contains(base.to_ascii_lowercase());
        // the vowel ties with the one without diacritics, so what follows decides
        for (a, b, expected) in [
            (format!("{base}"), format!("{letter}"), "yes"),
            (
                format!("{letter}a"),
                format!("{base}b"),
                if is_vowel { "yes" } else { "no" },
            ),
            (format!("{letter}z"), format!("{next}a"), "yes"),
        ] {
            if !next.is_ascii_alphabetic() && b.starts_with(next) {
                continue;
            }
            let formula = format!("\"{a}\".comes-before(\"{b}\")");
            assert_eq!(
                run("assertion", &formula).as_deref(),
                Ok(expected),
                "{formula}"
            );
        }
    }
    assert!(letters > 450, "only {letters} letters");
}

#[test]
fn errors_say_what_to_use() {
    for (formula, expected) in [
        (
            r#""a" < "b""#,
            "a comparison expects [number], but found [text]; to know which text goes first in alphabetical order, use 'comes-before'",
        ),
        (
            r#""a" < 1"#,
            "a comparison expects [number], but found [text]",
        ),
        (
            r#""a".comes-before(1)"#,
            "expects [text], but found [number]",
        ),
        (
            r#""a".comes-before("")"#,
            "expects [text], but found [none]",
        ),
        (
            "list(yes, no).sort-ascending(it) = none",
            "list.sort-ascending expects [number] or [text], but found [assertion]",
        ),
    ] {
        let err = run("assertion", formula).unwrap_err();
        assert!(err.contains(expected), "{formula}: {err}");
    }
}
