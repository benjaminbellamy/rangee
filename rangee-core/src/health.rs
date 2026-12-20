//! What a drive says of its own health, what in it is worth a warning, and
//! the record of it kept on the drive.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::folder_db::RANGEE_DIR;
use crate::{Error, Result};

/// What a drive reports about itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Health {
    /// The drive's own verdict: it expects to fail.
    pub failing: bool,
    /// How many areas of the drive are damaged.
    pub bad_sectors: i64,
    /// How many of its measures are beyond their limit now.
    pub failing_attributes: i32,
    /// How many were beyond their limit at some time.
    pub failed_in_the_past: i32,
    /// In degrees Celsius, when the drive tells.
    pub temperature: Option<f64>,
    pub powered_on_hours: u64,
    /// The result of the last test the drive ran on itself, as the system
    /// names it: `success`, `aborted`, `error_read`…
    pub self_test: String,
}

/// Something in the health of a drive that the user should be told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Worry {
    /// The drive says it is failing.
    Failing,
    /// There are more damaged areas than at the previous check.
    MoreBadSectors { before: i64, now: i64 },
    /// Measures are beyond their limit.
    AttributesFailing(i32),
    /// The last test the drive ran on itself found a fault.
    SelfTestFailed(String),
}

/// What is worth a warning in `health`. Damaged areas are one only when
/// their number went up since `previous`: a drive can live long with a few.
pub fn worries(health: &Health, previous: Option<&Health>) -> Vec<Worry> {
    let mut worries = Vec::new();
    if health.failing {
        worries.push(Worry::Failing);
    }
    if let Some(previous) = previous
        && health.bad_sectors > previous.bad_sectors
    {
        worries.push(Worry::MoreBadSectors {
            before: previous.bad_sectors,
            now: health.bad_sectors,
        });
    }
    if health.failing_attributes > 0 {
        worries.push(Worry::AttributesFailing(health.failing_attributes));
    }
    if health.self_test == "fatal" || health.self_test.starts_with("error") {
        worries.push(Worry::SelfTestFailed(health.self_test.clone()));
    }
    worries
}

fn record_file(root: &Path) -> PathBuf {
    root.join(RANGEE_DIR).join("health")
}

/// One line of the record: when, then what does not change by the hour.
fn line(when: &str, health: &Health) -> String {
    format!(
        "{when}\t{}\t{}\t{}\t{}\t{}\n",
        u8::from(health.failing),
        health.bad_sectors,
        health.failing_attributes,
        health.failed_in_the_past,
        health.self_test
    )
}

fn parse(root: &Path, text: &str) -> Result<Health> {
    let bad = || Error::BadValue {
        path: record_file(root),
        value: text.to_string(),
    };
    let fields: Vec<&str> = text.split('\t').collect();
    let [
        _,
        failing,
        bad_sectors,
        failing_attributes,
        failed_in_the_past,
        self_test,
    ] = fields[..]
    else {
        return Err(bad());
    };
    Ok(Health {
        failing: failing == "1",
        bad_sectors: bad_sectors.parse().map_err(|_| bad())?,
        failing_attributes: failing_attributes.parse().map_err(|_| bad())?,
        failed_in_the_past: failed_in_the_past.parse().map_err(|_| bad())?,
        temperature: None,
        powered_on_hours: 0,
        self_test: self_test.to_string(),
    })
}

/// The health last recorded on the drive, if any was. Temperature and hours
/// are not kept: they change at every check and tell nothing over time.
pub fn last_recorded(root: &Path) -> Result<Option<Health>> {
    let path = record_file(root);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Error::io(&path)(error)),
    };
    text.lines()
        .last()
        .map(|last| parse(root, last))
        .transpose()
}

/// Compares `health` with what was recorded on the drive last time, records
/// it, and returns what in it is worth a warning.
pub fn check(root: &Path, when: &str, health: &Health) -> Result<Vec<Worry>> {
    let previous = last_recorded(root)?;
    let worries = worries(health, previous.as_ref());
    record(root, when, health, previous.as_ref())?;
    Ok(worries)
}

/// Adds `health` to the record kept on the drive, unless it says the same as
/// `last`, its last line: the record then reads as the list of what changed,
/// and when.
fn record(root: &Path, when: &str, health: &Health, last: Option<&Health>) -> Result<()> {
    let kept = Health {
        temperature: None,
        powered_on_hours: 0,
        ..health.clone()
    };
    if last == Some(&kept) {
        return Ok(());
    }
    let path = record_file(root);
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(Error::io(&path))?;
    file.write_all(line(when, health).as_bytes())
        .map_err(Error::io(&path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn healthy() -> Health {
        Health {
            failing: false,
            bad_sectors: 0,
            failing_attributes: 0,
            failed_in_the_past: 0,
            temperature: Some(36.0),
            powered_on_hours: 34,
            self_test: "success".to_string(),
        }
    }

    #[test]
    fn a_healthy_drive_is_no_worry() {
        assert!(worries(&healthy(), None).is_empty());
        assert!(worries(&healthy(), Some(&healthy())).is_empty());
    }

    #[test]
    fn damaged_areas_worry_only_when_there_are_more() {
        let damaged = Health {
            bad_sectors: 8,
            ..healthy()
        };
        // Seen for the first time, or unchanged: shown, not warned about.
        assert!(worries(&damaged, None).is_empty());
        assert!(worries(&damaged, Some(&damaged)).is_empty());
        assert_eq!(
            worries(&damaged, Some(&healthy())),
            [Worry::MoreBadSectors { before: 0, now: 8 }]
        );
    }

    #[test]
    fn a_failing_drive_says_everything_that_is_wrong() {
        let failing = Health {
            failing: true,
            failing_attributes: 2,
            self_test: "error_read".to_string(),
            ..healthy()
        };
        assert_eq!(
            worries(&failing, None),
            [
                Worry::Failing,
                Worry::AttributesFailing(2),
                Worry::SelfTestFailed("error_read".to_string())
            ]
        );
        // A test that was stopped found nothing wrong.
        let stopped = Health {
            self_test: "aborted".to_string(),
            ..healthy()
        };
        assert!(worries(&stopped, None).is_empty());
    }

    #[test]
    fn the_record_keeps_what_changed_and_gives_the_last_back() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(RANGEE_DIR)).unwrap();
        assert_eq!(last_recorded(dir.path()).unwrap(), None);

        assert!(
            check(dir.path(), "2026-12-19T10:00:00Z", &healthy())
                .unwrap()
                .is_empty()
        );
        // An hour later the drive is warmer and older, nothing else.
        let later = Health {
            temperature: Some(41.0),
            powered_on_hours: 35,
            ..healthy()
        };
        assert!(
            check(dir.path(), "2026-12-19T11:00:00Z", &later)
                .unwrap()
                .is_empty()
        );
        let damaged = Health {
            bad_sectors: 8,
            ..later
        };
        // More damaged areas than recorded: said once, when it is recorded.
        assert_eq!(
            check(dir.path(), "2026-12-19T12:00:00Z", &damaged).unwrap(),
            [Worry::MoreBadSectors { before: 0, now: 8 }]
        );
        assert!(
            check(dir.path(), "2026-12-19T13:00:00Z", &damaged)
                .unwrap()
                .is_empty()
        );

        let text = fs::read_to_string(dir.path().join(RANGEE_DIR).join("health")).unwrap();
        assert_eq!(
            text,
            "2026-12-19T10:00:00Z\t0\t0\t0\t0\tsuccess\n\
             2026-12-19T12:00:00Z\t0\t8\t0\t0\tsuccess\n"
        );
        assert_eq!(last_recorded(dir.path()).unwrap().unwrap().bad_sectors, 8);
    }

    #[test]
    fn a_record_that_cannot_be_read_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(RANGEE_DIR)).unwrap();
        fs::write(dir.path().join(RANGEE_DIR).join("health"), "nonsense\n").unwrap();
        assert!(last_recorded(dir.path()).is_err());
    }
}
