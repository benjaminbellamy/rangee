//! The photo challenge of Wikimedia Commons: each month, themes for which
//! anyone can send photos. It is only read, and nothing is sent.

use crate::news::page;
use crate::{Error, Result};

/// The page that lists the challenges open now, as it is written.
pub const ADDRESS: &str =
    "https://commons.wikimedia.org/w/index.php?title=Commons:Photo_challenge/Submitting&action=raw";
/// Where a user reads about them.
pub const LINK: &str = "https://commons.wikimedia.org/wiki/Commons:Photo_challenge#submitting";

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The themes of a month.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Challenge {
    pub year: i32,
    pub month: u32,
    /// In English, the language of that page.
    pub themes: Vec<String>,
}

pub fn read(address: &str, identity: &str) -> Result<Challenge> {
    latest_in(&page(address, identity)?)
        .ok_or_else(|| Error::News("no photo challenge on its page".to_string()))
}

/// The latest month of the page, which brings in one page for each theme:
/// `{{Commons:Photo challenge/2026 - December - Stacks}}`.
fn latest_in(text: &str) -> Option<Challenge> {
    let mut found: Vec<(i32, u32, String)> = text
        .split("{{Commons:Photo challenge/")
        .skip(1)
        .filter_map(|rest| {
            let (name, _) = rest.split_once("}}")?;
            let mut parts = name.splitn(3, " - ").map(str::trim);
            let year = parts.next()?.parse().ok()?;
            let month = parts.next()?;
            let month = MONTHS.iter().position(|known| *known == month)?;
            let theme = parts.next().filter(|theme| !theme.is_empty())?;
            Some((year, month as u32 + 1, theme.to_string()))
        })
        .collect();
    let (year, month) = found.iter().map(|(year, month, _)| (*year, *month)).max()?;
    found.retain(|known| (known.0, known.1) == (year, month));
    Some(Challenge {
        year,
        month,
        themes: found.into_iter().map(|(_, _, theme)| theme).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_themes_of_the_latest_month_are_read() {
        // As the page was on 2026-12-29.
        let text = "{{Commons:Photo challenge/2026 - December - Stacks}}\n\
                    {{Commons:Photo challenge/2026 - December - Percussion}}";
        let read = latest_in(text).unwrap();
        assert_eq!((read.year, read.month), (2026, 12));
        assert_eq!(read.themes, ["Stacks", "Percussion"]);

        // Around the end of a month, both can be there.
        let text =
            format!("{text}\n{{{{Commons:Photo challenge/2027 - January - Black - white}}}}");
        let read = latest_in(&text).unwrap();
        assert_eq!((read.year, read.month), (2027, 1));
        assert_eq!(read.themes, ["Black - white"]);
    }

    #[test]
    fn a_page_without_a_challenge_tells_none() {
        for text in [
            "",
            "{{Commons:Photo challenge/Header}}",
            "{{Commons:Photo challenge/2026 - ",
        ] {
            assert_eq!(latest_in(text), None, "{text}");
        }
    }
}
