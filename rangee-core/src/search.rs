//! What is typed to find photos by what is said of them: stars, colour
//! label, people, and words of their keywords, title or caption.

use crate::xmp::{Label, MOST_STARS};
use crate::{Error, Result};

/// One thing a photo must match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Term {
    /// `stars:4`: exactly that many stars.
    Stars(u8),
    /// `stars:4+`: that many stars or more.
    StarsAtLeast(u8),
    /// `label:red`, or `label:none` for no label.
    Label(Option<Label>),
    /// `person:Lou`, or `person:"Sarah B."`: a face of the photo was
    /// given that name.
    Person(String),
    /// A word, or several between quotes: a keyword of the photo, or part
    /// of its title, of its caption or of the name of someone it shows.
    Word(String),
}

/// What a photo must match: every term.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Search {
    pub terms: Vec<Term>,
}

impl Search {
    /// Reads what was typed. Terms are set apart by spaces; quotes keep
    /// several words together.
    pub fn parse(text: &str) -> Result<Search> {
        let terms = words(text)?
            .into_iter()
            .map(|word| term(&word))
            .collect::<Result<Vec<Term>>>()?;
        if terms.is_empty() {
            return Err(bad(text, "there is nothing to look for"));
        }
        Ok(Search { terms })
    }
}

fn bad(term: &str, reason: &'static str) -> Error {
    Error::InvalidSearch {
        term: term.to_string(),
        reason,
    }
}

/// The text cut at its spaces, those between quotes left alone.
fn words(text: &str) -> Result<Vec<String>> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    for character in text.chars() {
        match character {
            '"' => quoted = !quoted,
            space if space.is_whitespace() && !quoted => {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            }
            other => word.push(other),
        }
    }
    if quoted {
        return Err(bad(text, "a quote is not closed"));
    }
    if !word.is_empty() {
        words.push(word);
    }
    Ok(words)
}

fn term(word: &str) -> Result<Term> {
    let Some((key, value)) = word.split_once(':') else {
        return Ok(Term::Word(word.to_string()));
    };
    match key.to_ascii_lowercase().as_str() {
        "stars" => {
            let (number, or_more) = match value.strip_suffix('+') {
                Some(number) => (number, true),
                None => (value, false),
            };
            let stars = number
                .parse::<u8>()
                .ok()
                .filter(|stars| *stars <= MOST_STARS)
                .ok_or_else(|| bad(word, "stars go from 0 to 5, as in stars:4 or stars:4+"))?;
            Ok(if or_more {
                Term::StarsAtLeast(stars)
            } else {
                Term::Stars(stars)
            })
        }
        "label" if value.eq_ignore_ascii_case("none") => Ok(Term::Label(None)),
        "label" => Label::parse(value)
            .map(|label| Term::Label(Some(label)))
            .ok_or_else(|| bad(word, "a label is red, yellow, green, blue, purple or none")),
        "person" if !value.trim().is_empty() => Ok(Term::Person(value.trim().to_string())),
        // Any other word with a colon is a word like another.
        _ => Ok(Term::Word(word.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_labels_and_words_are_told_apart() {
        assert_eq!(
            Search::parse("stars:4+ Label:RED Paris stars:0 label:none")
                .unwrap()
                .terms,
            [
                Term::StarsAtLeast(4),
                Term::Label(Some(Label::Red)),
                Term::Word("Paris".to_string()),
                Term::Stars(0),
                Term::Label(None),
            ]
        );
    }

    #[test]
    fn a_person_is_looked_for_by_name() {
        assert_eq!(
            Search::parse("person:lou PERSON:\"Sarah B.\" person:")
                .unwrap()
                .terms,
            [
                Term::Person("lou".to_string()),
                Term::Person("Sarah B.".to_string()),
                Term::Word("person:".to_string()),
            ]
        );
    }

    #[test]
    fn quotes_keep_several_words_together() {
        assert_eq!(
            Search::parse("  \"jardin des plantes\"  12:30 ")
                .unwrap()
                .terms,
            [
                Term::Word("jardin des plantes".to_string()),
                // Not one of the two things a colon is for.
                Term::Word("12:30".to_string()),
            ]
        );
    }

    #[test]
    fn what_cannot_be_looked_for_is_refused_with_its_reason() {
        for text in [
            "stars:9",
            "stars:",
            "stars:four",
            "label:pink",
            "\"open",
            "  ",
        ] {
            assert!(
                matches!(Search::parse(text), Err(Error::InvalidSearch { .. })),
                "{text}"
            );
        }
    }
}
