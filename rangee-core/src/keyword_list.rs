//! The words a described photo may get: those of Open Images, in English.
//! Left to itself, a model writes "belt" of one photo and "belts" of the
//! next. The list is made by `packaging/keyword-list.py`, which tells where
//! its words come from.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::search::plain;

const LIST: &str = include_str!("../keywords/open-images.tsv");
/// The languages the words are translated to, as the columns after the
/// English word are.
const LANGUAGES: [&str; 5] = ["fr", "de", "es", "it", "nl"];

struct Words {
    in_order: Vec<&'static str>,
    listed: HashMap<&'static str, &'static str>,
    other_names: HashMap<&'static str, &'static str>,
    /// Each word in each language; the English one where it has no
    /// translation.
    translated: HashMap<&'static str, [&'static str; LANGUAGES.len()]>,
}

static WORDS: LazyLock<Words> = LazyLock::new(|| {
    let mut words = Words {
        in_order: Vec::new(),
        listed: HashMap::new(),
        other_names: HashMap::new(),
        translated: HashMap::new(),
    };
    for line in LIST.lines().filter(|line| !line.starts_with('#')) {
        let mut columns = line.split('\t');
        let word = columns.next().unwrap_or_default();
        words.in_order.push(word);
        words.listed.insert(word, word);
        let translations = LANGUAGES.map(|_| match columns.next() {
            None | Some("") => word,
            Some(translation) => translation,
        });
        words.translated.insert(word, translations);
        let others = columns.next().unwrap_or_default();
        for other in others.split('|').filter(|other| !other.is_empty()) {
            words.other_names.insert(other, word);
        }
    }
    words
});

/// For each language, the words shown under a name: more than one when the
/// language has one name for several, and then those seen in most photos
/// first, as in the list.
type Named = [HashMap<String, Vec<&'static str>>; LANGUAGES.len()];

/// The words by their names, written as `name` makes them.
fn by_name(name: impl Fn(&str) -> String) -> Named {
    std::array::from_fn(|language| {
        let mut words: HashMap<String, Vec<&str>> = HashMap::new();
        for word in &WORDS.in_order {
            let name = name(WORDS.translated[word][language]);
            words.entry(name).or_default().push(word);
        }
        words
    })
}

/// In small letters, to write a keyword.
static SHOWN_AS: LazyLock<Named> = LazyLock::new(|| by_name(str::to_lowercase));
/// Without accents, for the searches.
static FOUND_AS: LazyLock<Named> = LazyLock::new(|| by_name(plain));

fn column(language: &str) -> Option<usize> {
    LANGUAGES.iter().position(|known| *known == language)
}

/// A keyword as it is shown in a language, told by its code: translated
/// when the list knows it, as it is otherwise.
pub fn shown<'a>(keyword: &'a str, language: &str) -> &'a str {
    column(language)
        .and_then(|at| Some(WORDS.translated.get(keyword.to_lowercase().as_str())?[at]))
        .unwrap_or(keyword)
}

/// The words of the list shown under this name in a language.
fn shown_as(name: &str, language: &str) -> &'static [&'static str] {
    column(language)
        .and_then(|at| SHOWN_AS[at].get(&name.to_lowercase()))
        .map_or(&[], Vec::as_slice)
}

/// The same, whether the accents of the name were typed or not.
pub(crate) fn found_as(name: &str, language: &str) -> &'static [&'static str] {
    column(language)
        .and_then(|at| FOUND_AS[at].get(&plain(name)))
        .map_or(&[], Vec::as_slice)
}

/// What is written of a keyword typed in a language: the English word that
/// language shows under that name, of several the one seen in most photos.
/// One the list does not know is written as typed.
pub fn written(typed: &str, language: &str) -> String {
    match shown_as(typed, language) {
        [word, ..] if *word != typed.to_lowercase() => word.to_string(),
        _ => typed.to_string(),
    }
}

/// What a word could be the plural of, itself first.
fn singulars(word: &str) -> Vec<String> {
    let mut forms = vec![word.to_string()];
    // The irregular ones a photo shows; they also end longer words, as in
    // "policewomen".
    for (plural, singular) in [("men", "man"), ("children", "child"), ("feet", "foot")] {
        if let Some(start) = word.strip_suffix(plural) {
            forms.push(format!("{start}{singular}"));
        }
    }
    if let Some(start) = word.strip_suffix("ies") {
        forms.push(format!("{start}y"));
    }
    if let Some(start) = word.strip_suffix("ves") {
        forms.extend([format!("{start}f"), format!("{start}fe")]);
    }
    if let Some(start) = word.strip_suffix("es") {
        forms.push(start.to_string());
    }
    if let Some(start) = word.strip_suffix('s')
        && !word.ends_with("ss")
    {
        forms.push(start.to_string());
    }
    forms
}

/// The word of the list for what a model said: the same, its singular,
/// another name of it, or what its last words name, a "wooden floor" being
/// a floor. None when the list has no such word.
pub fn listed(said: &str) -> Option<&'static str> {
    // Models also write "wooden_floor".
    let said = said.replace('_', " ").trim().to_lowercase();
    let mut rest = said.as_str();
    loop {
        let forms = singulars(rest);
        let found = [&WORDS.listed, &WORDS.other_names]
            .into_iter()
            .find_map(|names| forms.iter().find_map(|form| names.get(form.as_str())));
        if let Some(word) = found {
            return Some(word);
        }
        rest = rest.split_once(char::is_whitespace)?.1.trim_start();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_and_its_plural_are_one_word_of_the_list() {
        for (said, word) in [
            ("belt", "belt"),
            ("Belts", "belt"),
            (" shirts ", "shirt"),
            ("women", "woman"),
            ("children", "child"),
            ("watches", "watch"),
            ("knives", "knife"),
            ("puppies", "puppy"),
            // Neither is a plural.
            ("glass", "glass"),
            ("glasses", "glasses"),
            // In the list as it is: not turned into "person".
            ("people", "people"),
        ] {
            assert_eq!(listed(said), Some(word), "{said}");
        }
    }

    #[test]
    fn other_names_and_longer_ones_lead_to_the_word_of_the_list() {
        for (said, word) in [
            ("baby", "infant"),
            ("curtains", "curtain"),
            ("cow", "cattle"),
            ("wooden floor", "floor"),
            ("wooden_floor", "floor"),
            ("black leather belts", "belt"),
            // Its last word alone would say less.
            ("microphone stand", "microphone stand"),
        ] {
            assert_eq!(listed(said), Some(word), "{said}");
        }
    }

    #[test]
    fn what_the_list_does_not_have_is_no_word() {
        // The first three are parts or other names of words that mean
        // something else: an astronomical object, a grove, a location.
        for said in [
            "object",
            "stand",
            "professional setting",
            "lanyard",
            "",
            " ",
        ] {
            assert_eq!(listed(said), None, "{said}");
        }
    }

    #[test]
    fn a_common_word_is_not_the_other_name_of_something_rare() {
        // A children's game, an injection, a cigar, a computer case, an
        // airport apron, a tapestry, a garnish and a vine have these other names.
        for said in [
            "action",
            "action shot",
            "stick",
            "cabinet",
            "ramp",
            "hanging",
            "side",
            "climber",
        ] {
            assert_eq!(listed(said), None, "{said}");
        }
    }

    #[test]
    fn a_word_is_shown_in_the_language_asked_for() {
        assert_eq!(shown("belt", "fr"), "ceinture");
        assert_eq!(shown("Belt", "de"), "Gürtel");
        assert_eq!(shown("belt", "en"), "belt");
        // No translation to Portuguese; no such word; no Italian name.
        assert_eq!(shown("belt", "pt"), "belt");
        assert_eq!(shown("Moudok Kwan", "fr"), "Moudok Kwan");
        assert_eq!(shown("agaric", "it"), "agaric");
    }

    #[test]
    fn a_word_typed_in_a_language_is_written_in_english() {
        assert_eq!(written("Ceinture", "fr"), "belt");
        // The French for bread, not the English word.
        assert_eq!(written("pain", "fr"), "bread");
        assert_eq!(written("pain", "en"), "pain");
        assert_eq!(written("Belt", "fr"), "Belt");
        assert_eq!(written("Moudok Kwan", "fr"), "Moudok Kwan");
        // Also a woodland, antlers and woodwinds, seen in fewer photos.
        assert_eq!(written("bois", "fr"), "wood");
    }

    #[test]
    fn what_is_written_is_shown_as_it_was_typed() {
        for language in LANGUAGES {
            for translations in WORDS.translated.values() {
                let name = translations[column(language).unwrap()];
                let again = written(name, language);
                assert_eq!(
                    shown(&again, language).to_lowercase(),
                    name.to_lowercase(),
                    "{language}"
                );
            }
        }
    }

    #[test]
    fn every_line_of_the_list_is_whole_and_no_name_is_there_twice() {
        let lines: Vec<&str> = LIST.lines().filter(|line| !line.starts_with('#')).collect();
        assert!(lines.len() > 10_000);
        const OTHER_NAMES: usize = LANGUAGES.len() + 1;
        let mut others = 0;
        for line in &lines {
            let columns: Vec<&str> = line.split('\t').collect();
            assert_eq!(columns.len(), OTHER_NAMES + 1, "{line}");
            assert!(!columns[0].is_empty(), "{line}");
            // Keywords are typed and shown with commas between them.
            assert!(!columns[..OTHER_NAMES].concat().contains(','), "{line}");
            others += columns[OTHER_NAMES]
                .split('|')
                .filter(|other| !other.is_empty())
                .count();
        }
        assert_eq!(WORDS.listed.len(), lines.len());
        assert_eq!(WORDS.other_names.len(), others);
    }
}
