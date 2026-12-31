//! What the computer knows of every drive and backup, passed on to each drive
//! that is connected, and learnt from it: a computer that never saw a drive
//! then knows what it holds.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use gtk::glib;
use rangee_core::album_memory::DriveAlbums;
use rangee_core::disk::DiskKind;
use rangee_core::elsewhere::{self, Content, Kept, Told};
use rangee_core::library_db::Library;
use rangee_core::tally::{DriveSeen, Room};

use crate::kept;

/// Changed by one at a time. Taken after the locks of what is kept.
static KNOWN: Mutex<()> = Mutex::new(());

const HOLDS: &str = "holds";
const ALBUMS: &str = "albums";
const PICTURES: &str = "pictures/";

const SECONDS_IN_A_DAY: i64 = 24 * 60 * 60;

/// Where it is kept on the computer.
pub fn folder() -> PathBuf {
    glib::user_data_dir().join("rangee").join("known-drives")
}

/// Where all of it is on a computer, with what is kept of each drive.
struct Folders {
    known: PathBuf,
    drives: PathBuf,
    albums: PathBuf,
    pictures: PathBuf,
}

impl Folders {
    fn of_this_computer() -> Folders {
        Folders {
            known: folder(),
            drives: kept::drives_folder(),
            albums: kept::albums_folder(),
            pictures: kept::pictures_folder(),
        }
    }
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn said(error: impl ToString) -> String {
    error.to_string()
}

fn stamp(text: &str) -> String {
    glib::compute_checksum_for_string(glib::ChecksumType::Sha256, text)
        .expect("SHA-256 is known to GLib")
        .to_string()
}

/// What a drive or a backup holds. The room left on it changes all the time,
/// and is not worth writing on every drive.
fn holds(seen: &DriveSeen) -> Told {
    let steady = DriveSeen {
        room: Room {
            free: 0,
            ..seen.room
        },
        ..seen.clone()
    };
    Told {
        place: HOLDS.to_string(),
        stamp: stamp(&steady.to_text()),
        content: Content::Text(seen.to_text()),
    }
}

/// Keeps the database of a connected drive.
pub fn remember(library: &Library) -> Result<(), String> {
    let _alone = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    elsewhere::remember(library, &folder(), now()).map_err(said)
}

/// Adds to the database of a drive its albums, with their pictures.
fn tell_drive(on: &Folders, copy: &str) -> Result<(), String> {
    let Some(drive) = kept::albums(&on.albums, copy).map_err(said)? else {
        return Ok(());
    };
    let seen = kept::drive(&on.drives, copy).map_err(said)?;
    let mut told: Vec<Told> = seen.iter().map(holds).collect();
    let steady = DriveAlbums {
        // Once a day is enough to tell when it was last seen.
        read_at: drive.read_at / SECONDS_IN_A_DAY,
        ..drive.clone()
    };
    told.push(Told {
        place: ALBUMS.to_string(),
        stamp: stamp(&steady.to_text()),
        content: Content::Text(drive.to_text()),
    });
    for album in drive.albums.iter().filter(|one| !one.pictures.is_empty()) {
        let file = kept::album_pictures_file(&on.pictures, copy, &album.name);
        // Those of an album may not be kept yet.
        if let Some(name) = file.file_name().and_then(|name| name.to_str())
            && file.is_file()
        {
            told.push(Told {
                place: format!("{PICTURES}{name}"),
                stamp: stamp(&format!("{:?}", album.pictures)),
                content: Content::File(file.clone()),
            });
        }
    }
    let name = drive.root.display().to_string();
    elsewhere::tell(&on.known, copy, &name, told, now()).map_err(said)
}

/// Keeps what a backup holds, if that was ever read.
pub fn tell_backup(name: &str) -> Result<(), String> {
    let _alone = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(seen) = kept::drive(&kept::drives_folder(), name).map_err(said)? else {
        return Ok(());
    };
    let of = elsewhere::backup_folder(name);
    elsewhere::tell(&folder(), &of, name, vec![holds(&seen)], now()).map_err(said)
}

/// Exchanges what is known with the drive connected at `root`, which is this
/// `copy`. Gives where the drives were that it told of.
pub fn exchange(root: &Path, copy: &str) -> Result<Vec<PathBuf>, String> {
    let _alone = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    exchange_on(&Folders::of_this_computer(), root, copy)
}

fn exchange_on(on: &Folders, root: &Path, copy: &str) -> Result<Vec<PathBuf>, String> {
    tell_drive(on, copy)?;
    let mut drives = Vec::new();
    for changed in elsewhere::exchange(&on.known, root, copy).map_err(said)? {
        if let Some(kept) = Kept::read(&on.known, &changed).map_err(said)? {
            drives.extend(take_in(on, &changed, &kept).map_err(said)?);
        }
    }
    Ok(drives)
}

fn text_at(kept: &Kept, place: &str) -> io::Result<Option<String>> {
    match kept.files(place).next() {
        Some((_, file)) => std::fs::read_to_string(file).map(Some),
        None => Ok(None),
    }
}

/// Keeps what was learnt as if it had been read here. Gives where the drive
/// was, if it can be plugged in here: the disk of another computer cannot.
fn take_in(on: &Folders, of: &str, known: &Kept) -> io::Result<Option<PathBuf>> {
    let Folders {
        drives,
        albums,
        pictures,
        ..
    } = on;
    let seen = text_at(known, HOLDS)?.and_then(|text| DriveSeen::from_text(&text));
    if of == elsewhere::backup_folder(&known.name) {
        if let Some(seen) = seen {
            kept::keep_drive(drives, &known.name, &seen)?;
        }
        return Ok(None);
    }
    let now = text_at(known, ALBUMS)?.and_then(|text| DriveAlbums::from_text(&text));
    for album in kept::albums(albums, of)?
        .iter()
        .flat_map(|drive| &drive.albums)
    {
        let still = |now: &DriveAlbums| now.albums.iter().any(|one| one.name == album.name);
        if !now.as_ref().is_some_and(still) {
            kept::forget_album_pictures(pictures, of, &album.name)?;
        }
    }
    if known.is_forgotten() {
        kept::forget(albums, of)?;
        kept::forget(drives, of)?;
        return Ok(None);
    }
    let root = PathBuf::from(&known.name);
    if let Some(seen) = seen {
        kept::keep_drive_at(drives, &root, of, &seen)?;
    }
    let can_come = now
        .as_ref()
        .is_some_and(|now| now.kind != DiskKind::Internal);
    if let Some(now) = now {
        std::fs::create_dir_all(pictures)?;
        for (place, file) in known.files(PICTURES) {
            std::fs::copy(file, pictures.join(&place[PICTURES.len()..]))?;
        }
        kept::keep_albums(albums, &now)?;
    }
    Ok(can_come.then_some(root))
}

/// Forgets a drive, by the copy it is.
pub fn forget_drive(copy: &str) -> Result<(), String> {
    let _alone = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    elsewhere::forget(&folder(), copy, now()).map_err(said)
}

pub fn forget_backup(name: &str) -> Result<(), String> {
    forget_drive(&elsewhere::backup_folder(name))
}

/// Forgets that a drive holds an album, once it is no longer among those kept
/// of the drive.
pub fn forget_album(copy: &str, album: &str) -> Result<(), String> {
    let _alone = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    elsewhere::forget_album(&folder(), copy, album, now()).map_err(said)?;
    tell_drive(&Folders::of_this_computer(), copy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rangee_core::album_memory::AlbumSeen;
    use rangee_core::disk::Disk;
    use rangee_core::identity::Identity;
    use rangee_core::metadata::Thumbnail;
    use rangee_core::tally::Seen;

    fn computer(dir: &Path, name: &str) -> Folders {
        let at = |folder: &str| dir.join(name).join(folder);
        Folders {
            known: at("known"),
            drives: at("drives"),
            albums: at("albums"),
            pictures: at("pictures"),
        }
    }

    #[test]
    fn a_new_computer_learns_the_albums_of_a_drive_it_never_saw() {
        let dir = tempfile::tempdir().unwrap();
        let (laptop, next) = (computer(dir.path(), "one"), computer(dir.path(), "two"));
        let new_drive = dir.path().join("new");
        let new_copy = Library::open_or_create(&new_drive).unwrap();
        let new_copy = new_copy.identity().copy.clone();
        let old = dir.path().join("Photos 1979");
        let Identity { library, copy } = Library::open_or_create(&old).unwrap().identity().clone();
        let photos = vec![Seen {
            id: 7,
            day: 722_000,
        }];
        let album = |name: &str| AlbumSeen {
            name: name.to_string(),
            folder: format!("1979/1979-12 {name}"),
            bytes: 10,
            given: Default::default(),
            photos: photos.clone(),
            pictures: vec![7],
            shares: vec![],
        };
        let albums = |names: &[&str], read_at| DriveAlbums {
            library: library.clone(),
            copy: copy.clone(),
            root: old.clone(),
            kind: DiskKind::External,
            read_at,
            albums: names.iter().map(|name| album(name)).collect(),
        };
        let seen = DriveSeen {
            disk: Disk {
                id: "a disk".to_string(),
                kind: DiskKind::External,
            },
            room: Room::default(),
            photos: photos.clone(),
        };
        let picture = Thumbnail {
            jpeg: b"small".to_vec(),
            orientation: 1,
            photo_size: None,
        };
        let is_kept = |on: &Folders, album: &str| {
            kept::album_pictures_file(&on.pictures, &copy, album).exists()
        };

        let both = albums(&["Christmas", "Easter"], 10);
        kept::keep_albums(&laptop.albums, &both).unwrap();
        kept::keep_drive_at(&laptop.drives, &old, &copy, &seen).unwrap();
        for name in ["Christmas", "Easter"] {
            let pictures = std::slice::from_ref(&picture);
            kept::keep_album_pictures(&laptop.pictures, &copy, name, pictures).unwrap();
        }
        exchange_on(&laptop, &old, &copy).unwrap();
        exchange_on(&laptop, &new_drive, &new_copy).unwrap();

        let learnt = exchange_on(&next, &new_drive, &new_copy).unwrap();
        assert_eq!(learnt, std::slice::from_ref(&old));
        assert_eq!(kept::albums(&next.albums, &copy).unwrap(), Some(both));
        let there = kept::drives_at(&next.drives, &old).unwrap();
        assert_eq!(there, [(Some(copy.clone()), seen)]);
        assert!(is_kept(&next, "Christmas") && is_kept(&next, "Easter"));
        // Nothing new, nothing learnt.
        assert!(
            exchange_on(&next, &new_drive, &new_copy)
                .unwrap()
                .is_empty()
        );

        // An album that left the drive leaves the other computer too.
        let one = albums(&["Christmas"], 20);
        kept::keep_albums(&laptop.albums, &one).unwrap();
        exchange_on(&laptop, &old, &copy).unwrap();
        exchange_on(&laptop, &new_drive, &new_copy).unwrap();
        exchange_on(&next, &new_drive, &new_copy).unwrap();
        assert_eq!(kept::albums(&next.albums, &copy).unwrap(), Some(one));
        assert!(is_kept(&next, "Christmas") && !is_kept(&next, "Easter"));

        elsewhere::forget(&laptop.known, &copy, now()).unwrap();
        kept::forget(&laptop.albums, &copy).unwrap();
        exchange_on(&laptop, &new_drive, &new_copy).unwrap();
        assert!(
            exchange_on(&next, &new_drive, &new_copy)
                .unwrap()
                .is_empty()
        );
        assert_eq!(kept::albums(&next.albums, &copy).unwrap(), None);
        assert!(!is_kept(&next, "Christmas"));
    }
}
