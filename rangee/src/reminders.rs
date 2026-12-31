//! When to remind of what was left aside: a copy or a backup that photos
//! have long been waiting for, a drive with little room left, an album long
//! shared by a link. The day each wait began is kept on this computer.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use chrono::{Months, NaiveDate};
use gtk::glib;
use serde_json::{Value, json};

/// After how many months a copy or a backup is late: the choices, and the
/// one until the user chooses.
pub const DELAYS: [u32; 3] = [1, 3, 6];
pub const USUAL_DELAY: u32 = DELAYS[0];

/// After how many months without a change an album shared by a link is told
/// of: whoever has the link still sees it.
pub const SHARED_LONG: u32 = 6;

/// A drive is nearly full with less than one part in this many left.
const FULL_PART: u64 = 20;

pub fn nearly_full(total: u64, free: u64) -> bool {
    total > 0 && free < total / FULL_PART
}

/// The day each wait began, by what is waited for: the last day it was seen
/// with nothing to do, or the day the user removed its reminder.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reminders {
    since: BTreeMap<String, NaiveDate>,
    changed: bool,
}

impl Reminders {
    pub fn read(path: &Path) -> io::Result<Reminders> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Reminders::default());
            }
            Err(error) => return Err(error),
        };
        Reminders::from_text(&text).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{} is damaged", path.display()),
            )
        })
    }

    fn from_text(text: &str) -> Option<Reminders> {
        let kept: Value = serde_json::from_str(text).ok()?;
        let since = kept.as_object()?.iter().map(|(what, day)| {
            let day = day.as_str()?.parse().ok()?;
            Some((what.clone(), day))
        });
        Some(Reminders {
            since: since.collect::<Option<_>>()?,
            changed: false,
        })
    }

    /// Written only when something changed: this is asked often.
    pub fn keep(&mut self, path: &Path) -> io::Result<()> {
        if !self.changed {
            return Ok(());
        }
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let days: BTreeMap<_, _> = self
            .since
            .iter()
            .map(|(what, day)| (what, day.to_string()))
            .collect();
        glib::file_set_contents(path, json!(days).to_string().as_bytes())
            .map_err(io::Error::other)?;
        self.changed = false;
        Ok(())
    }

    /// The wait for this begins, or begins again, that day.
    pub fn begin(&mut self, what: &str, day: NaiveDate) {
        self.changed |= self.since.insert(what.to_string(), day) != Some(day);
    }

    /// Whether `waiting` photos have been waiting for more than `months`.
    /// `done` is the day of the last backup or sync, if it is known.
    pub fn is_late(
        &mut self,
        what: &str,
        waiting: usize,
        done: Option<NaiveDate>,
        today: NaiveDate,
        months: u32,
    ) -> bool {
        if waiting == 0 {
            self.begin(what, today);
            return false;
        }
        let since = self.since.get(what).copied().max(done).unwrap_or(today);
        self.begin(what, since);
        since + Months::new(months) <= today
    }

    /// Whether an album shared by a link was left so for long: since it last
    /// `changed`, or since its reminder was removed.
    pub fn is_long_shared(&self, what: &str, changed: NaiveDate, today: NaiveDate) -> bool {
        let since = self.since.get(what).copied().max(Some(changed));
        since.is_some_and(|since| since + Months::new(SHARED_LONG) <= today)
    }

    /// Whether what goes on, such as a drive with little room left, is to be
    /// told of: at once, then `months` after its reminder was removed.
    pub fn is_due(&mut self, what: &str, goes_on: bool, today: NaiveDate, months: u32) -> bool {
        if !goes_on {
            self.changed |= self.since.remove(what).is_some();
            return false;
        }
        self.since
            .get(what)
            .is_none_or(|removed| *removed + Months::new(months) <= today)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    #[test]
    fn a_backup_is_late_a_month_after_the_last_one_when_photos_wait() {
        let mut reminders = Reminders::default();
        let done = Some(day("2026-11-20"));
        let mut late = |waiting, today| reminders.is_late("s3", waiting, done, day(today), 1);
        assert!(!late(4, "2026-12-19"));
        assert!(late(4, "2026-12-20"));
        // Nothing to send that day: photos that come later wait from then on.
        assert!(!late(0, "2026-12-28"));
        assert!(!late(2, "2027-01-27"));
        assert!(late(2, "2027-01-28"));
    }

    #[test]
    fn what_was_never_backed_up_waits_from_the_day_it_is_first_seen() {
        let mut reminders = Reminders::default();
        assert!(!reminders.is_late("s3", 4, None, day("2026-12-28"), 3));
        assert!(!reminders.is_late("s3", 4, None, day("2027-03-27"), 3));
        assert!(reminders.is_late("s3", 4, None, day("2027-03-28"), 3));
        // A shorter delay chosen meanwhile counts at once.
        assert!(reminders.is_late("s3", 4, None, day("2027-02-01"), 1));
    }

    #[test]
    fn a_removed_reminder_comes_back_after_the_delay() {
        let mut reminders = Reminders::default();
        let done = Some(day("2026-06-01"));
        assert!(reminders.is_late("s3", 4, done, day("2026-12-28"), 1));
        reminders.begin("s3", day("2026-12-28"));
        assert!(!reminders.is_late("s3", 4, done, day("2026-12-29"), 1));
        assert!(reminders.is_late("s3", 4, done, day("2027-01-28"), 1));

        assert!(reminders.is_due("disk", true, day("2026-12-28"), 1));
        reminders.begin("disk", day("2026-12-28"));
        assert!(!reminders.is_due("disk", true, day("2027-01-27"), 1));
        assert!(reminders.is_due("disk", true, day("2027-01-28"), 1));
        // Emptied, then full again: this is new.
        reminders.begin("disk", day("2027-01-28"));
        assert!(!reminders.is_due("disk", false, day("2027-01-29"), 1));
        assert!(reminders.is_due("disk", true, day("2027-01-30"), 1));
    }

    #[test]
    fn an_album_left_shared_for_six_months_is_told_of() {
        let mut reminders = Reminders::default();
        let june = day("2026-06-10");
        assert!(!reminders.is_long_shared("link a", june, day("2026-12-09")));
        assert!(reminders.is_long_shared("link a", june, day("2026-12-10")));
        // Its reminder was removed: it comes back as long after.
        reminders.begin("link a", day("2026-12-11"));
        assert!(!reminders.is_long_shared("link a", june, day("2027-06-10")));
        assert!(reminders.is_long_shared("link a", june, day("2027-06-11")));
        // Updated since, it is not forgotten.
        assert!(!reminders.is_long_shared("link a", day("2027-05-01"), day("2027-06-11")));
    }

    #[test]
    fn a_drive_is_nearly_full_under_five_percent() {
        assert!(nearly_full(1000, 49));
        assert!(!nearly_full(1000, 50));
        assert!(!nearly_full(0, 0));
    }

    #[test]
    fn the_days_are_read_as_they_were_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rangee").join("reminders");
        let mut reminders = Reminders::read(&path).unwrap();
        assert_eq!(reminders, Reminders::default());
        reminders.keep(&path).unwrap();
        assert!(!path.exists());
        reminders.begin("a \"disk\"", day("2026-12-28"));
        reminders.keep(&path).unwrap();
        assert_eq!(Reminders::read(&path).unwrap(), reminders);

        fs::write(&path, "{\"a\": 3}").unwrap();
        let error = Reminders::read(&path).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }
}
