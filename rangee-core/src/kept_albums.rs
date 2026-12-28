//! Which albums a copy of a library holds: a small file at the root of the
//! copy. A copy without it holds everything.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::backup::Albums;
use crate::error::{Error, Result};
use crate::folder_db::{RANGEE_DIR, write_atomically};

const FILE_NAME: &str = "ALBUMS";

/// The choice of what a copy holds. An album that is there without being
/// chosen, nor leaving, was made there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeptAlbums {
    pub albums: Albums,
    /// Those it is to hold no longer, as long as something of them is
    /// there. `None` stands for the photos filed by day, without an album.
    pub leaving: BTreeSet<Option<String>>,
    /// Whether those that come wait for the room of those that leave.
    pub(crate) waiting: bool,
}

fn file(root: &Path) -> PathBuf {
    root.join(RANGEE_DIR).join(FILE_NAME)
}

impl KeptAlbums {
    pub fn new(albums: Albums, leaving: BTreeSet<Option<String>>) -> KeptAlbums {
        KeptAlbums {
            albums,
            leaving,
            waiting: false,
        }
    }

    /// Whether the copy is to hold everything, albums to come included.
    pub fn is_whole(&self) -> bool {
        self.albums.by_default
            && self.albums.said.values().all(|copied| *copied)
            && self.leaving.is_empty()
    }

    /// The choice written on the copy.
    pub fn read(root: &Path) -> Result<KeptAlbums> {
        let path = file(root);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(KeptAlbums::new(Albums::all(), BTreeSet::new()));
            }
            Err(error) => return Err(Error::io(&path)(error)),
        };
        let mut choice = KeptAlbums::default();
        for line in text.lines() {
            let (word, name) = match line.split_once(' ') {
                Some((word, name)) => (word, Some(name)),
                None => (line, None),
            };
            match (word, name) {
                ("default", None) => choice.albums.by_default = true,
                ("wait", None) => choice.waiting = true,
                ("keep", Some(_)) | ("days", None) => choice.albums.say(name, Some(true)),
                ("skip", Some(_)) | ("days-skip", None) => choice.albums.say(name, Some(false)),
                ("leave", Some(_)) | ("days-leave", None) => {
                    choice.leaving.insert(name.map(str::to_string));
                }
                // Guessing could fill the copy, or empty it.
                _ => {
                    return Err(Error::BadValue {
                        path,
                        value: line.to_string(),
                    });
                }
            }
        }
        Ok(choice)
    }

    pub fn write(&self, root: &Path) -> Result<()> {
        let mut text = String::new();
        for (word, on) in [("default", self.albums.by_default), ("wait", self.waiting)] {
            if on {
                text.push_str(&format!("{word}\n"));
            }
        }
        let said = self.albums.said.iter().map(|(name, copied)| match copied {
            true => ("keep", "days", name),
            false => ("skip", "days-skip", name),
        });
        let leaving = self
            .leaving
            .iter()
            .map(|name| ("leave", "days-leave", name));
        for (album, days, name) in said.chain(leaving) {
            text.push_str(&match name {
                Some(name) => format!("{album} {name}\n"),
                None => format!("{days}\n"),
            });
        }
        write_atomically(&file(root), &text)
    }

    /// Follows an album that was given another name.
    pub(crate) fn rename(&mut self, from: &str, to: &str) {
        let (from, to) = (Some(from.to_string()), Some(to.to_string()));
        if let Some(copied) = self.albums.said.remove(&from) {
            self.albums.said.insert(to.clone(), copied);
        }
        if self.leaving.remove(&from) {
            self.leaving.insert(to);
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

    fn album(name: &str) -> Option<String> {
        Some(name.to_string())
    }

    #[test]
    fn a_copy_holds_everything_until_albums_are_chosen() {
        let copy = a_copy();
        assert!(KeptAlbums::read(copy.path()).unwrap().is_whole());
        for by_default in [false, true] {
            let choice = KeptAlbums {
                albums: Albums {
                    by_default,
                    said: [
                        (album("On tour"), true),
                        (album("Noël"), false),
                        (None, true),
                    ]
                    .into(),
                },
                leaving: [album("leave me"), None].into(),
                waiting: true,
            };
            choice.write(copy.path()).unwrap();
            assert_eq!(KeptAlbums::read(copy.path()).unwrap(), choice);
        }
        // Choosing nothing is a choice: it is not holding everything.
        KeptAlbums::default().write(copy.path()).unwrap();
        let none = KeptAlbums::read(copy.path()).unwrap();
        assert_eq!(none, KeptAlbums::default());
        assert!(!none.is_whole());
    }

    #[test]
    fn a_copy_is_whole_when_no_album_is_left_out() {
        let mut choice = KeptAlbums::new(Albums::all(), BTreeSet::new());
        choice.albums.say(Some("Tour"), Some(true));
        assert!(choice.is_whole());
        choice.albums.say(Some("Home"), Some(false));
        assert!(!choice.is_whole());
        // One that is still leaving is not to be counted on.
        choice.albums.say(Some("Home"), None);
        choice.leaving.insert(album("Home"));
        assert!(!choice.is_whole());
    }

    #[test]
    fn a_choice_written_by_an_earlier_version_says_the_same() {
        let copy = a_copy();
        fs::write(file(copy.path()), "days\nkeep Tour\nleave Home\n").unwrap();
        let choice = KeptAlbums::read(copy.path()).unwrap();
        assert!(choice.albums.wants(Some("Tour")) && choice.albums.wants(None));
        assert!(!choice.albums.wants(Some("Home")) && !choice.albums.wants(Some("Later")));
        assert_eq!(choice.leaving, [album("Home")].into());
    }

    #[test]
    fn a_choice_that_cannot_be_understood_is_refused() {
        let copy = a_copy();
        for line in ["something", "keep", "default Tour"] {
            fs::write(file(copy.path()), format!("keep Tour\n{line}\n")).unwrap();
            assert!(matches!(
                KeptAlbums::read(copy.path()),
                Err(Error::BadValue { .. })
            ));
        }
    }
}
