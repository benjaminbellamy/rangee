//! Sentences typed in the address bar, such as "photos of Lou in Paris last
//! summer" or "how do I make a backup?": a model of Ollama says what is
//! wanted. It invents, so nothing of its answer is kept that the sentence
//! does not say, nor what would find no photo.

use chrono::{Datelike, Months, NaiveDate};
use serde_json::{Value, json};

use crate::describe::{Describer, answer_in};
use crate::keyword_list::{listed, shown};
use crate::library_db::Library;
use crate::search::{Search, plain};
use crate::{Error, Result};

/// From how many words on a text is a sentence rather than words to look for.
const SENTENCE: usize = 4;
/// The stars a photo has at least when the best are asked for.
const BEST: &str = "hearts:4+";
/// The room for a question with parts of the manual in it, in tokens, and how
/// much of each part goes there, in characters.
const MANUAL_ROOM: u32 = 6144;
const MOST_OF_A_PART: usize = 3500;
const MOST_PARTS: usize = 3;
const LONGEST_ANSWER: usize = 500;

/// What a model is asked to tell of a sentence. The words it goes by are
/// asked for too, to check that they are in the sentence.
const WHAT_IS_WANTED: &str = r#"Someone types a sentence in rangée, a program that keeps their photos. Say what they want.

"wants": "photos" when they look for some of their photos or videos; "help" when they ask how the program works, how to do something with it, where something is, or why it does something.

For photos, take only what the sentence itself says; a list stays empty when it says nothing of the kind:
"people": names of persons, as written.
"places": names of countries, cities or districts, as written. A beach or a garden is a thing, not a place.
"dates": when the sentence says when: "words", copied from it, and "from" and "to", the first and the last date, as YYYY, YYYY-MM or YYYY-MM-DD.
"things": what must be seen on the photo: "words", copied from the sentence, and "noun", one common English noun for them, in the singular. Not for verbs, colours, persons, places, "photo" or "video".
"only_videos": whether they ask for videos and not photos.
"best_only": whether they ask for the best ones, or their favourites."#;

/// Whether a text typed in the address bar is for a model to read. One with a
/// term of a search, such as `hearts:4`, is a search however long.
pub fn is_sentence(text: &str) -> bool {
    let text = text.trim();
    let words = text.split_whitespace().count();
    let has_term = text
        .split_whitespace()
        .any(|word| word.contains(':') && !word.ends_with(':'));
    !has_term && (words >= SENTENCE || (words > 1 && text.ends_with(['?', '？'])))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Meaning {
    Photos(Wanted),
    /// How the program works.
    Help,
}

/// The photos a sentence asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wanted {
    pub people: Vec<String>,
    pub places: Vec<String>,
    /// The first and the last date, as a search takes them.
    pub dates: Option<(String, String)>,
    /// What is to be seen: as the sentence says it, and in English.
    pub things: Vec<(String, String)>,
    pub videos: bool,
    pub best: bool,
}

/// What a model says of how the program works.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    /// Which of the features named to it answers the question.
    pub feature: Option<usize>,
}

/// The dates people name without a number, for a model that does not know
/// how to count them.
fn calendar(today: NaiveDate) -> String {
    let month = |date: NaiveDate| date.format("%Y-%m").to_string();
    let last_month = today
        .with_day(1)
        .and_then(|first| first.checked_sub_months(Months::new(1)));
    let year = today.year();
    let summer = if today.month() > 8 { year } else { year - 1 };
    let winter = if today.month() > 2 { year } else { year - 1 };
    format!(
        "Today is {today}. This month is {}, last month is {}, this year is {year}, last year is \
         {}, last summer is {summer}-06 to {summer}-08, last winter is {}-12 to {winter}-02.",
        month(today),
        month(last_month.unwrap_or(today)),
        year - 1,
        winter - 1
    )
}

/// The years written in a sentence, the first and the last.
fn years_in(sentence: &str) -> Option<(String, String)> {
    let years = sentence
        .split(|letter: char| !letter.is_ascii_digit())
        .filter(|digits| digits.len() == 4 && ("1826"..="2199").contains(digits));
    let first = years.clone().min()?;
    Some((first.to_string(), years.max()?.to_string()))
}

/// What a model said a sentence means, without what it added to it.
fn meaning_in(sentence: &str, said: &Value) -> Meaning {
    if said["wants"] == "help" {
        return Meaning::Help;
    }
    let sentence_said = plain(sentence);
    let is_said = |words: &str| {
        let words = plain(words.trim());
        !words.is_empty() && sentence_said.contains(&words)
    };
    let names = |field: &str| -> Vec<String> {
        said[field]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|name| is_said(name))
            .map(|name| name.trim().to_string())
            .collect()
    };
    let dates = said["dates"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|date| {
            let (from, to) = (date["from"].as_str()?, date["to"].as_str()?);
            is_said(date["words"].as_str()?).then(|| whole_year(from, to))
        });
    let things = said["things"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|thing| Some((thing["words"].as_str()?, thing["noun"].as_str()?)))
        .filter(|(words, _)| is_said(words))
        .map(|(words, noun)| (words.trim().to_string(), noun.trim().to_string()))
        .collect();
    Meaning::Photos(Wanted {
        people: names("people"),
        places: names("places"),
        // A year alone is the date it misses most.
        dates: dates.or_else(|| years_in(sentence)),
        things,
        videos: said["only_videos"] == true,
        best: said["best_only"] == true,
    })
}

/// A year told by its first and last day is that year.
fn whole_year(from: &str, to: &str) -> (String, String) {
    match (from.strip_suffix("-01-01"), to.strip_suffix("-12-31")) {
        (Some(first), Some(last)) => (first.to_string(), last.to_string()),
        _ => (from.to_string(), to.to_string()),
    }
}

/// A term of a search: its value between quotes when it has several words.
fn term(key: &str, value: &str) -> String {
    let value = value.replace('"', "");
    match value.contains(char::is_whitespace) {
        true => format!("{key}\"{value}\""),
        false => format!("{key}{value}"),
    }
}

/// The search of the photos that are wanted, empty when nothing is left to
/// look for, and the words left out because no photo of the drive has them.
/// Keywords are written in a language, told by its code.
pub fn search_for(
    library: &Library,
    wanted: &Wanted,
    language: &str,
) -> Result<(String, Vec<String>)> {
    let finds = |term: &str| -> Result<bool> {
        let search = Search::parse(term)?.in_language(language);
        Ok(!library.photos_matching(&search)?.is_empty())
    };
    let known = library.people()?.named;
    let mut terms: Vec<String> = Vec::new();
    let mut left_out: Vec<String> = Vec::new();
    // The first of these terms that finds a photo.
    let mut keep = |said: &str, ways: Vec<String>| -> Result<()> {
        for way in ways {
            if finds(&way)? {
                if !terms.contains(&way) {
                    terms.push(way);
                }
                return Ok(());
            }
        }
        left_out.push(said.to_string());
        Ok(())
    };
    for name in &wanted.people {
        // Zoe is somebody else when there is a Zoé.
        let (exact, loose) = (name.to_lowercase(), plain(name));
        let same = (known.iter().find(|one| one.name.to_lowercase() == exact))
            .or_else(|| known.iter().find(|one| plain(&one.name) == loose));
        // A first name alone is part of the name of someone.
        let mut ways = Vec::from_iter(same.map(|one| term("person:", &one.name)));
        ways.push(term("", name));
        keep(name, ways)?;
    }
    if let Some((from, to)) = &wanted.dates {
        let date = match from == to {
            true => format!("date:{from}"),
            false => format!("date:{from}..{to}"),
        };
        keep(&date["date:".len()..], vec![date.clone()])?;
    }
    for place in &wanted.places {
        keep(place, vec![term("place:", place), term("", place)])?;
    }
    for (words, noun) in &wanted.things {
        let mut ways = Vec::from_iter(listed(noun).map(|word| term("", shown(word, language))));
        ways.push(term("", words));
        keep(words, ways)?;
    }
    if wanted.videos {
        terms.push("kind:video".to_string());
    }
    if wanted.best {
        terms.push(BEST.to_string());
    }
    Ok((terms.join(" "), left_out))
}

impl Describer {
    /// What a sentence typed in the address bar asks for.
    pub fn understand(&self, sentence: &str, today: NaiveDate) -> Result<Meaning> {
        let words = json!({ "type": "string", "maxLength": 40 });
        let date = json!({
            "type": "string",
            "pattern": "^[0-9]{4}(-[0-9]{2}(-[0-9]{2})?)?$"
        });
        let list =
            |of: Value, most: usize| json!({ "type": "array", "items": of, "maxItems": most });
        let said = self.ask_plainly(
            &format!(
                "{WHAT_IS_WANTED}\n\n{}\n\nThe sentence: {}",
                calendar(today),
                json!(sentence)
            ),
            json!({
                "wants": { "type": "string", "enum": ["photos", "help"] },
                "people": list(words.clone(), 4),
                "places": list(words.clone(), 3),
                "dates": list(json!({
                    "type": "object",
                    "properties": { "words": words, "from": date, "to": date },
                    "required": ["words", "from", "to"]
                }), 1),
                "things": list(json!({
                    "type": "object",
                    "properties": { "words": words, "noun": words },
                    "required": ["words", "noun"]
                }), 3),
                "only_videos": { "type": "boolean" },
                "best_only": { "type": "boolean" }
            }),
            MANUAL_ROOM,
        )?;
        Ok(meaning_in(sentence, &said))
    }

    /// Which parts of the manual answer a question, told by their titles, the
    /// best first.
    pub fn parts_that_answer(&self, question: &str, titles: &[&str]) -> Result<Vec<usize>> {
        let told: String = titles
            .iter()
            .enumerate()
            .map(|(at, title)| format!("{at}: {title}\n"))
            .collect();
        let said = self.ask_plainly(
            &format!(
                "These are the parts of the manual of rangée, a program that keeps photos:\n\n\
                 {told}\nSomeone asks: {}\n\nGive the numbers of the parts that answer it best, \
                 the best first, {MOST_PARTS} at most.",
                json!(question)
            ),
            json!({ "parts": {
                "type": "array",
                "items": { "type": "integer", "minimum": 0, "maximum": titles.len().saturating_sub(1) },
                "minItems": 1,
                "maxItems": MOST_PARTS
            } }),
            MANUAL_ROOM,
        )?;
        let mut parts: Vec<usize> = Vec::new();
        for part in said["parts"].as_array().into_iter().flatten() {
            if let Some(part) = part.as_u64().map(|part| part as usize)
                && part < titles.len()
                && !parts.contains(&part)
            {
                parts.push(part);
            }
        }
        Ok(parts)
    }

    /// The answer to a question out of parts of the manual, each a title and
    /// its text, and which of these features to open, each a name and what it
    /// is for.
    pub fn answer(
        &self,
        question: &str,
        parts: &[(&str, &str)],
        features: &[(&str, &str)],
    ) -> Result<Answer> {
        let manual: String = parts
            .iter()
            .map(|(title, text)| {
                let text: String = text.chars().take(MOST_OF_A_PART).collect();
                format!("## {title}\n{text}\n\n")
            })
            .collect();
        let told: String = features
            .iter()
            .map(|(name, purpose)| format!("{name}: {purpose}\n"))
            .collect();
        let names: Vec<&str> = features
            .iter()
            .map(|(name, _)| *name)
            .chain(["none"])
            .collect();
        let said = self.ask_plainly(
            &format!(
                "You help people use rangée, a program that keeps photos. Answer the question \
                 with what the manual below says and nothing else: one to three short sentences, \
                 in the language of the question, telling what to press. When the manual does \
                 not answer it, say so in one sentence.\n\nThe manual:\n\n{manual}The question: \
                 {}\n\nAlso choose what the program is to open for them:\n{told}none: nothing of \
                 these",
                json!(question)
            ),
            json!({
                "answer": { "type": "string", "maxLength": LONGEST_ANSWER },
                "open": { "type": "string", "enum": names }
            }),
            MANUAL_ROOM,
        )?;
        let text = said["answer"].as_str().unwrap_or_default().trim();
        if text.is_empty() {
            return Err(Error::Describing("the model gave no answer".to_string()));
        }
        Ok(Answer {
            text: text.to_string(),
            feature: features.iter().position(|(name, _)| said["open"] == *name),
        })
    }

    /// Asks a question whose answer holds these fields, the same each time.
    fn ask_plainly(&self, prompt: &str, fields: Value, room: u32) -> Result<Value> {
        let required: Vec<String> = fields
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, _)| name.clone())
            .collect();
        let answer = self.ask(json!({
            "prompt": prompt,
            "options": { "temperature": 0, "num_ctx": room, "num_predict": 400 },
            "format": { "type": "object", "properties": fields, "required": required }
        }))?;
        answer_in(&answer).map_err(Error::Describing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_is_told_from_words_to_look_for() {
        for text in [
            "photos of Lou in Paris",
            "comment ça marche ?",
            "where is it?",
        ] {
            assert!(is_sentence(text), "{text}");
        }
        for text in [
            "Paris",
            "jardin des plantes",
            "stars:4 label:red Lou Paris dog",
            "",
            "what?",
        ] {
            assert!(!is_sentence(text), "{text}");
        }
    }

    #[test]
    fn what_the_sentence_does_not_say_is_left_out() {
        let said = json!({
            "wants": "photos",
            "people": ["Lou", "Emma"],
            "places": ["Rome", ""],
            "dates": [{ "words": "last summer", "from": "2025-06", "to": "2025-08" }],
            "things": [
                { "words": "red cars", "noun": "car" },
                { "words": "sand", "noun": "sand" }
            ],
            "only_videos": false,
            "best_only": true
        });
        let sentence = "best photos of lou with red cars in Rome";
        assert_eq!(
            meaning_in(sentence, &said),
            Meaning::Photos(Wanted {
                people: vec!["Lou".to_string()],
                places: vec!["Rome".to_string()],
                dates: None,
                things: vec![("red cars".to_string(), "car".to_string())],
                videos: false,
                best: true,
            })
        );
        assert_eq!(
            meaning_in(sentence, &json!({ "wants": "help" })),
            Meaning::Help
        );
    }

    #[test]
    fn the_dates_are_those_of_the_model_or_the_years_written() {
        let dates = |sentence: &str, said: Value| match meaning_in(sentence, &said) {
            Meaning::Photos(wanted) => wanted.dates,
            Meaning::Help => None,
        };
        let pair = |from: &str, to: &str| Some((from.to_string(), to.to_string()));
        let year =
            json!({ "dates": [{ "words": "2024", "from": "2024-01-01", "to": "2024-12-31" }] });
        assert_eq!(dates("Lou in 2024", year), pair("2024", "2024"));
        let nothing = json!({ "dates": [] });
        assert_eq!(dates("Lou in 2024", nothing.clone()), pair("2024", "2024"));
        assert_eq!(
            dates("between 2022 and 2020, 12345 photos", nothing.clone()),
            pair("2020", "2022")
        );
        assert_eq!(dates("Lou at 9999", nothing), None);
    }

    #[test]
    fn the_calendar_names_the_months_that_are_over() {
        let on = |year, month, day| calendar(NaiveDate::from_ymd_opt(year, month, day).unwrap());
        let december = on(2026, 12, 29);
        assert!(december.contains("last month is 2026-11"));
        assert!(december.contains("last summer is 2026-06 to 2026-08"));
        assert!(december.contains("last winter is 2025-12 to 2026-02"));
        let january = on(2026, 1, 31);
        assert!(january.contains("last month is 2025-12"));
        assert!(january.contains("last summer is 2025-06 to 2025-08"));
        assert!(january.contains("last winter is 2024-12 to 2025-02"));
    }
}
