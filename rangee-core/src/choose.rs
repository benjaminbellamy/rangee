//! Chooses the albums a copy holds: what each would copy and free, then the
//! choice applied.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::AtomicBool;

use crate::identity::Identity;
use crate::kept_albums::KeptAlbums;
use crate::leave::{Freed, free_copy};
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

/// `None` when the copy holds everything.
pub(crate) fn holds_some(main: &Copy, copy: &Copy) -> Option<HoldsSome> {
    let chosen = copy.chosen.as_ref()?;
    let all: BTreeSet<String> = main.names().union(&copy.names()).cloned().collect();
    let held = all.iter().filter(|name| copy.wants_album(Some(name)));
    let there = copy.names();
    let leaving = chosen.leaving.iter().filter(|name| there.contains(*name));
    Some(HoldsSome {
        held: held.count(),
        all: all.len(),
        leaving: leaving.count() + usize::from(chosen.days_leaving && copy.holds_days()),
    })
}

/// What the copy at `copy` can hold of the drive at `main`. The folder of a
/// copy to be made holds nothing yet, and is to hold everything. Nothing is
/// written.
pub fn albums_to_hold(main: &Path, copy: &Path) -> Result<ToHold> {
    let mut ours = read_copy(main)?;
    let mut theirs = match Identity::read(copy)? {
        Some(_) => read_copy(copy)?,
        None => Copy::default(),
    };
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

/// The albums chosen for a copy, by the names [`albums_to_hold`] gave.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chosen {
    pub ticked: BTreeSet<String>,
    pub unticked: BTreeSet<String>,
    /// Whether it holds the photos filed by day.
    pub days: bool,
}

impl Chosen {
    /// Nothing is left out: the copy is a whole one, new albums included.
    fn everything(&self) -> bool {
        self.unticked.is_empty() && self.days
    }
}

/// Makes the copy at `copy` hold what was chosen, and nothing else. The
/// albums that leave go first, for their room to serve those that come.
/// Stopped, or failing on the way, it leaves the rest for the next sync.
pub fn hold_only(
    main: &Path,
    copy: &Path,
    chosen: &Chosen,
    when: &str,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(SyncEvent),
) -> Result<Freed> {
    // The names chosen are those the albums have once this is done.
    follow_albums(main, copy)?;
    let there = read_copy(copy)?;
    let held = there.names();
    let holds_days = there.holds_days();
    let of_those_there =
        |names: &BTreeSet<String>| names.intersection(&held).cloned().collect::<BTreeSet<_>>();
    let first = KeptAlbums {
        kept: of_those_there(&chosen.ticked),
        leaving: of_those_there(&chosen.unticked),
        days: chosen.days && holds_days,
        days_leaving: !chosen.days && holds_days,
    };
    if first.leaving.is_empty() && !first.days_leaving {
        write_choice(copy, chosen, first)?;
        return free_copy(main, copy, when, cancel, on_event);
    }
    first.write(copy)?;
    let freed = free_copy(main, copy, when, cancel, on_event);
    // Whatever happened, what was chosen is what the next sync goes by.
    let left = KeptAlbums::read(copy)?.unwrap_or(first);
    write_choice(copy, chosen, left)?;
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

/// Writes on the copy what it is to hold, with what is still to leave it as
/// told by `now`.
fn write_choice(copy: &Path, chosen: &Chosen, mut now: KeptAlbums) -> Result<()> {
    if chosen.everything() {
        return KeptAlbums::hold_everything(copy);
    }
    now.kept.extend(chosen.ticked.iter().cloned());
    now.days = chosen.days;
    now.write(copy)
}
