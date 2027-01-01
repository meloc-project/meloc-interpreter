//! The alphabetical order of texts (spec §5.4).

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// The place of a text in the alphabetical order, the same for every language.
/// Each field only decides when the previous ones are equal, and two different
/// texts never have the same place.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Place {
    characters: Vec<Character>,
    /// The text in lowercase, with the diacritics apart: without them goes first.
    diacritics: String,
    /// Whether each character is uppercase: lowercase goes first.
    cases: Vec<(bool, char)>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Character {
    group: Group,
    base: char,
    /// Only those of the Latin consonants, which make other letters.
    diacritics: String,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Whitespace,
    Sign,
    Number,
    Letter,
}

impl Place {
    pub(crate) fn of(text: &str) -> Self {
        let lowercase: String = text
            .chars()
            .flat_map(char::to_uppercase)
            .flat_map(char::to_lowercase)
            .nfd()
            .collect();
        let mut characters: Vec<Character> = Vec::new();
        for c in lowercase.chars() {
            if !is_diacritic(c) {
                let (base, stroke) = without_stroke(c);
                characters.push(Character {
                    group: Group::of(base),
                    base,
                    diacritics: stroke.into_iter().collect(),
                });
            } else if let Some(letter) = characters.last_mut()
                && is_latin_consonant(letter.base)
            {
                letter.diacritics.push(c);
            }
        }
        Self {
            characters,
            diacritics: lowercase,
            cases: text.chars().map(|c| (c.is_uppercase(), c)).collect(),
        }
    }
}

impl Group {
    fn of(c: char) -> Self {
        if c.is_whitespace() {
            Self::Whitespace
        } else if c.is_numeric() {
            Self::Number
        } else if c.is_alphabetic() || is_combining_mark(c) {
            // some scripts write their vowels as marks
            Self::Letter
        } else {
            Self::Sign
        }
    }
}

fn is_diacritic(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

fn is_latin_consonant(c: char) -> bool {
    c.is_ascii_lowercase() && !matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
}

/// Unicode does not take apart the stroke of these consonants.
fn without_stroke(c: char) -> (char, Option<char>) {
    let base = match c {
        'đ' => 'd',
        'ħ' => 'h',
        'ł' => 'l',
        'ŧ' => 't',
        _ => return (c, None),
    };
    (base, Some('\u{335}'))
}
