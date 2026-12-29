//! Chooses the albums a copy holds: what each would copy and free, then the
//! choice applied.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::AtomicBool;

use crate::backup::Albums;
use crate::kept_albums::KeptAlbums;
use crate::leave::{Freed, Left, end_waiting, free_copy, free_once};
use crate::platform::available_space;
use crate::sync::{
    Copy, Differences, SyncEvent, album_of, check_copies, follow_albums, follow_moves, read_copy,
};
use crate::{Error, Result};

/// An album of either drive, as it is to be chosen for the copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumToHold {
    /// `None` for the photos filed by day, without an album.
    pub name: Option<String>,
    pub photos: usize,
    /// How many of them the copy holds.
    pub photos_there: usize,
    /// Of these, those it lacks no file of.
    pub photos_whole: usize,
    /// The size of its files.
    pub bytes: u64,
    /// Of those the copy lacks.
    pub to_copy: u64,
    /// Of those the copy holds.
    pub there: u64,
    /// Whether the copy is to hold it, as chosen last.
    pub held: bool,
}

/// What there is to choose from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToHold {
    /// The photos without an album come first, then the albums by name.
    pub albums: Vec<AlbumToHold>,
    /// The room left on the copy.
    pub free: u64,
    /// The choice written on the copy, by the names the albums have here.
    pub choice: KeptAlbums,
}

/// How many albums a copy holds that does not hold them all, the photos
/// filed by day apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoldsSome {
    pub held: usize,
    pub all: usize,
    /// Those the next sync deletes from it, the photos filed by day being
    /// one.
    pub leaving: usize,
}

/// Those of these albums the copy has something of.
fn still_there(albums: &BTreeSet<Option<String>>, copy: &Copy) -> BTreeSet<Option<String>> {
    let names = copy.names();
    let there = |album: &&Option<String>| match album {
        Some(name) => names.contains(name),
        None => copy.holds_days(),
    };
    albums.iter().filter(there).cloned().collect()
}

/// `None` when the copy holds everything.
pub(crate) fn holds_some(main: &Copy, copy: &Copy) -> Option<HoldsSome> {
    if copy.chosen.is_whole() {
        return None;
    }
    let all: BTreeSet<String> = main.names().union(&copy.names()).cloned().collect();
    let held = all.iter().filter(|name| copy.wants_album(Some(name)));
    let leaving = still_there(&copy.chosen.leaving, copy);
    Some(HoldsSome {
        held: held.count(),
        all: all.len(),
        leaving: leaving.len(),
    })
}

/// What the copy at `copy` can hold of the drive at `main`. The folder of a
/// copy to be made holds nothing yet, and is to hold everything. Nothing is
/// written.
pub fn albums_to_hold(main: &Path, copy: &Path) -> Result<ToHold> {
    let mut ours = read_copy(main)?;
    let mut theirs = read_copy(copy)?;
    // An album renamed on one of them is one album.
    follow_moves(&mut ours, &mut theirs, &mut Differences::default());
    let mut albums: BTreeMap<Option<String>, AlbumToHold> = BTreeMap::new();
    let places: BTreeSet<&String> = ours.folders.keys().chain(theirs.folders.keys()).collect();
    for place in places {
        let name = album_of(place);
        let album = albums.entry(name.clone()).or_insert_with(|| AlbumToHold {
            held: theirs.wants_album(name.as_deref()),
            name,
            photos: 0,
            photos_there: 0,
            photos_whole: 0,
            bytes: 0,
            to_copy: 0,
            there: 0,
        });
        let mut stems = BTreeSet::new();
        let mut stems_there = BTreeSet::new();
        let mut stems_lacking = BTreeSet::new();
        let there = theirs.folders.get(place);
        for (key, held) in there.iter().flat_map(|folder| &folder.files) {
            stems_there.insert(held.stem.to_lowercase());
            stems.insert(held.stem.to_lowercase());
            album.there += held.size;
            if !(ours.folders.get(place)).is_some_and(|folder| folder.files.contains_key(key)) {
                album.bytes += held.size;
            }
        }
        for (key, held) in ours.folders.get(place).iter().flat_map(|f| &f.files) {
            stems.insert(held.stem.to_lowercase());
            album.bytes += held.size;
            if !there.is_some_and(|folder| folder.files.contains_key(key)) {
                album.to_copy += held.size;
                stems_lacking.insert(held.stem.to_lowercase());
            }
        }
        album.photos += stems.len();
        album.photos_there += stems_there.len();
        album.photos_whole += stems_there.difference(&stems_lacking).count();
    }
    Ok(ToHold {
        albums: albums
            .into_values()
            .filter(|album| album.photos > 0)
            .collect(),
        free: available_space(copy).map_err(Error::io(copy))?,
        choice: theirs.chosen,
    })
}

/// Says of an album of the drive at `main` whether the copy at `copy` is to
/// hold it, `None` for as the others there. The next sync does it: until
/// then, nothing is copied nor deleted.
pub fn say_of_album(
    main: &Path,
    copy: &Path,
    album: Option<&str>,
    said: Option<bool>,
) -> Result<()> {
    change_choice(main, copy, |choice, there| {
        let is_there = there.contains(&album.map(str::to_string));
        choice.say(album, said, is_there);
    })
}

/// Says whether the copy at `copy` is to hold the albums of the drive at
/// `main` nothing is said of. When it is not to, those it holds are kept, by
/// saying so of each, or leave at the next sync.
pub fn say_by_default(main: &Path, copy: &Path, by_default: bool, keep: bool) -> Result<()> {
    change_choice(main, copy, |choice, there| {
        choice.say_by_default(by_default, there, keep);
    })
}

/// Changes what was chosen for a copy, told the albums it holds something
/// of.
fn change_choice(
    main: &Path,
    copy: &Path,
    change: impl FnOnce(&mut KeptAlbums, &BTreeSet<Option<String>>),
) -> Result<()> {
    check_copies(main, copy)?;
    let mut ours = read_copy(main)?;
    let mut theirs = read_copy(copy)?;
    // An album renamed since the last sync goes by its new name.
    follow_moves(&mut ours, &mut theirs, &mut Differences::default());
    let there = theirs.held();
    let before = theirs.chosen.clone();
    change(&mut theirs.chosen, &there);
    if theirs.chosen != before {
        theirs.chosen.write(copy)?;
    }
    Ok(())
}

/// Says that an album one of the two drives holds is to be on both, once
/// they are synced.
pub fn have_on_both(here: &Path, there: &Path, album: &str) -> Result<()> {
    let name = Some(album.to_string());
    for (main, copy) in [(here, there), (there, here)] {
        change_choice(main, copy, |choice, held| {
            if !choice.albums.wants(Some(album)) || choice.leaving.contains(&name) {
                choice.say(Some(album), Some(true), held.contains(&name));
            }
        })?;
    }
    Ok(())
}

/// Says that an album is to leave the drive at `here` and to stay on the one
/// at `there`, once they are synced.
pub fn have_there_only(here: &Path, there: &Path, album: &str) -> Result<()> {
    let name = Some(album.to_string());
    // First: were it to leave both, the other would be the first to lose it.
    change_choice(here, there, |choice, held| {
        if choice.leaving.contains(&name) {
            choice.say(Some(album), Some(true), held.contains(&name));
        }
    })?;
    change_choice(there, here, |choice, held| {
        choice.say(Some(album), Some(false), held.contains(&name));
    })
}

/// Says whether the drive at `root` is to keep all the albums, or only those
/// it holds now and those chosen from then on. Nothing is deleted from it.
pub fn keep_all(root: &Path, all: bool) -> Result<()> {
    let held = read_copy(root)?;
    let mut choice = held.chosen.clone();
    if all {
        choice = KeptAlbums::new(Albums::all(), BTreeSet::new());
    } else {
        choice.say_by_default(false, &held.held(), true);
    }
    choice.write(root)
}

/// Syncs the copy at `copy` with the drive at `main` and makes it hold what
/// is chosen for it. What leaves goes first, for its room to serve what
/// comes.
pub fn sync_as_chosen(
    main: &Path,
    copy: &Path,
    when: &str,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(SyncEvent),
) -> Result<Freed> {
    follow_albums(main, copy)?;
    let chosen = KeptAlbums::read(copy)?;
    hold_only(main, copy, &chosen, when, cancel, on_event)
}

/// Writes on the drive at `root` what it is to hold. Tells whether something
/// leaves it, which what comes is then to wait for.
fn begin_waiting(root: &Path, chosen: &KeptAlbums) -> Result<bool> {
    let leaving = still_there(&chosen.leaving, &read_copy(root)?);
    let first = KeptAlbums {
        albums: chosen.albums.clone(),
        waiting: !leaving.is_empty(),
        leaving,
    };
    if first != KeptAlbums::read(root)? {
        first.write(root)?;
    }
    Ok(first.waiting)
}

/// Makes the copy at `copy` hold what was chosen, by the names
/// [`albums_to_hold`] gave. Of what it holds, only the albums told as
/// leaving are deleted. They go first, for their room to serve those that
/// come. The drive at `main` does the same by the choice written on it.
/// Stopped, or failing on the way, it leaves the rest for the next sync.
pub fn hold_only(
    main: &Path,
    copy: &Path,
    chosen: &KeptAlbums,
    when: &str,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(SyncEvent),
) -> Result<Freed> {
    // The names chosen are those the albums have once this is done.
    follow_albums(main, copy)?;
    let waits_there = begin_waiting(copy, chosen)?;
    let waits_here = begin_waiting(main, &KeptAlbums::read(main)?)?;
    if !waits_there && !waits_here {
        return free_copy(main, copy, when, cancel, on_event);
    }
    let freed = free_once(main, copy, when, cancel, on_event);
    // Whatever happened, those to come wait no longer.
    end_waiting(main)?;
    end_waiting(copy)?;
    let mut freed = freed?;
    if !freed.stopped {
        let more = free_copy(main, copy, when, cancel, on_event)?;
        freed.synced.add(more.synced);
        freed.stopped = more.stopped;
        // Looked at twice, an album that stays is told once.
        for left in &mut freed.left {
            let same = |again: &&Left| again.drive == left.drive && again.album == left.album;
            if let Some(again) = more.left.iter().find(same) {
                left.photos += again.photos;
                left.bytes += again.bytes;
                left.kept = again.kept.clone();
                left.stays = again.stays.clone();
            }
        }
    }
    Ok(freed)
}
