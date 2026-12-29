//! Which messages of the website were told on this computer, and when they
//! were last looked for.

use std::fs;
use std::io;
use std::path::Path;

use chrono::{DateTime, TimeDelta, Utc};
use gtk::glib;
use rangee_core::news::News;
use serde_json::{Value, json};

pub const ADDRESS: &str = "https://rangee.benjaminbellamy.fr/messages.json";

const BETWEEN_LOOKS: TimeDelta = TimeDelta::days(1);

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Known {
    looked: Option<DateTime<Utc>>,
    /// Those told, by their id: deleted, they do not come back.
    told: Vec<String>,
}

impl Known {
    pub fn read(path: &Path) -> io::Result<Known> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Known::default()),
            Err(error) => return Err(error),
        };
        from_text(&text).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{} is damaged", path.display()),
            )
        })
    }

    pub fn keep(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let looked = self.looked.map(|looked| looked.timestamp());
        let text = json!({ "looked": looked, "told": self.told }).to_string();
        glib::file_set_contents(path, text.as_bytes()).map_err(io::Error::other)
    }

    /// Tells whether it is time to look again. A clock that was put back
    /// does not stop it.
    pub fn is_due(&self, now: DateTime<Utc>) -> bool {
        self.looked
            .is_none_or(|looked| looked > now || now - looked >= BETWEEN_LOOKS)
    }

    /// Tells whether the message of that id, just read, was not told before.
    pub fn is_new(&mut self, id: &str, now: DateTime<Utc>) -> bool {
        self.looked = Some(now);
        let new = !self.told.iter().any(|told| told == id);
        if new {
            self.told.push(id.to_string());
        }
        new
    }

    /// Takes what was just read, and gives what is to be told of it: what is
    /// for this version, on this day, and was not told before.
    pub fn take(
        &mut self,
        read: Vec<News>,
        version: &str,
        now: DateTime<Utc>,
    ) -> rangee_core::Result<Vec<News>> {
        let today = now.with_timezone(&chrono::Local).date_naive();
        let mut new = Vec::new();
        for news in read {
            if news.is_for(version, today)? && !self.told.contains(&news.id) {
                self.told.push(news.id.clone());
                new.push(news);
            }
        }
        self.looked = Some(now);
        Ok(new)
    }
}

fn from_text(text: &str) -> Option<Known> {
    let known: Value = serde_json::from_str(text).ok()?;
    let looked = match known.get("looked")? {
        Value::Null => None,
        looked => Some(DateTime::from_timestamp(looked.as_i64()?, 0)?),
    };
    let told = known.get("told")?.as_array()?.iter();
    let told = told.map(|id| id.as_str().map(str::to_string));
    Some(Known {
        looked,
        told: told.collect::<Option<_>>()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hours: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + hours * 3600, 0).unwrap()
    }

    fn news(ids: &[&str]) -> Vec<News> {
        let one = |id: &&str| json!({ "id": id, "date": "2026-12-29T00:10:00Z", "title": { "en": "T" }, "text": { "en": "t" } });
        let messages: Vec<Value> = ids.iter().map(one).collect();
        rangee_core::news::news_in(&json!({ "messages": messages }).to_string()).unwrap()
    }

    fn ids(news: &[News]) -> Vec<&str> {
        news.iter().map(|news| news.id.as_str()).collect()
    }

    #[test]
    fn a_message_is_told_once_even_after_rangee_was_closed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rangee").join("news");
        let mut known = Known::read(&path).unwrap();
        assert_eq!(
            ids(&known.take(news(&["a"]), "0.1.0", at(0)).unwrap()),
            ["a"]
        );
        known.keep(&path).unwrap();

        let mut known = Known::read(&path).unwrap();
        let new = known.take(news(&["a", "b"]), "0.1.0", at(24)).unwrap();
        assert_eq!(ids(&new), ["b"]);

        fs::write(&path, "{}").unwrap();
        let error = Known::read(&path).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn a_message_for_others_may_be_told_later() {
        let mut later = json!({ "id": "a", "date": "2026-12-29T00:10:00Z", "title": { "en": "T" }, "text": { "en": "t" } });
        later["below"] = json!("0.1.0");
        let text = json!({ "messages": [later] }).to_string();
        let read = rangee_core::news::news_in(&text).unwrap();
        let mut known = Known::default();
        assert!(known.take(read, "0.1.0", at(0)).unwrap().is_empty());
        assert_eq!(known.told, Vec::<String>::new());
    }

    #[test]
    fn a_challenge_is_told_once() {
        let mut known = Known::default();
        assert!(known.is_new("2026-12", at(0)));
        assert!(!known.is_due(at(1)));
        assert!(!known.is_new("2026-12", at(24)));
        assert!(known.is_new("2027-01", at(48)));
    }

    #[test]
    fn they_are_looked_for_once_a_day() {
        let mut known = Known::default();
        assert!(known.is_due(at(0)));
        known.take(Vec::new(), "0.1.0", at(0)).unwrap();
        assert!(!known.is_due(at(23)));
        assert!(known.is_due(at(24)));
        assert!(known.is_due(at(-1)));
    }
}
