//! The mark a computer leaves on a drive while it works on it, so that
//! another computer does not work on the same drive at the same time: two
//! at once would write over each other, and the locks of the databases
//! are not to be trusted across a network.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::folder_db::{RANGEE_DIR, write_atomically};
use crate::now_utc;

const FILE_NAME: &str = "IN_USE";

/// Who works on a drive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InUse {
    /// What tells one computer from another, whatever they are called.
    pub computer: String,
    /// What the computer is called, to be told to someone.
    pub name: String,
    /// Since when, as [`now_utc`] writes it.
    pub since: String,
}

fn file(root: &Path) -> PathBuf {
    root.join(RANGEE_DIR).join(FILE_NAME)
}

/// The mark on the drive, or `None` when no computer left one. A mark that
/// is not as Rangée writes it is still one, of a computer unknown: it is
/// for the user to decide what to do about it.
pub fn read(root: &Path) -> Result<Option<InUse>> {
    let path = file(root);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Error::io(&path)(error)),
    };
    let value = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix(' '))
            .unwrap_or_default()
            .to_string()
    };
    Ok(Some(InUse {
        computer: value("computer"),
        name: value("name"),
        since: value("since"),
    }))
}

/// Marks the drive as in use by this computer from now on, over any mark
/// it had: whether to take a drive from another computer is decided before.
pub fn mark(root: &Path, computer: &str, name: &str) -> Result<()> {
    // One line each: a name is one line whatever it holds.
    let name: String = name.chars().filter(|letter| !letter.is_control()).collect();
    write_atomically(
        &file(root),
        &format!("computer {computer}\nname {name}\nsince {}\n", now_utc()),
    )
}

/// Takes the mark of this computer away. The mark of another computer,
/// which took the drive since, stays.
pub fn release(root: &Path, computer: &str) -> Result<()> {
    match read(root)? {
        Some(mark) if mark.computer == computer => {
            let path = file(root);
            fs::remove_file(&path).map_err(Error::io(&path))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drive() -> tempfile::TempDir {
        let drive = tempfile::tempdir().unwrap();
        fs::create_dir(drive.path().join(RANGEE_DIR)).unwrap();
        drive
    }

    #[test]
    fn a_drive_is_marked_while_a_computer_uses_it_and_no_longer_after() {
        let drive = drive();
        assert_eq!(read(drive.path()).unwrap(), None);

        mark(drive.path(), "abc", "laptop\nof Sam").unwrap();
        let found = read(drive.path()).unwrap().unwrap();
        assert_eq!(found.computer, "abc");
        assert_eq!(found.name, "laptopof Sam");
        assert!(found.since.ends_with('Z'), "{}", found.since);

        release(drive.path(), "abc").unwrap();
        assert_eq!(read(drive.path()).unwrap(), None);
        // Releasing a drive that is not marked is nothing.
        release(drive.path(), "abc").unwrap();
    }

    #[test]
    fn a_computer_does_not_take_away_the_mark_of_another() {
        let drive = drive();
        mark(drive.path(), "abc", "laptop").unwrap();
        mark(drive.path(), "xyz", "desktop").unwrap();

        release(drive.path(), "abc").unwrap();
        assert_eq!(read(drive.path()).unwrap().unwrap().computer, "xyz");
    }

    #[test]
    fn a_mark_that_cannot_be_understood_is_the_mark_of_an_unknown_computer() {
        let drive = drive();
        fs::write(file(drive.path()), "something else").unwrap();
        let found = read(drive.path()).unwrap().unwrap();
        assert_eq!((found.computer.as_str(), found.name.as_str()), ("", ""));
    }
}
