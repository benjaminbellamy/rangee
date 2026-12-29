//! Which albums a copy of a library holds: a small file at the root of the
//! copy. A copy without it holds everything.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::backup::Albums;
use crate::error::{Error, Result};
use crate::folder_db::{RANGEE_DIR, write_atomically};

pub(crate) const FILE_NAME: &str = "ALBUMS";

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

    /// Says of an album whether it is to be on the copy, `None` for as the
    /// others; `there` when the copy holds something of it. One that is there
    /// and is not to be leaves.
    pub fn say(&mut self, album: Option<&str>, said: Option<bool>, there: bool) {
        self.albums.say(album, said);
        let name = album.map(str::to_string);
        if there && !self.albums.wants(album) {
            self.leaving.insert(name);
        } else {
            self.leaving.remove(&name);
        }
    }

    /// Those of the albums `there`, on the copy, that would leave it were the
    /// others no longer copied by default.
    pub fn only_by_default(&self, there: &BTreeSet<Option<String>>) -> BTreeSet<Option<String>> {
        let unsaid = |album: &&Option<String>| !self.albums.said.contains_key(*album);
        let still = |album: &&Option<String>| !self.leaving.contains(*album);
        there.iter().filter(unsaid).filter(still).cloned().collect()
    }

    /// Says whether the albums nothing is said of are to be on the copy,
    /// which holds something of those `there`. When they are not to, these
    /// are kept by saying so of each, or leave.
    pub fn say_by_default(
        &mut self,
        by_default: bool,
        there: &BTreeSet<Option<String>>,
        keep: bool,
    ) {
        let concerned = self.only_by_default(there);
        self.albums.by_default = by_default;
        if by_default {
            let said = &self.albums.said;
            self.leaving.retain(|album| said.contains_key(album));
        } else if keep {
            let kept = concerned.into_iter().map(|album| (album, true));
            self.albums.said.extend(kept);
        } else {
            self.leaving.extend(concerned);
        }
    }

    /// The choice written on the copy.
    pub fn read(root: &Path) -> Result<KeptAlbums> {
        let path = file(root);
        match fs::read_to_string(&path) {
            Ok(text) => {
                KeptAlbums::from_text(&text).map_err(|value| Error::BadValue { path, value })
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Ok(KeptAlbums::new(Albums::all(), BTreeSet::new()))
            }
            Err(error) => Err(Error::io(&path)(error)),
        }
    }

    /// Fails with the line that is not one of a choice.
    pub fn from_text(text: &str) -> std::result::Result<KeptAlbums, String> {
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
                _ => return Err(line.to_string()),
            }
        }
        Ok(choice)
    }

    pub fn write(&self, root: &Path) -> Result<()> {
        write_atomically(&file(root), &self.to_text())
    }

    /// As it is written, a line for each thing said.
    pub fn to_text(&self) -> String {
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
        text
    }

    /// Follows, on the copy at `root`, an album that was given another name.
    /// A sync does it too, but only for an album the copy holds.
    pub fn follow_rename(root: &Path, from: &str, to: &str) -> Result<()> {
        let before = KeptAlbums::read(root)?;
        let mut choice = before.clone();
        choice.rename(from, to);
        if choice != before {
            choice.write(root)?;
        }
        Ok(())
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
    fn an_album_that_is_there_leaves_when_it_is_no_longer_to_be() {
        let mut choice = KeptAlbums::new(Albums::all(), BTreeSet::new());
        choice.say(Some("Away"), Some(false), false);
        assert!(choice.leaving.is_empty());
        choice.say(Some("Tour"), Some(false), true);
        assert_eq!(choice.leaving, [album("Tour")].into());
        choice.say(Some("Tour"), None, true);
        assert!(choice.leaving.is_empty());
        // As the others, which are not copied: it leaves too.
        choice.albums.by_default = false;
        choice.say(Some("Tour"), None, true);
        assert_eq!(choice.leaving, [album("Tour")].into());
    }

    #[test]
    fn the_albums_there_by_default_are_kept_or_leave_once_it_changes() {
        let there = [album("Tour"), album("Home"), None].into();
        let mut choice = KeptAlbums::new(Albums::all(), BTreeSet::new());
        choice.say(Some("Home"), Some(true), true);
        assert_eq!(choice.only_by_default(&there), [album("Tour"), None].into());

        let mut kept = choice.clone();
        kept.say_by_default(false, &there, true);
        assert!(kept.leaving.is_empty());
        assert!(kept.albums.wants(Some("Tour")) && kept.albums.wants(None));
        assert!(!kept.albums.wants(Some("Later")));

        choice.say_by_default(false, &there, false);
        assert_eq!(choice.leaving, [album("Tour"), None].into());
        // Asked again: they are leaving already.
        assert!(choice.only_by_default(&there).is_empty());
        // Changed back in time, but for one that was refused.
        choice.say(Some("Home"), Some(false), true);
        choice.say_by_default(true, &there, false);
        assert_eq!(choice.leaving, [album("Home")].into());
    }

    #[test]
    fn what_is_said_of_an_album_follows_its_new_name() {
        let copy = a_copy();
        KeptAlbums::follow_rename(copy.path(), "Tour", "On tour").unwrap();
        assert!(!file(copy.path()).exists());
        let mut choice = KeptAlbums::new(Albums::all(), BTreeSet::new());
        choice.say(Some("Tour"), Some(false), true);
        choice.write(copy.path()).unwrap();
        KeptAlbums::follow_rename(copy.path(), "Tour", "On tour").unwrap();
        let choice = KeptAlbums::read(copy.path()).unwrap();
        assert_eq!(choice.albums.said_of(Some("On tour")), Some(false));
        assert_eq!(choice.albums.said_of(Some("Tour")), None);
        assert_eq!(choice.leaving, [album("On tour")].into());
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
