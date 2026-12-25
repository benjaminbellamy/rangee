//! Keywords as the user sees and types them. The drive and the XMP files
//! hold those of the list of rangée in English; they are shown in the
//! language of the interface.

use std::collections::HashMap;
use std::sync::OnceLock;

use rangee_core::keyword_list;

static LANGUAGE: OnceLock<String> = OnceLock::new();

/// Shows the keywords in a language, told by its code, from now on. Until
/// it is told, they are shown as they are.
pub fn show_in(language: String) {
    LANGUAGE.get_or_init(|| language);
}

pub fn language() -> &'static str {
    LANGUAGE.get().map_or("en", String::as_str)
}

/// A keyword as it is shown.
pub fn shown(keyword: &str) -> &str {
    keyword_list::shown(keyword, language())
}

/// Keywords as they are shown together in a language: where several have one
/// name there, each but the one written that way is told by its English
/// word too.
pub fn told_apart(keywords: &[&str], language: &str) -> Vec<String> {
    let names: Vec<&str> = keywords
        .iter()
        .map(|keyword| keyword_list::shown(keyword, language))
        .collect();
    let mut sharing: HashMap<String, usize> = HashMap::new();
    for name in &names {
        *sharing.entry(name.to_lowercase()).or_default() += 1;
    }
    keywords
        .iter()
        .zip(names)
        .map(|(keyword, name)| {
            let one_case = name.to_lowercase();
            if sharing[&one_case] > 1 && keyword.to_lowercase() != one_case {
                format!("{name} ({keyword})")
            } else {
                name.to_string()
            }
        })
        .collect()
}

/// The keywords to add and to remove once a list shown with commas was
/// typed over: those typed that were not there, in English when the list of
/// rangée has them, and those that are no longer there. A keyword is one
/// whatever its case, and may be typed in English as well.
pub fn change(before: &[String], typed: &str, language: &str) -> (Vec<String>, Vec<String>) {
    let one_case = |word: &str| word.to_lowercase();
    let as_written: Vec<&str> = before.iter().map(String::as_str).collect();
    let names = told_apart(&as_written, language);
    let mut kept = vec![false; before.len()];
    let mut added: Vec<String> = Vec::new();
    for word in typed.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        let written = keyword_list::written(word, language);
        // By the name shown first: the English of one may be that of another.
        let known = names
            .iter()
            .position(|name| one_case(name) == one_case(word))
            .or_else(|| {
                before
                    .iter()
                    .position(|known| one_case(known) == one_case(&written))
            });
        match known {
            Some(at) => kept[at] = true,
            None if added.iter().any(|a| one_case(a) == one_case(&written)) => {}
            None => added.push(written),
        }
    }
    let removed = before
        .iter()
        .zip(kept)
        .filter(|(_, kept)| !kept)
        .map(|(word, _)| word.clone())
        .collect();
    (added, removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn typing_over_the_keywords_adds_the_new_ones_and_removes_the_missing() {
        assert_eq!(
            change(
                &words(&["concert", "Paris"]),
                " paris ,night,, Stage ",
                "en"
            ),
            (words(&["night", "Stage"]), words(&["concert"]))
        );
        assert_eq!(change(&words(&["a", "b"]), "A, b", "en"), (vec![], vec![]));
        assert_eq!(change(&[], "", "en"), (vec![], vec![]));
    }

    #[test]
    fn keywords_typed_in_french_are_written_in_english() {
        let before = words(&["belt", "Moudok Kwan"]);
        // What is shown, left as it is, changes nothing.
        assert_eq!(
            change(&before, "ceinture, Moudok Kwan", "fr"),
            (vec![], vec![])
        );
        assert_eq!(change(&before, "belt, moudok kwan", "fr"), (vec![], vec![]));
        assert_eq!(
            change(&before, "Moudok Kwan, chemise, Chemise, Léa", "fr"),
            (words(&["shirt", "Léa"]), words(&["belt"]))
        );
    }

    #[test]
    fn keywords_with_one_name_in_a_language_are_told_apart() {
        let both = ["wood", "antler", "belt"];
        let names = told_apart(&both, "fr");
        assert_eq!(names, ["bois (wood)", "bois (antler)", "ceinture"]);
        assert_eq!(
            change(&words(&both), "bois (wood), ceinture", "fr"),
            (vec![], words(&["antler"]))
        );
        // One that other software wrote in French.
        assert_eq!(told_apart(&["bois", "wood"], "fr"), ["bois", "bois (wood)"]);
        assert_eq!(told_apart(&["wood"], "fr"), ["bois"]);
    }
}
