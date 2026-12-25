//! What is typed to find photos by what is said of them: stars, colour
//! label, people, words of their keywords, title or caption, what took
//! them, and whether they are photos or videos.

use crate::xmp::{Label, MOST_STARS};
use crate::{Error, Result, keyword_list};

/// One thing a photo must match.
#[derive(Debug, Clone, PartialEq)]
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
    /// A word that is the name of keywords in the language of the user:
    /// what [`Term::Word`] finds, and the photos with one of these.
    Named(String, Vec<&'static str>),
    /// `camera:x-t4`: part of the maker and model of what took the photo,
    /// or `camera:none` for a photo that does not say what took it.
    Camera(Option<String>),
    /// `camera:="FUJIFILM X-T3"`: that maker and model and no other, where
    /// `camera:x-t3` would also find an X-T30.
    CameraIs(String),
    /// `lens:23mm`: part of the name of the lens, or `lens:none` for a
    /// photo that does not say which lens took it.
    Lens(Option<String>),
    /// `lens:="XF23mmF2 R WR"`: that lens and no other.
    LensIs(String),
    /// `iso:400`, `iso:3200+` or `iso:100-400`: a setting from the first
    /// number to the second, both included.
    Setting(Setting, f64, f64),
    /// `flash:yes` or `flash:no`.
    Flash(bool),
    /// `kind:video` for videos only, `kind:photo` for all but videos.
    Video(bool),
}

/// A number a camera writes of how a photo was taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// `iso:`.
    Iso,
    /// `focal:`, the focal length in millimetres.
    Focal,
    /// `aperture:`, the f-number.
    Aperture,
    /// `exposure:`, the exposure time in seconds, as in `exposure:1/250`.
    Exposure,
}

impl Setting {
    fn of(key: &str) -> Option<Setting> {
        match key {
            "iso" => Some(Setting::Iso),
            "focal" => Some(Setting::Focal),
            "aperture" => Some(Setting::Aperture),
            "exposure" => Some(Setting::Exposure),
            _ => None,
        }
    }
}

/// A number as it is typed for a setting: `400`, `2.8` or `1/250`.
fn number(text: &str) -> Option<f64> {
    let value = match text.split_once('/') {
        Some((over, under)) => over.parse::<f64>().ok()? / under.parse::<f64>().ok()?,
        None => text.parse::<f64>().ok()?,
    };
    (value.is_finite() && value >= 0.0).then_some(value)
}

/// From which number to which a setting is looked for: `400` is that
/// number alone, `3200+` that or more, `100-400` from one to the other.
fn range(value: &str) -> Option<(f64, f64)> {
    if let Some(least) = value.strip_suffix('+') {
        return Some((number(least)?, f64::MAX));
    }
    match value.split_once('-') {
        Some((least, most)) => {
            let (least, most) = (number(least)?, number(most)?);
            (least <= most).then_some((least, most))
        }
        None => number(value).map(|only| (only, only)),
    }
}

/// What a photo must match: every term.
#[derive(Debug, Clone, PartialEq)]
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

    /// The same search, by someone who sees the keywords in a language: its
    /// words also find the English ones they stand for.
    pub fn in_language(mut self, language: &str) -> Search {
        for term in &mut self.terms {
            if let Term::Word(word) = term {
                let keywords = keyword_list::shown_as(word, language);
                if !keywords.is_empty() {
                    *term = Term::Named(std::mem::take(word), keywords.to_vec());
                }
            }
        }
        self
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
        "camera" if value.eq_ignore_ascii_case("none") => Ok(Term::Camera(None)),
        "camera" if !value.trim().is_empty() => Ok(match value.strip_prefix('=') {
            Some(whole) if !whole.trim().is_empty() => Term::CameraIs(whole.trim().to_string()),
            _ => Term::Camera(Some(value.trim().to_string())),
        }),
        "lens" if value.eq_ignore_ascii_case("none") => Ok(Term::Lens(None)),
        "lens" if !value.trim().is_empty() => Ok(match value.strip_prefix('=') {
            Some(whole) if !whole.trim().is_empty() => Term::LensIs(whole.trim().to_string()),
            _ => Term::Lens(Some(value.trim().to_string())),
        }),
        "flash" => match value.to_ascii_lowercase().as_str() {
            "yes" => Ok(Term::Flash(true)),
            "no" => Ok(Term::Flash(false)),
            _ => Err(bad(word, "the flash is yes or no")),
        },
        "kind" => match value.to_ascii_lowercase().as_str() {
            "video" => Ok(Term::Video(true)),
            "photo" => Ok(Term::Video(false)),
            _ => Err(bad(word, "the kind is photo or video")),
        },
        key if Setting::of(key).is_some() => {
            let (least, most) = range(value).ok_or_else(|| {
                bad(
                    word,
                    "a setting is a number, as in iso:400, iso:3200+, focal:23-35 or exposure:1/250",
                )
            })?;
            Ok(Term::Setting(
                Setting::of(key).expect("just checked"),
                least,
                most,
            ))
        }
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
    fn what_took_a_photo_is_looked_for_by_name_and_by_numbers() {
        assert_eq!(
            Search::parse(
                "camera:x-t4 Camera:NONE camera:=\"FUJIFILM X-T3\" lens:23mm flash:yes \
                 iso:400 iso:3200+ focal:23-35 aperture:2.8 exposure:1/250 camera:"
            )
            .unwrap()
            .terms,
            [
                Term::Camera(Some("x-t4".to_string())),
                Term::Camera(None),
                Term::CameraIs("FUJIFILM X-T3".to_string()),
                Term::Lens(Some("23mm".to_string())),
                Term::Flash(true),
                Term::Setting(Setting::Iso, 400.0, 400.0),
                Term::Setting(Setting::Iso, 3200.0, f64::MAX),
                Term::Setting(Setting::Focal, 23.0, 35.0),
                Term::Setting(Setting::Aperture, 2.8, 2.8),
                Term::Setting(Setting::Exposure, 0.004, 0.004),
                Term::Word("camera:".to_string()),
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
            "iso:high",
            "iso:400-100",
            "focal:",
            "exposure:1/",
            "flash:maybe",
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
