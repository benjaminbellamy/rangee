//! The words a described photo may get: those of Open Images, in English.
//! Left to itself, a model writes "belt" of one photo and "belts" of the
//! next. The list is made by `packaging/keyword-list.py`, which tells where
//! its words come from.

use std::collections::HashMap;
use std::sync::LazyLock;

const LIST: &str = include_str!("../keywords/open-images.tsv");
/// Where the other English names of a word are, after its translations.
const OTHER_NAMES: usize = 6;

struct Words {
    listed: HashMap<&'static str, &'static str>,
    other_names: HashMap<&'static str, &'static str>,
}

static WORDS: LazyLock<Words> = LazyLock::new(|| {
    let mut words = Words {
        listed: HashMap::new(),
        other_names: HashMap::new(),
    };
    for line in LIST.lines().filter(|line| !line.starts_with('#')) {
        let mut columns = line.split('\t');
        let word = columns.next().unwrap_or_default();
        words.listed.insert(word, word);
        let others = columns.nth(OTHER_NAMES - 1).unwrap_or_default();
        for other in others.split('|').filter(|other| !other.is_empty()) {
            words.other_names.insert(other, word);
        }
    }
    words
});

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
    fn every_line_of_the_list_is_whole_and_no_name_is_there_twice() {
        let lines: Vec<&str> = LIST.lines().filter(|line| !line.starts_with('#')).collect();
        assert!(lines.len() > 10_000);
        let mut others = 0;
        for line in &lines {
            let columns: Vec<&str> = line.split('\t').collect();
            assert_eq!(columns.len(), OTHER_NAMES + 1, "{line}");
            assert!(!columns[0].is_empty(), "{line}");
            others += columns[OTHER_NAMES]
                .split('|')
                .filter(|other| !other.is_empty())
                .count();
        }
        assert_eq!(WORDS.listed.len(), lines.len());
        assert_eq!(WORDS.other_names.len(), others);
    }
}
