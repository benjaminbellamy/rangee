//! Chooses the albums a copy holds: what each would copy and free, then the
//! choice applied.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::AtomicBool;

use crate::kept_albums::KeptAlbums;
use crate::leave::{Freed, end_waiting, free_copy, free_once};
use crate::platform::available_space;
use crate::sync::{Copy, Differences, SyncEvent, album_of, follow_albums, follow_moves, read_copy};
use crate::{Error, Result};

/// An album of either drive, as it is to be chosen for the copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumToHold {
    /// `None` for the photos filed by day, without an album.
    pub name: Option<String>,
    pub photos: usize,
    /// How many of them the copy holds.
    pub photos_there: usize,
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
            bytes: 0,
            to_copy: 0,
            there: 0,
        });
        let mut stems = BTreeSet::new();
        let mut stems_there = BTreeSet::new();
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
            }
        }
        album.photos += stems.len();
        album.photos_there += stems_there.len();
    }
    Ok(ToHold {
        albums: albums
            .into_values()
            .filter(|album| album.photos > 0)
            .collect(),
        free: available_space(copy).map_err(Error::io(copy))?,
    })
}

/// Makes the copy at `copy` hold what was chosen, by the names
/// [`albums_to_hold`] gave. Of what it holds, only the albums told as
/// leaving are deleted. They go first, for their room to serve those that
/// come. Stopped, or failing on the way, it leaves the rest for the next
/// sync.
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
    let leaving = still_there(&chosen.leaving, &read_copy(copy)?);
    let first = KeptAlbums {
        albums: chosen.albums.clone(),
        waiting: !leaving.is_empty(),
        leaving,
    };
    first.write(copy)?;
    if !first.waiting {
        return free_copy(main, copy, when, cancel, on_event);
    }
    let freed = free_once(main, copy, when, cancel, on_event);
    // Whatever happened, those to come wait no longer.
    end_waiting(copy)?;
    let mut freed = freed?;
    if !freed.stopped {
        let more = free_copy(main, copy, when, cancel, on_event)?;
        freed.synced.add(more.synced);
        freed.stopped = more.stopped;
        // Looked at twice, an album that stays is told once.
        for left in &mut freed.left {
            if let Some(again) = more.left.iter().find(|again| again.album == left.album) {
                left.photos += again.photos;
                left.bytes += again.bytes;
                left.kept = again.kept.clone();
                left.stays = again.stays.clone();
            }
        }
    }
    Ok(freed)
}
