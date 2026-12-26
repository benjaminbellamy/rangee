//! Which albums a copy of a library holds, when it does not hold them all:
//! a small file at the root of the copy. A copy without it holds
//! everything.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::folder_db::{RANGEE_DIR, write_atomically};

const FILE_NAME: &str = "ALBUMS";

/// The choice of what a copy holds. An album it says nothing of is not to
/// be brought there; one the copy holds all the same was made there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeptAlbums {
    /// The albums the copy holds.
    pub kept: BTreeSet<String>,
    /// Those it is to hold no longer, as long as something of them is
    /// there.
    pub leaving: BTreeSet<String>,
    /// Whether it holds the photos filed by day, without an album.
    pub days: bool,
    /// Whether those it has are to leave it.
    pub days_leaving: bool,
}

fn file(root: &Path) -> PathBuf {
    root.join(RANGEE_DIR).join(FILE_NAME)
}

impl KeptAlbums {
    /// The choice written on the copy, or `None` when it holds everything.
    pub fn read(root: &Path) -> Result<Option<KeptAlbums>> {
        let path = file(root);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(Error::io(&path)(error)),
        };
        let mut choice = KeptAlbums::default();
        for line in text.lines() {
            match line.split_once(' ') {
                Some(("keep", name)) => {
                    choice.kept.insert(name.to_string());
                }
                Some(("leave", name)) => {
                    choice.leaving.insert(name.to_string());
                }
                None if line == "days" => choice.days = true,
                None if line == "days-leave" => choice.days_leaving = true,
                // Guessing could fill the copy, or empty it.
                _ => {
                    return Err(Error::BadValue {
                        path,
                        value: line.to_string(),
                    });
                }
            }
        }
        Ok(Some(choice))
    }

    pub fn write(&self, root: &Path) -> Result<()> {
        let mut text = String::new();
        for (word, on) in [("days", self.days), ("days-leave", self.days_leaving)] {
            if on {
                text.push_str(&format!("{word}\n"));
            }
        }
        for (word, names) in [("keep", &self.kept), ("leave", &self.leaving)] {
            for name in names {
                text.push_str(&format!("{word} {name}\n"));
            }
        }
        write_atomically(&file(root), &text)
    }

    /// Makes the copy hold everything, albums to come included.
    pub(crate) fn hold_everything(root: &Path) -> Result<()> {
        let path = file(root);
        match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(Error::io(&path)(error)),
            _ => Ok(()),
        }
    }

    /// Follows an album that was given another name.
    pub(crate) fn rename(&mut self, from: &str, to: &str) {
        for names in [&mut self.kept, &mut self.leaving] {
            if names.remove(from) {
                names.insert(to.to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_copy() -> tempfile::TempDir {
        let copy = tempfile::tempdir().unwrap();
        fs::create_dir(copy.path().join(RANGEE_DIR)).unwrap();
        copy
    }

    #[test]
    fn a_copy_holds_everything_until_albums_are_chosen() {
        let copy = a_copy();
        assert_eq!(KeptAlbums::read(copy.path()).unwrap(), None);
        let choice = KeptAlbums {
            kept: ["On tour".to_string(), "Noël".to_string()].into(),
            leaving: ["leave me".to_string()].into(),
            days: true,
            days_leaving: true,
        };
        choice.write(copy.path()).unwrap();
        assert_eq!(KeptAlbums::read(copy.path()).unwrap(), Some(choice));
        // Choosing nothing is a choice: it is not holding everything.
        KeptAlbums::default().write(copy.path()).unwrap();
        assert_eq!(
            KeptAlbums::read(copy.path()).unwrap(),
            Some(KeptAlbums::default())
        );
    }

    #[test]
    fn a_choice_that_cannot_be_understood_is_refused() {
        let copy = a_copy();
        fs::write(file(copy.path()), "keep Tour\nsomething\n").unwrap();
        assert!(matches!(
            KeptAlbums::read(copy.path()),
            Err(Error::BadValue { .. })
        ));
    }
}
