//! What the right panel tells of a whole page of photos, when none of them
//! is selected.

use rangee_core::drives::{Folder, PhotoKey};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use gettextrs::{gettext as tr, ngettext};

/// How many cameras, people or albums are named: the panel is not a list
/// of the drive.
const NAMED_AT_MOST: usize = 12;

/// One photo of the page.
#[derive(Debug, Clone)]
pub struct Shown {
    pub key: PhotoKey,
    /// The day it was taken, when the photo says so.
    pub day: Option<String>,
    pub size: u64,
    pub album: Folder,
    pub camera: Option<String>,
    pub people: Vec<String>,
}

/// One photo that could have its picture in the panel.
pub struct Candidate {
    /// Its place in the page.
    pub index: u32,
    /// The stars the user gave it, then those rangée did.
    pub stars: (u8, u8),
    /// The group of look-alikes it is part of, if any.
    pub alike: Option<PhotoKey>,
}

/// The places of the photos, the best first: by the stars of the user, then
/// by those of rangée, then as the page has them. Of photos that look alike
/// only the best is among them, the others come after all.
pub fn best(mut candidates: Vec<Candidate>) -> Vec<u32> {
    candidates.sort_by_key(|photo| (Reverse(photo.stars), photo.index));
    let mut groups = HashSet::new();
    let (mut first, others): (Vec<_>, Vec<_>) =
        candidates
            .into_iter()
            .partition(|photo| match &photo.alike {
                Some(group) => groups.insert(group.clone()),
                None => true,
            });
    first.extend(others);
    first.into_iter().map(|photo| photo.index).collect()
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
    /// The first day and the last its photos were taken, of those known.
    fn days(&self) -> Option<(&str, &str)> {
        let days = || self.photos.iter().filter_map(|photo| photo.day.as_deref());
        Some((days().min()?, days().max()?))
    }

    /// The small line under its title as its photos play: when they were
    /// taken, by months to be short, or how many they are when the title
    /// says that already.
    pub fn under_title(&self) -> String {
        let month = |day: &str| day.get(..7).unwrap_or(day).to_string();
        let when = match self.days() {
            None => return self.contents.clone(),
            Some((first, last)) if first == last => first.to_string(),
            Some((first, last)) if month(first) == month(last) => month(first),
            Some((first, last)) => format!("{} – {}", month(first), month(last)),
        };
        match when == self.title {
            true => self.contents.clone(),
            false => when,
        }
    }

    /// The lines of the panel, each a name and its value. `rated` tells
    /// whether the user rated a photo, `analysed` whether rangée did.
    pub fn lines(
        &self,
        rated: impl Fn(&PhotoKey) -> bool,
        analysed: impl Fn(&PhotoKey) -> bool,
    ) -> Vec<(String, String)> {
        let all = self.photos.len();
        let photos = format!("{all} {}", ngettext("photo", "photos", all as u32));
        let of_all = |count: usize| {
            tr("{shown} of {all}")
                .replace("{shown}", &count.to_string())
                .replace("{all}", &photos)
        };
        let taken = match self.days() {
            Some((first, last)) if first == last => first.to_string(),
            Some((first, last)) => format!("{first} → {last}"),
            None => String::new(),
        };
        let size = self.photos.iter().map(|photo| photo.size).sum();
        let count = |told: &dyn Fn(&PhotoKey) -> bool| {
            self.photos.iter().filter(|photo| told(&photo.key)).count()
        };
        [
            (tr("Taken"), taken),
            (
                tr("Size on the drive"),
                gtk::glib::format_size(size).to_string(),
            ),
            (tr("Your rating"), of_all(count(&rated))),
            (tr("Automatic rating"), of_all(count(&analysed))),
            (
                tr("Albums"),
                counted(self.photos.iter().map(|photo| photo.album.path())),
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

    fn folder(path: &str) -> Folder {
        Folder::new(std::path::Path::new("/drive"), path)
    }

    fn shown(stem: &str, day: Option<&str>, camera: Option<&str>, people: &[&str]) -> Shown {
        Shown {
            key: (folder("2026/2026-08 Tour"), stem.to_string()),
            day: day.map(str::to_string),
            size: 1_000_000,
            album: folder("2026/2026-08 Tour"),
            camera: camera.map(str::to_string),
            people: people.iter().map(|name| name.to_string()).collect(),
        }
    }

    #[test]
    fn a_slideshow_says_when_or_how_many_when_the_title_says_when() {
        let page = |title: &str, days: &[Option<&str>]| Page {
            title: title.to_string(),
            contents: "2 photos".to_string(),
            photos: days.iter().map(|day| shown("a", *day, None, &[])).collect(),
        };
        let (early, late) = (Some("2026-08-14"), Some("2026-08-16"));
        let under = |title, days: &[Option<&str>]| page(title, days).under_title();
        assert_eq!(under("Tour", &[late, None, early]), "2026-08");
        assert_eq!(
            under("Tour", &[Some("2026-09-01"), early]),
            "2026-08 – 2026-09"
        );
        assert_eq!(under("Tour", &[early, early]), "2026-08-14");
        assert_eq!(under("2026-08-14", &[early, early]), "2 photos");
        assert_eq!(under("Tour", &[None]), "2 photos");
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
        assert_eq!(value("Automatic rating"), Some("3 of 3 photos"));
        assert_eq!(value("Albums"), Some("2026/2026-08 Tour (3)"));
        assert_eq!(value("Cameras"), Some("X-T4 (2)\nSM-S926U1 (1)"));
        assert_eq!(value("People"), Some("Lou (2)\nAnn (1)"));
    }

    fn candidate(index: u32, stars: (u8, u8), alike: Option<&str>) -> Candidate {
        Candidate {
            index,
            stars,
            alike: alike.map(|group| (folder("Tour"), group.to_string())),
        }
    }

    #[test]
    fn the_best_photos_are_those_the_user_then_rangee_rates_highest() {
        let photos = vec![
            candidate(0, (0, 2), None),
            candidate(1, (0, 5), None),
            candidate(2, (1, 1), None),
            candidate(3, (0, 5), None),
        ];
        assert_eq!(best(photos), [2, 1, 3, 0]);
    }

    #[test]
    fn look_alikes_of_a_better_photo_come_last() {
        let photos = vec![
            candidate(0, (0, 3), Some("a")),
            candidate(1, (0, 4), Some("a")),
            candidate(2, (0, 1), Some("b")),
            candidate(3, (0, 2), None),
        ];
        assert_eq!(best(photos), [1, 3, 2, 0]);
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
