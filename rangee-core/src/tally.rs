//! What all the drives hold together, connected or not: how many photos,
//! how many can be reached now, and whether they follow the 3-2-1 rule:
//! three copies, on two kinds of disk, one of them kept elsewhere.
//!
//! What a drive holds is remembered on the computer, for when the drive is
//! not connected: its room, and of each photo, what tells it from the others
//! and the day it was taken.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use chrono::{Datelike, NaiveDate};

use crate::backup::Albums;
use crate::disk::{Disk, DiskKind, disk_of};
use crate::library_db::{Library, OneFile};
use crate::platform::{available_space, total_space};
use crate::sync::album_of;
use crate::{Error, Result};

/// How many copies the rule asks for.
const COPIES: usize = 3;

/// A photo as it is remembered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    /// The start of the checksum of its file: the same on every copy.
    pub id: u64,
    /// The day it was taken, counted from the year 1.
    pub day: i32,
}

/// What is worth knowing of an album in a list of them all.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AlbumSum {
    /// `None` for the photos filed by day, without an album.
    pub name: Option<String>,
    /// Its folders, from the root of the drive.
    pub folders: Vec<String>,
    pub photos: usize,
    pub bytes: u64,
    /// How many of its photos were measured, and are marked for the trash.
    pub analysed: usize,
    pub marked: usize,
    pub seen: Vec<Seen>,
}

impl AlbumSum {
    /// The days its first and its last photos were taken.
    pub fn days(&self) -> Option<(NaiveDate, NaiveDate)> {
        let days = || self.seen.iter().map(|photo| photo.day);
        let date = NaiveDate::from_num_days_from_ce_opt;
        date(days().min()?).zip(date(days().max()?))
    }
}

/// What a drive held when it was last connected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveSeen {
    pub disk: Disk,
    pub room: Room,
    pub photos: Vec<Seen>,
}

/// The room of a drive, or of several, in bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Room {
    pub total: u64,
    pub free: u64,
    /// What the files of the photos take.
    pub photos: u64,
}

impl Room {
    /// What is taken by anything but the photos.
    pub fn others(&self) -> u64 {
        self.total
            .saturating_sub(self.free)
            .saturating_sub(self.photos)
    }
}

impl DriveSeen {
    /// What a connected drive holds.
    pub fn of(library: &Library) -> Result<DriveSeen> {
        let root = library.root();
        Ok(DriveSeen {
            disk: disk_of(root).map_err(Error::io(root))?,
            room: Room {
                total: total_space(root).map_err(Error::io(root))?,
                free: available_space(root).map_err(Error::io(root))?,
                photos: library.weight()?,
            },
            photos: library.photos_seen()?,
        })
    }

    /// What the online backup called `id` holds of a library, once it was
    /// backed up but for the files at the places `lacking`: the photos all
    /// the files of which are there. Of those `there` whole, the ones this
    /// drive does not hold were sent by another one.
    pub fn online(
        library: &Library,
        id: &str,
        lacking: &BTreeSet<String>,
        there: &[Seen],
    ) -> Result<DriveSeen> {
        let mut photos = library.photos_seen_but(lacking)?;
        let known: HashSet<u64> = library.photos_seen()?.iter().map(|one| one.id).collect();
        photos.extend(there.iter().filter(|one| !known.contains(&one.id)));
        Ok(DriveSeen {
            disk: Disk {
                id: id.to_string(),
                kind: DiskKind::Online,
            },
            // It has no end, and its photos cannot be opened there.
            room: Room::default(),
            photos,
        })
    }

    /// As it is written on the computer: the kind of disk, its room and its
    /// name, then a line for each photo.
    pub fn to_text(&self) -> String {
        let kind = kind_name(self.disk.kind);
        let Room {
            total,
            free,
            photos,
        } = self.room;
        let mut text = format!("{kind} {total} {free} {photos} {}\n", self.disk.id);
        for photo in &self.photos {
            text.push_str(&format!("{:016x} {}\n", photo.id, photo.day));
        }
        text
    }

    /// `None` for a text that is not one of those.
    pub fn from_text(text: &str) -> Option<DriveSeen> {
        let mut lines = text.lines();
        let mut first = lines.next()?.splitn(5, ' ');
        let kind = kind_named(first.next()?)?;
        let mut bytes = || first.next()?.parse().ok();
        let room = Room {
            total: bytes()?,
            free: bytes()?,
            photos: bytes()?,
        };
        let id = first.next()?.to_string();
        let photos = lines
            .map(|line| {
                let (id, day) = line.split_once(' ')?;
                Some(Seen {
                    id: u64::from_str_radix(id, 16).ok()?,
                    day: day.parse().ok()?,
                })
            })
            .collect::<Option<_>>()?;
        Some(DriveSeen {
            disk: Disk { id, kind },
            room,
            photos,
        })
    }
}

/// What a kind of disk is written as.
pub(crate) fn kind_name(kind: DiskKind) -> &'static str {
    match kind {
        DiskKind::Internal => "internal",
        DiskKind::External => "external",
        DiskKind::Network => "network",
        DiskKind::Online => "online",
    }
}

pub(crate) fn kind_named(name: &str) -> Option<DiskKind> {
    Some(match name {
        "internal" => DiskKind::Internal,
        "external" => DiskKind::External,
        "network" => DiskKind::Network,
        "online" => DiskKind::Online,
        _ => return None,
    })
}

/// A drive, and what is known of it besides what it holds.
#[derive(Debug, Clone, Copy)]
pub struct Drive<'a> {
    pub seen: &'a DriveSeen,
    /// The working drive in use.
    pub active: bool,
    pub connected: bool,
    /// Kept somewhere else than the others, as the user said.
    pub elsewhere: bool,
}

/// How far the photos follow one part of the rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Followed {
    /// The photos that do not follow it.
    pub lacking: usize,
    /// The albums of the active drive all the photos of which follow it.
    pub albums: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tally {
    /// The photos of all the drives, each counted once.
    pub photos: usize,
    /// The albums of the active drive.
    pub albums: usize,
    /// Those of the active drive.
    pub on_active: usize,
    /// Those of the drives that are connected.
    pub within_reach: usize,
    /// How many photos have one copy, two, and three or more.
    pub by_copies: [usize; COPIES],
    pub three_copies: Followed,
    pub two_kinds: Followed,
    pub one_elsewhere: Followed,
    /// The room of all the drives, connected or not.
    pub room: Room,
}

/// Where the copies of a photo are.
#[derive(Default)]
struct Copies<'a> {
    disks: HashSet<&'a str>,
    kinds: HashSet<DiskKind>,
    elsewhere: bool,
    active: bool,
    connected: bool,
}

/// How far an album follows the rule: what is true of each of its photos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Safety {
    /// On how many disks, and on how many kinds of them.
    pub copies: usize,
    pub kinds: usize,
    pub elsewhere: bool,
}

impl Safety {
    /// Whether it follows each part of the rule, in its order.
    pub fn follows(&self) -> [bool; 3] {
        [self.copies >= COPIES, self.kinds >= 2, self.elsewhere]
    }
}

/// Where the copies of each photo are.
pub struct Whereabouts<'a>(HashMap<u64, Copies<'a>>);

impl<'a> Whereabouts<'a> {
    pub fn of(drives: &[Drive<'a>]) -> Whereabouts<'a> {
        let mut photos: HashMap<u64, Copies> = HashMap::new();
        for drive in drives {
            for photo in &drive.seen.photos {
                let copies = photos.entry(photo.id).or_default();
                copies.disks.insert(&drive.seen.disk.id);
                copies.kinds.insert(drive.seen.disk.kind);
                copies.elsewhere |= drive.elsewhere;
                copies.active |= drive.active;
                copies.connected |= drive.connected;
            }
        }
        Whereabouts(photos)
    }

    /// `None` when one of the photos is on none of the drives.
    pub fn safety(&self, photos: &[Seen]) -> Option<Safety> {
        let of = |photo: &Seen| {
            let copies = self.0.get(&photo.id)?;
            Some(Safety {
                copies: copies.disks.len(),
                kinds: copies.kinds.len(),
                elsewhere: copies.elsewhere,
            })
        };
        let mut photos = photos.iter().map(of);
        let first = photos.next()??;
        photos.try_fold(first, |least, one| {
            let one = one?;
            Some(Safety {
                copies: least.copies.min(one.copies),
                kinds: least.kinds.min(one.kinds),
                elsewhere: least.elsewhere && one.elsewhere,
            })
        })
    }
}

/// Counts the photos of all the drives; `albums` are those of the active one.
pub fn tally(drives: &[Drive], albums: &[AlbumSum]) -> Tally {
    let Whereabouts(photos) = Whereabouts::of(drives);
    // The photos filed by day are no album.
    let albums: Vec<&AlbumSum> = albums.iter().filter(|sum| sum.name.is_some()).collect();
    let followed = |follows: &dyn Fn(&Copies) -> bool| {
        let whole = |album: &&&AlbumSum| {
            let mut held = album.seen.iter().map(|photo| photos.get(&photo.id));
            held.all(|copies| copies.is_some_and(follows))
        };
        Followed {
            lacking: photos.values().filter(|copies| !follows(copies)).count(),
            albums: albums.iter().filter(whole).count(),
        }
    };
    let mut room = Room::default();
    let mut counted = HashSet::new();
    for DriveSeen {
        disk, room: own, ..
    } in drives.iter().map(|drive| drive.seen)
    {
        room.photos += own.photos;
        // Two folders of one file system share its room.
        if counted.insert((&disk.id, own.total)) {
            room.total += own.total;
            room.free += own.free;
        }
    }
    let mut by_copies = [0; COPIES];
    for copies in photos.values() {
        by_copies[copies.disks.len().min(COPIES) - 1] += 1;
    }
    Tally {
        photos: photos.len(),
        albums: albums.len(),
        on_active: photos.values().filter(|copies| copies.active).count(),
        within_reach: photos.values().filter(|copies| copies.connected).count(),
        by_copies,
        three_copies: followed(&|copies| copies.disks.len() >= COPIES),
        two_kinds: followed(&|copies| copies.kinds.len() >= 2),
        one_elsewhere: followed(&|copies| copies.elsewhere),
        room,
    }
}

/// What a library holds, in numbers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub albums: usize,
    pub cameras: usize,
    pub lenses: usize,
    pub countries: usize,
    pub faces: usize,
    pub keywords: usize,
    /// The photos marked for the trash, and those in the trash of their
    /// album.
    pub marked: usize,
    pub trashed: usize,
    pub trashed_bytes: u64,
}

impl Library {
    /// The photos of the drive, to be remembered.
    pub fn photos_seen(&self) -> Result<Vec<Seen>> {
        self.photos_seen_but(&BTreeSet::new())
    }

    /// The photos of these albums only.
    pub fn photos_seen_in(&self, albums: &Albums) -> Result<Vec<Seen>> {
        let mut photos = self.one_file_of_each_photo(&BTreeSet::new())?;
        photos.retain(|photo| albums.wants(album_of(&photo.folder).as_deref()));
        Ok(seen(photos))
    }

    /// The albums of the drive with what is worth knowing of each, by name;
    /// the photos filed by day, without an album, come first as one.
    pub fn album_sums(&self) -> Result<Vec<AlbumSum>> {
        let mut sums: BTreeMap<Option<String>, AlbumSum> = BTreeMap::new();
        for size in self.album_sizes()? {
            let name = album_of(&size.folder);
            let sum = sums.entry(name.clone()).or_insert_with(|| AlbumSum {
                name,
                ..AlbumSum::default()
            });
            sum.folders.push(size.folder);
            sum.bytes += size.bytes;
            sum.analysed += size.analysed;
        }
        for photo in self.one_file_of_each_photo(&BTreeSet::new())? {
            if let Some(sum) = sums.get_mut(&album_of(&photo.folder)) {
                sum.photos += 1;
                sum.seen.extend(seen(vec![photo]));
            }
        }
        for (folder, _) in self.photos_marked()? {
            if let Some(sum) = sums.get_mut(&album_of(&folder)) {
                sum.marked += 1;
            }
        }
        Ok(sums.into_values().filter(|sum| sum.photos > 0).collect())
    }

    /// The photos that lack none of their files, `left_out` being the places
    /// of the files that are not there.
    pub fn photos_seen_but(&self, left_out: &BTreeSet<String>) -> Result<Vec<Seen>> {
        Ok(seen(self.one_file_of_each_photo(left_out)?))
    }
}

/// What a photo is remembered by: the start of the checksum of its file.
pub(crate) fn seen_id(sha256: &str) -> Option<u64> {
    u64::from_str_radix(sha256.get(..16)?, 16).ok()
}

fn seen(photos: Vec<OneFile>) -> Vec<Seen> {
    photos
        .into_iter()
        .filter_map(|photo| {
            Some(Seen {
                id: seen_id(&photo.sha256)?,
                day: NaiveDate::parse_from_str(photo.taken_at.get(..10)?, "%Y-%m-%d")
                    .ok()?
                    .num_days_from_ce(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(disk: &str, kind: DiskKind, photos: &[(u64, i32)]) -> DriveSeen {
        DriveSeen {
            disk: Disk {
                id: disk.to_string(),
                kind,
            },
            room: Room {
                total: 1000,
                free: 600,
                photos: 100,
            },
            photos: photos.iter().map(|&(id, day)| Seen { id, day }).collect(),
        }
    }

    fn drive(seen: &DriveSeen, connected: bool, elsewhere: bool) -> Drive<'_> {
        Drive {
            seen,
            active: false,
            connected,
            elsewhere,
        }
    }

    fn album(name: Option<&str>, photos: &[Seen]) -> AlbumSum {
        AlbumSum {
            name: name.map(str::to_string),
            photos: photos.len(),
            seen: photos.to_vec(),
            ..AlbumSum::default()
        }
    }

    #[test]
    fn a_photo_on_several_drives_is_one_photo_with_several_copies() {
        let laptop = seen("nvme", DiskKind::Internal, &[(1, 100), (2, 110), (3, 121)]);
        let disk = seen("usb", DiskKind::External, &[(1, 100), (2, 110)]);
        let nas = seen("nas", DiskKind::Network, &[(1, 100), (4, 90)]);

        let found = tally(
            &[
                drive(&laptop, true, false),
                Drive {
                    active: true,
                    ..drive(&disk, true, false)
                },
                drive(&nas, false, true),
            ],
            &[
                album(Some("Lunch"), &disk.photos[..1]),
                album(Some("Dinner"), &disk.photos),
                album(None, &disk.photos[..1]),
            ],
        );

        assert_eq!(found.photos, 4);
        assert_eq!(found.on_active, 2);
        assert_eq!(found.within_reach, 3);
        assert_eq!(found.by_copies, [2, 1, 1]);
        // An album follows a part of the rule once all its photos do; the
        // photos filed by day are no album.
        assert_eq!(found.albums, 2);
        let followed = |lacking, albums| Followed { lacking, albums };
        assert_eq!(found.three_copies, followed(3, 1));
        assert_eq!(found.two_kinds, followed(2, 2));
        assert_eq!(found.one_elsewhere, followed(2, 1));
        assert_eq!((found.room.total, found.room.free), (3000, 1800));
    }

    #[test]
    fn two_folders_of_one_disk_are_one_copy() {
        let one = seen("nvme", DiskKind::Internal, &[(1, 100)]);
        let same = seen("nvme", DiskKind::Internal, &[(1, 100)]);
        let found = tally(&[drive(&one, true, false), drive(&same, true, false)], &[]);
        assert_eq!(found.by_copies, [1, 0, 0]);
        assert_eq!(found.three_copies.lacking, found.photos);
        // They share its room, and each has its own photos.
        let room = Room {
            total: 1000,
            free: 600,
            photos: 200,
        };
        assert_eq!(found.room, room);
        assert_eq!(room.others(), 200);
    }

    #[test]
    fn a_rule_every_photo_follows_lacks_none() {
        let one = seen("nvme", DiskKind::Internal, &[(1, 100)]);
        let other = seen("usb", DiskKind::External, &[(1, 100)]);
        let found = tally(&[drive(&one, true, false), drive(&other, true, false)], &[]);
        assert_eq!(
            found.two_kinds,
            Followed {
                lacking: 0,
                albums: 0
            }
        );
    }

    #[test]
    fn no_drive_holds_no_photo() {
        let found = tally(&[], &[]);
        assert_eq!((found.photos, found.within_reach), (0, 0));
        assert_eq!(found.three_copies.lacking, 0);
    }

    #[test]
    fn what_a_drive_held_is_read_as_it_was_written() {
        let held = seen(
            "smb-share:server=nas,share=my photos",
            DiskKind::Network,
            &[(u64::MAX, 739_000), (0, -1)],
        );
        assert_eq!(DriveSeen::from_text(&held.to_text()), Some(held.clone()));
        assert_eq!(DriveSeen::from_text(""), None);
        assert_eq!(DriveSeen::from_text("floppy 1 1 1 a\n"), None);
        let cut = held.to_text();
        assert_eq!(DriveSeen::from_text(&cut[..cut.len() - 4]), None);
    }
}
