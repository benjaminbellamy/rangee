//! When a copy of a library was last synced, and with which other copy: a
//! small file at the root of each.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::folder_db::{RANGEE_DIR, write_atomically};
use crate::identity::Identity;

const FILE_NAME: &str = "SYNCED";

fn file(root: &Path) -> PathBuf {
    root.join(RANGEE_DIR).join(FILE_NAME)
}

/// When the copy at `root` was last synced with each other one, by what
/// tells that one apart. A line that is not as rangée writes it is no date.
fn read(root: &Path) -> Result<BTreeMap<String, String>> {
    let path = file(root);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(text
            .lines()
            .filter_map(|line| line.split_once(' '))
            .map(|(copy, when)| (copy.to_string(), when.to_string()))
            .collect()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(error) => Err(Error::io(&path)(error)),
    }
}

/// Writes on both copies that they were synced at `when`.
pub(crate) fn note(here: &Path, there: &Path, when: &str) -> Result<()> {
    for (root, other) in [(here, there), (there, here)] {
        note_with(root, &[&Identity::of(other)?.copy], when)?;
    }
    Ok(())
}

/// Writes on the copy at `root` that it holds what the `others` did at
/// `when`.
pub(crate) fn note_with(root: &Path, others: &[&str], when: &str) -> Result<()> {
    let mut known = read(root)?;
    for copy in others {
        known.insert(copy.to_string(), when.to_string());
    }
    let lines: String = known
        .iter()
        .map(|(copy, when)| format!("{copy} {when}\n"))
        .collect();
    write_atomically(&file(root), &lines)
}

/// When the copy at `root` was last synced with the one `other` tells
/// apart; `None` when it never was, or before rangée kept it.
pub fn with(root: &Path, other: &str) -> Result<Option<String>> {
    Ok(read(root)?.remove(other))
}
