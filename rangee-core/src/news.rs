//! Messages from the website of rangée: a new version, something important,
//! some news. They are read from one file, and nothing is sent.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use chrono::{DateTime, NaiveDate, Utc};
use serde_json::Value;

use crate::{Error, Result};

const TIMEOUT: Duration = Duration::from_secs(20);
/// The most read of the file, in bytes.
const LARGEST: u64 = 256 * 1024;
/// The language all messages are written in.
const ALWAYS: &str = "en";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Version,
    Important,
    News,
}

/// A text in several languages, English at least.
#[derive(Debug, Clone, PartialEq)]
pub struct Words(HashMap<String, String>);

impl Words {
    /// In this language, or in English when it was not written in it.
    pub fn said_in(&self, language: &str) -> &str {
        self.0.get(language).unwrap_or(&self.0[ALWAYS])
    }

    pub fn is_in(&self, language: &str) -> bool {
        self.0.contains_key(language)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct News {
    /// Tells it from all others, for it to be shown once.
    pub id: String,
    /// When it was written.
    pub date: DateTime<Utc>,
    pub kind: Kind,
    pub title: Words,
    pub text: Words,
    /// A page to open, on a secure address.
    pub link: Option<String>,
    /// The last day it is shown.
    until: Option<NaiveDate>,
    /// Only older versions than this one show it.
    below: Option<Vec<u64>>,
}

impl News {
    /// Tells whether it is for this version of rangée, on this day.
    pub fn is_for(&self, version: &str, today: NaiveDate) -> Result<bool> {
        let version = numbers(version)?;
        Ok(self.until.is_none_or(|until| today <= until)
            && self.below.as_ref().is_none_or(|below| version < *below))
    }
}

/// Reads the messages at this address. `identity` names the application, as
/// all programs that read a page do.
pub fn read(address: &str, identity: &str) -> Result<Vec<News>> {
    news_in(&page(address, identity)?)
}

/// The text at this address.
pub(crate) fn page(address: &str, identity: &str) -> Result<String> {
    let failed = |error: ureq::Error| Error::News(error.to_string());
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .user_agent(identity)
        .timeout_global(Some(TIMEOUT))
        // Being sent elsewhere must not make the messages any less safe.
        .https_only(address.starts_with("https://"))
        .build()
        .into();
    let mut answer = agent.get(address).call().map_err(failed)?;
    answer
        .body_mut()
        .with_config()
        .limit(LARGEST)
        .read_to_string()
        .map_err(failed)
}

/// The messages this file holds.
pub fn news_in(text: &str) -> Result<Vec<News>> {
    let file: Value = serde_json::from_str(text).map_err(|error| Error::News(error.to_string()))?;
    let list = file["messages"].as_array();
    let list = list.ok_or_else(|| Error::News("no list of messages".to_string()))?;
    let news = list.iter().map(one).collect::<Result<Vec<News>>>()?;
    let mut ids = HashSet::new();
    match news.iter().find(|news| !ids.insert(&news.id)) {
        Some(again) => Err(Error::News(format!("two messages are {:?}", again.id))),
        None => Ok(news),
    }
}

fn one(message: &Value) -> Result<News> {
    let id = message["id"].as_str().filter(|id| !id.is_empty());
    let id = id.ok_or_else(|| Error::News("a message without an id".to_string()))?;
    let wrong = |what: &str| Error::News(format!("message {id:?}: {what}"));
    let words = |name: &str| {
        let texts = message[name].as_object();
        let texts = texts.and_then(|texts| {
            let text = |(language, text): (&String, &Value)| {
                Some((language.clone(), text.as_str()?.to_string()))
            };
            texts.iter().map(text).collect::<Option<HashMap<_, _>>>()
        });
        texts
            .filter(|texts| texts.contains_key(ALWAYS))
            .map(Words)
            .ok_or_else(|| wrong(&format!("no {name} in English, or not a text")))
    };
    let maybe = |name: &str| match &message[name] {
        Value::Null => Ok(None),
        Value::String(text) => Ok(Some(text.as_str())),
        _ => Err(wrong(&format!("{name} is not a text"))),
    };
    let date = maybe("date")?.and_then(|date| DateTime::parse_from_rfc3339(date).ok());
    let date = date.ok_or_else(|| wrong("no date, or not a date and time"))?;
    let link = maybe("link")?;
    if link.is_some_and(|link| !link.starts_with("https://")) {
        return Err(wrong("its link does not start with https://"));
    }
    let until = maybe("until")?
        .map(|day| day.parse().map_err(|_| wrong("until is not a day")))
        .transpose()?;
    Ok(News {
        kind: match maybe("kind")? {
            Some("version") => Kind::Version,
            Some("important") => Kind::Important,
            // A later version of rangée may know other kinds.
            _ => Kind::News,
        },
        title: words("title")?,
        text: words("text")?,
        link: link.map(str::to_string),
        until,
        below: maybe("below")?.map(numbers).transpose()?,
        date: date.to_utc(),
        id: id.to_string(),
    })
}

/// The numbers of a version, to be compared: 0.10.0 comes after 0.9.0.
fn numbers(version: &str) -> Result<Vec<u64>> {
    let number = |part: &str| {
        let wrong = |_| Error::News(format!("{version:?} is not a version"));
        part.parse().map_err(wrong)
    };
    version.split('.').map(number).collect()
}
