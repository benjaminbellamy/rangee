//! The copies of the open drives that hold some or all of their albums, on
//! other disks: what each was last seen to hold, and how each album stands
//! there.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use gettextrs::{gettext as tr, ngettext};
use rangee_core::choose::ToHold;
use rangee_core::kept_albums::KeptAlbums;

use crate::backup_status::Standing;
use crate::settings::WhyUnfinished;

/// What a copy holds of an album, in photos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    pub photos: usize,
    pub there: usize,
    /// Those it lacks no file of.
    pub whole: usize,
    /// The size of what is there, and of what it lacks.
    pub bytes: u64,
    pub lacking: u64,
}

/// What a sync has to do on a copy, in photos and in bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ToDo {
    pub photos_lacking: usize,
    pub photos_leaving: usize,
    pub to_copy: u64,
    pub to_free: u64,
}

impl ToDo {
    /// A line for each thing to do.
    pub fn told(&self) -> Vec<String> {
        let counted = |text: String, count: usize| text.replace("{}", &count.to_string());
        let mut lines = Vec::new();
        if self.photos_lacking > 0 {
            let count = self.photos_lacking;
            let text = ngettext("{} photo to copy", "{} photos to copy", count as u32);
            lines.push(counted(text, count));
        }
        if self.photos_leaving > 0 {
            lines.push(leaving_told(self.photos_leaving));
        }
        lines
    }
}

fn leaving_told(photos: usize) -> String {
    ngettext(
        "{} photo to delete at the next sync",
        "{} photos to delete at the next sync",
        photos as u32,
    )
    .replace("{}", &photos.to_string())
}

/// A copy as it was last seen, kept on this computer for when it is away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// What tells its library from the others.
    pub library: String,
    /// The room left on its disk, in bytes.
    pub free: u64,
    /// The day, as it is shown.
    pub day: String,
    /// Why its last sync did not go to its end.
    pub unfinished: Option<WhyUnfinished>,
    pub choice: KeptAlbums,
    pub albums: BTreeMap<Option<String>, Held>,
}

impl Seen {
    pub fn now(library: &str, held: ToHold, unfinished: Option<WhyUnfinished>) -> Seen {
        let albums = held.albums.into_iter().map(|album| {
            let of = Held {
                photos: album.photos,
                there: album.photos_there,
                whole: album.photos_whole,
                bytes: album.there,
                lacking: album.to_copy,
            };
            (album.name, of)
        });
        Seen {
            library: library.to_string(),
            free: held.free,
            day: chrono::Local::now().format("%Y-%m-%d").to_string(),
            unfinished,
            choice: held.choice,
            albums: albums.collect(),
        }
    }

    /// As it is written on the computer: a line about the copy, the choice
    /// of its albums, an empty line, then what it holds of each.
    pub fn to_text(&self) -> String {
        let unfinished = match self.unfinished {
            None => "done",
            Some(WhyUnfinished::Interrupted) => "interrupted",
            Some(WhyUnfinished::Failed) => "failed",
        };
        let mut text = format!(
            "{} {unfinished} {} {}\n{}\n",
            self.day,
            self.free,
            self.library,
            self.choice.to_text()
        );
        for (name, held) in &self.albums {
            let Held {
                photos,
                there,
                whole,
                bytes,
                lacking,
            } = held;
            text.push_str(&format!("{photos} {there} {whole} {bytes} {lacking}"));
            if let Some(name) = name {
                text.push_str(&format!(" {name}"));
            }
            text.push('\n');
        }
        text
    }

    /// `None` for a text that is not one of those.
    pub fn from_text(text: &str) -> Option<Seen> {
        let (first, rest) = text.split_once('\n')?;
        let mut first = first.splitn(4, ' ');
        let day = first.next()?.to_string();
        let unfinished = match first.next()? {
            "done" => None,
            "interrupted" => Some(WhyUnfinished::Interrupted),
            "failed" => Some(WhyUnfinished::Failed),
            _ => return None,
        };
        let free = first.next()?.parse().ok()?;
        let library = first.next()?.to_string();
        // The choice may be of no line at all.
        let mut lines = rest.lines();
        let choice: Vec<&str> = lines.by_ref().take_while(|line| !line.is_empty()).collect();
        let albums = lines.map(|line| {
            let mut parts = line.splitn(6, ' ');
            let mut count = || parts.next()?.parse::<u64>().ok();
            let held = Held {
                photos: count()? as usize,
                there: count()? as usize,
                whole: count()? as usize,
                bytes: count()?,
                lacking: count()?,
            };
            Some((parts.next().map(str::to_string), held))
        });
        Some(Seen {
            library,
            free,
            day,
            unfinished,
            choice: KeptAlbums::from_text(&choice.join("\n")).ok()?,
            albums: albums.collect::<Option<_>>()?,
        })
    }

    pub fn held(&self, album: Option<&str>) -> Held {
        let held = self.albums.get(&album.map(str::to_string));
        held.copied().unwrap_or_default()
    }

    /// Says of an album whether it is to be there, as the copy is told too.
    pub fn say(&mut self, album: Option<&str>, said: Option<bool>) {
        let there = self.held(album).there > 0;
        self.choice.say(album, said, there);
    }

    /// Whether that would delete it from the copy, which was not yet to be.
    pub fn would_leave(&self, album: Option<&str>, said: Option<bool>) -> bool {
        let mut then = self.clone();
        then.say(album, said);
        then.choice.leaving.len() > self.choice.leaving.len()
    }

    /// The albums it holds something of.
    pub fn there(&self) -> BTreeSet<Option<String>> {
        let there = self.albums.iter().filter(|(_, held)| held.there > 0);
        there.map(|(name, _)| name.clone()).collect()
    }

    /// Says whether the albums nothing is said of are to be there, as the
    /// copy is told too.
    pub fn say_by_default(&mut self, by_default: bool, keep: bool) {
        let there = self.there();
        self.choice.say_by_default(by_default, &there, keep);
    }

    /// What the next sync has to do.
    pub fn to_do(&self) -> ToDo {
        let mut to_do = ToDo::default();
        for (name, held) in &self.albums {
            if self.choice.leaving.contains(name) {
                to_do.photos_leaving += held.there;
                to_do.to_free += held.bytes;
            } else if self.choice.albums.wants(name.as_deref()) || held.there > 0 {
                to_do.photos_lacking += held.photos.saturating_sub(held.whole);
                to_do.to_copy += held.lacking;
            }
        }
        to_do
    }

    /// How many photos it lacks of the albums of its original, as they
    /// are `now`: a copy that is away was last compared some time ago.
    pub fn lacks_of(&self, now: &[(Option<String>, usize)]) -> usize {
        now.iter()
            .filter(|(name, _)| !self.choice.leaving.contains(name))
            .map(|(name, photos)| {
                let held = self.held(name.as_deref());
                match self.choice.albums.wants(name.as_deref()) || held.there > 0 {
                    true => photos.saturating_sub(held.whole),
                    false => 0,
                }
            })
            .sum()
    }

    /// Whether there will be room for what is to come.
    pub fn has_room(&self) -> bool {
        let to_do = self.to_do();
        to_do.to_copy <= self.free.saturating_add(to_do.to_free)
    }

    /// How the whole copy stands.
    pub fn standing_of_all(&self, running: bool) -> Standing {
        let to_do = self.to_do();
        if running {
            Standing::Ongoing
        } else if to_do.photos_lacking + to_do.photos_leaving > 0 {
            match self.unfinished {
                Some(WhyUnfinished::Interrupted) => Standing::Interrupted,
                Some(WhyUnfinished::Failed) => Standing::Failed,
                None => Standing::Pending,
            }
        } else if self.there().is_empty() {
            Standing::Nothing
        } else {
            Standing::Done
        }
    }

    /// How an album of `photos` photos stands there, `running` while the copy
    /// is synced.
    pub fn standing(&self, album: Option<&str>, photos: usize, running: bool) -> Standing {
        let name = album.map(str::to_string);
        let held = self.held(album);
        // One it was never compared for is lacking.
        let known = self.albums.contains_key(&name);
        if held.there > 0 && self.choice.leaving.contains(&name) {
            Standing::LeftThere
        } else if photos == 0 || (known && held.whole >= held.photos) {
            Standing::Done
        } else if !self.choice.albums.wants(album) && held.there == 0 {
            Standing::Nothing
        } else if running {
            Standing::Ongoing
        } else {
            match self.unfinished {
                Some(WhyUnfinished::Interrupted) => Standing::Interrupted,
                Some(WhyUnfinished::Failed) => Standing::Failed,
                None => Standing::Pending,
            }
        }
    }

    /// The same in words.
    pub fn told(&self, standing: Standing, album: Option<&str>, photos: usize) -> String {
        let held = self.held(album);
        let known = self.albums.contains_key(&album.map(str::to_string));
        let lacking = match known {
            true => held.photos.saturating_sub(held.whole),
            false => photos,
        };
        let counted = |text: String, count: usize| text.replace("{}", &count.to_string());
        let to_copy = || {
            let text = ngettext("{} photo to copy", "{} photos to copy", lacking as u32);
            counted(text, lacking)
        };
        match standing {
            Standing::Done => tr("Copied"),
            Standing::Nothing => tr("Not copied"),
            Standing::Ongoing => tr("Being copied…"),
            Standing::Pending => to_copy(),
            Standing::Interrupted => format!("{} {}", tr("Interrupted:"), to_copy()),
            Standing::Failed => format!("{} {}", tr("Failed:"), to_copy()),
            Standing::LeftThere => leaving_told(held.there),
        }
    }
}

/// What the icon of an album on a copy says under the pointer.
pub fn icon_told(standing: Standing) -> String {
    match standing {
        Standing::Done => tr("Copied"),
        Standing::Nothing => tr("Not copied"),
        Standing::Ongoing => tr("Being copied…"),
        Standing::Pending => tr("Waiting for the next sync"),
        Standing::Interrupted => tr("Interrupted: the next sync goes on from there"),
        Standing::Failed => tr("Failed: see the Log"),
        Standing::LeftThere => tr("To be deleted from this copy at the next sync"),
    }
}

#[derive(Debug, Clone)]
pub struct LocalCopy {
    pub root: PathBuf,
    /// The open drive it is a copy of: the only one it is ever synced with.
    pub of: PathBuf,
    pub connected: bool,
    /// `None` until it was first read.
    pub seen: Option<Seen>,
}

impl LocalCopy {
    /// What it is called where it stands beside others.
    pub fn called(&self) -> String {
        let name = self.root.file_name().map(|name| name.to_string_lossy());
        name.map_or_else(|| self.root.display().to_string(), String::from)
    }

    /// What was said of an album, `None` when it goes as the others there.
    pub fn said_of(&self, album: Option<&str>) -> Option<bool> {
        self.seen.as_ref()?.choice.albums.said_of(album)
    }

    /// Whether its albums can be chosen now.
    pub fn answers(&self) -> bool {
        self.connected && self.seen.is_some()
    }
}

/// The copies of the open drives, as they are now.
#[derive(Default)]
pub struct Copies {
    pub list: RefCell<Vec<LocalCopy>>,
    /// When each was last synced with its original, once it was compared.
    pub synced: RefCell<BTreeMap<PathBuf, String>>,
    /// Whether each open drive keeps all the albums, the first one first.
    pub whole: RefCell<Vec<(PathBuf, bool)>>,
    /// Those being synced.
    pub running: RefCell<BTreeSet<PathBuf>>,
    /// Those whose photos are being read again.
    pub checked: RefCell<BTreeSet<PathBuf>>,
}

impl Copies {
    pub fn is_running(&self, root: &Path) -> bool {
        self.running.borrow().contains(root)
    }

    /// A sync moves the files a check looks for: one waits for the other.
    pub fn is_free(&self, root: &Path) -> bool {
        !self.is_running(root) && !self.checked.borrow().contains(root)
    }

    pub fn all(&self) -> Vec<LocalCopy> {
        self.list.borrow().clone()
    }

    /// Those of the open drive at `drive`.
    pub fn of(&self, drive: &Path) -> Vec<LocalCopy> {
        let list = self.list.borrow();
        list.iter()
            .filter(|copy| copy.of == drive)
            .cloned()
            .collect()
    }

    /// Changes what is known of a copy, if it is one of them.
    pub fn change(&self, root: &Path, change: impl FnOnce(&mut LocalCopy)) {
        if let Some(copy) = self.list.borrow_mut().iter_mut().find(|c| c.root == root) {
            change(copy);
        }
    }

    pub fn find(&self, root: &Path) -> Option<LocalCopy> {
        let list = self.list.borrow();
        list.iter().find(|copy| copy.root == root).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rangee_core::backup::Albums;

    fn held(photos: usize, there: usize, whole: usize) -> Held {
        Held {
            photos,
            there,
            whole,
            bytes: 10 * there as u64,
            lacking: 10 * (photos - whole) as u64,
        }
    }

    fn album(name: &str) -> Option<String> {
        Some(name.to_string())
    }

    fn seen() -> Seen {
        Seen {
            library: "the library".to_string(),
            free: 35,
            day: "2026-12-28".to_string(),
            unfinished: None,
            choice: KeptAlbums::new(Albums::all(), BTreeSet::new()),
            albums: [
                (None, held(2, 0, 0)),
                (album("On tour"), held(3, 3, 3)),
                (album("Party"), held(3, 2, 1)),
            ]
            .into(),
        }
    }

    #[test]
    fn a_copy_is_remembered_as_it_was_seen() {
        let mut one = seen();
        assert_eq!(Seen::from_text(&one.to_text()), Some(one.clone()));
        one.say(Some("On tour"), Some(false));
        one.say(None, Some(true));
        one.unfinished = Some(WhyUnfinished::Interrupted);
        assert_eq!(Seen::from_text(&one.to_text()), Some(one));
        // Nothing chosen, not even by default.
        let mut none = seen();
        none.choice = KeptAlbums::default();
        none.albums.clear();
        assert_eq!(Seen::from_text(&none.to_text()), Some(none));
        assert_eq!(Seen::from_text("something else"), None);
    }

    #[test]
    fn an_album_shows_how_it_stands_on_a_copy() {
        let mut copy = seen();
        let stands = |copy: &Seen, album, running| copy.standing(album, 3, running);
        assert_eq!(stands(&copy, Some("On tour"), true), Standing::Done);
        assert_eq!(stands(&copy, Some("Party"), false), Standing::Pending);
        assert_eq!(stands(&copy, Some("Party"), true), Standing::Ongoing);
        // Made since the copy was seen.
        assert_eq!(stands(&copy, Some("New"), false), Standing::Pending);
        assert_eq!(
            copy.told(Standing::Pending, Some("New"), 3),
            "3 photos to copy"
        );
        assert_eq!(
            copy.told(Standing::Pending, Some("Party"), 3),
            "2 photos to copy"
        );
        copy.unfinished = Some(WhyUnfinished::Failed);
        assert_eq!(stands(&copy, Some("Party"), false), Standing::Failed);
        assert_eq!(stands(&copy, Some("On tour"), false), Standing::Done);

        copy.say(None, Some(false));
        assert_eq!(stands(&copy, None, false), Standing::Nothing);
        copy.say(Some("On tour"), Some(false));
        assert_eq!(stands(&copy, Some("On tour"), false), Standing::LeftThere);
        assert_eq!(
            copy.told(Standing::LeftThere, Some("On tour"), 3),
            "3 photos to delete at the next sync"
        );
    }

    #[test]
    fn a_copy_tells_what_its_next_sync_does() {
        let mut copy = seen();
        let to_do = |copy: &Seen| {
            let ToDo {
                photos_lacking,
                photos_leaving,
                to_copy,
                to_free,
            } = copy.to_do();
            (photos_lacking, photos_leaving, to_copy, to_free)
        };
        assert_eq!(to_do(&copy), (4, 0, 40, 0));
        assert!(!copy.has_room());
        assert_eq!(copy.standing_of_all(false), Standing::Pending);
        // What leaves makes room for what comes.
        copy.say(Some("On tour"), Some(false));
        assert_eq!(to_do(&copy), (4, 3, 40, 30));
        assert!(copy.has_room());
        assert_eq!(copy.to_do().told().len(), 2);
        copy.unfinished = Some(WhyUnfinished::Failed);
        assert_eq!(copy.standing_of_all(false), Standing::Failed);
        assert_eq!(copy.standing_of_all(true), Standing::Ongoing);

        copy.say(Some("On tour"), Some(true));
        copy.say(None, Some(false));
        copy.albums.remove(&album("Party"));
        assert_eq!(copy.standing_of_all(false), Standing::Done);
        copy.albums.remove(&album("On tour"));
        assert_eq!(copy.standing_of_all(false), Standing::Nothing);
    }

    #[test]
    fn only_what_is_there_is_asked_about_before_it_leaves() {
        let mut copy = seen();
        assert!(copy.would_leave(Some("On tour"), Some(false)));
        assert!(!copy.would_leave(Some("On tour"), Some(true)));
        assert!(!copy.would_leave(None, Some(false)));
        copy.say(Some("On tour"), Some(false));
        // It is to leave already.
        assert!(!copy.would_leave(Some("On tour"), Some(false)));
    }
}
