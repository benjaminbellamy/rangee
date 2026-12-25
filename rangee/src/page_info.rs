//! What the right panel tells of a whole page of photos, when none of them
//! is selected.

use std::collections::HashMap;

use gettextrs::{gettext as tr, ngettext};

/// How many cameras, people or albums are named: the panel is not a list
/// of the drive.
const NAMED_AT_MOST: usize = 12;

/// One photo of the page.
#[derive(Debug, Clone, Default)]
pub struct Shown {
    pub key: (String, String),
    /// The day it was taken, when the photo says so.
    pub day: Option<String>,
    pub size: u64,
    pub album: String,
    pub camera: Option<String>,
    pub people: Vec<String>,
}

/// The page: its title, what it holds in words, and the photos shown.
#[derive(Debug, Clone, Default)]
pub struct Page {
    pub title: String,
    pub contents: String,
    pub photos: Vec<Shown>,
}

/// The names, those of the most photos first, one to a line with how many.
fn counted<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for name in names {
        *counts.entry(name).or_default() += 1;
    }
    let mut counts: Vec<(&str, usize)> = counts.into_iter().collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let more = counts.len() > NAMED_AT_MOST;
    let mut lines: Vec<String> = counts
        .into_iter()
        .take(NAMED_AT_MOST)
        .map(|(name, count)| format!("{name} ({count})"))
        .collect();
    if more {
        lines.push("…".to_string());
    }
    lines.join("\n")
}

impl Page {
    /// The lines of the panel, each a name and its value. `rated` tells
    /// whether the user rated a photo, `analysed` whether rangée did.
    pub fn lines(
        &self,
        rated: impl Fn(&(String, String)) -> bool,
        analysed: impl Fn(&(String, String)) -> bool,
    ) -> Vec<(String, String)> {
        let all = self.photos.len();
        let photos = format!("{all} {}", ngettext("photo", "photos", all as u32));
        let of_all = |count: usize| {
            tr("{shown} of {all}")
                .replace("{shown}", &count.to_string())
                .replace("{all}", &photos)
        };
        let mut days: Vec<&str> = self
            .photos
            .iter()
            .filter_map(|photo| photo.day.as_deref())
            .collect();
        days.sort_unstable();
        let taken = match (days.first(), days.last()) {
            (Some(first), Some(last)) if first == last => first.to_string(),
            (Some(first), Some(last)) => format!("{first} → {last}"),
            _ => String::new(),
        };
        let size = self.photos.iter().map(|photo| photo.size).sum();
        let count = |told: &dyn Fn(&(String, String)) -> bool| {
            self.photos.iter().filter(|photo| told(&photo.key)).count()
        };
        [
            (tr("Taken"), taken),
            (
                tr("Size on the drive"),
                gtk::glib::format_size(size).to_string(),
            ),
            (tr("Your rating"), of_all(count(&rated))),
            (tr("Rating by rangée"), of_all(count(&analysed))),
            (
                tr("Albums"),
                counted(self.photos.iter().map(|photo| photo.album.as_str())),
            ),
            (
                tr("Cameras"),
                counted(
                    self.photos
                        .iter()
                        .filter_map(|photo| photo.camera.as_deref()),
                ),
            ),
            (
                tr("People"),
                counted(
                    self.photos
                        .iter()
                        .flat_map(|photo| &photo.people)
                        .map(String::as_str),
                ),
            ),
        ]
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(stem: &str, day: Option<&str>, camera: Option<&str>, people: &[&str]) -> Shown {
        Shown {
            key: ("2026/2026-08 Tour".to_string(), stem.to_string()),
            day: day.map(str::to_string),
            size: 1_000_000,
            album: "2026/2026-08 Tour".to_string(),
            camera: camera.map(str::to_string),
            people: people.iter().map(|name| name.to_string()).collect(),
        }
    }

    #[test]
    fn a_page_tells_its_dates_its_size_and_who_and_what_took_it() {
        let page = Page {
            photos: vec![
                shown("a", Some("2026-08-16"), Some("X-T4"), &["Lou"]),
                shown("b", Some("2026-08-14"), Some("X-T4"), &["Ann", "Lou"]),
                shown("c", None, Some("SM-S926U1"), &[]),
            ],
            ..Page::default()
        };
        let lines = page.lines(|key| key.1 == "a", |_| true);
        let value = |name: &str| {
            let line = lines.iter().find(|(known, _)| known == name);
            line.map(|(_, value)| value.as_str())
        };
        assert_eq!(value("Taken"), Some("2026-08-14 → 2026-08-16"));
        assert_eq!(value("Your rating"), Some("1 of 3 photos"));
        assert_eq!(value("Rating by rangée"), Some("3 of 3 photos"));
        assert_eq!(value("Albums"), Some("2026/2026-08 Tour (3)"));
        assert_eq!(value("Cameras"), Some("X-T4 (2)\nSM-S926U1 (1)"));
        assert_eq!(value("People"), Some("Lou (2)\nAnn (1)"));
    }

    #[test]
    fn what_a_page_does_not_know_is_left_out() {
        let page = Page {
            photos: vec![shown("a", None, None, &[])],
            ..Page::default()
        };
        let names: Vec<String> = page
            .lines(|_| false, |_| false)
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert!(!names.contains(&"Taken".to_string()));
        assert!(!names.contains(&"Cameras".to_string()));
        assert!(!names.contains(&"People".to_string()));
    }

    #[test]
    fn a_long_list_of_names_is_cut_short() {
        let names: Vec<String> = (10..30).map(|number| format!("Name {number}")).collect();
        let told = counted(names.iter().map(String::as_str));
        assert_eq!(told.lines().count(), NAMED_AT_MOST + 1);
        assert_eq!(told.lines().last(), Some("…"));
    }
}
