//! What rangée keeps on this computer of each drive, for when it is not
//! connected: the four pictures of its card on the home page, and what it
//! held. The pictures of a sharing place are kept too, for when it does not
//! answer.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use gettextrs::gettext as tr;
use gtk::glib;
use rangee_core::album_memory::{AlbumAway, DriveAlbums};
use rangee_core::metadata::Thumbnail;
use rangee_core::tally::DriveSeen;

use crate::local_copies::Seen;

/// Where the pictures of all the cards are kept.
pub fn covers_folder() -> PathBuf {
    glib::user_cache_dir().join("rangee").join("covers")
}

/// Where what was looked at of a backup is kept, by the name of its storage.
pub fn backup_folder(storage: &str) -> PathBuf {
    file(
        &glib::user_cache_dir().join("rangee").join("backups"),
        storage,
    )
}

/// Where what the drives held is kept.
pub fn drives_folder() -> PathBuf {
    glib::user_data_dir().join("rangee").join("drives")
}

/// The file about a card: `of` is the path of the drive, or the address of
/// the sharing place, which may not do as a file name.
fn file(folder: &Path, of: &str) -> PathBuf {
    let name = glib::compute_checksum_for_string(glib::ChecksumType::Sha256, of)
        .expect("SHA-256 is known to GLib");
    folder.join(name.as_str())
}

/// Written whole or not at all, in place of what was kept before.
fn keep(folder: &Path, of: &str, content: &[u8]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    glib::file_set_contents(file(folder, of), content).map_err(io::Error::other)
}

fn damaged(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("{} is damaged", path.display()),
    )
}

/// What is kept, made sense of by `parsed`; `None` when nothing is.
fn read<T>(folder: &Path, of: &str, parsed: impl Fn(&[u8]) -> Option<T>) -> io::Result<Option<T>> {
    let path = file(folder, of);
    match fs::read(&path) {
        Ok(content) => parsed(&content).map(Some).ok_or_else(|| damaged(&path)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Deletes what is kept of a card that is no longer shown.
pub fn forget(folder: &Path, of: &str) -> io::Result<()> {
    match fs::remove_file(file(folder, of)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Keeps the pictures of a card.
pub fn keep_covers(folder: &Path, of: &str, covers: &[Thumbnail]) -> io::Result<()> {
    keep(folder, of, &written(covers))
}

/// The pictures kept of a card: none when it was never seen.
pub fn covers(folder: &Path, of: &str) -> io::Result<Vec<Thumbnail>> {
    Ok(read(folder, of, parsed)?.unwrap_or_default())
}

/// Keeps what a drive holds.
pub fn keep_drive(folder: &Path, of: &str, seen: &DriveSeen) -> io::Result<()> {
    keep(folder, of, seen.to_text().as_bytes())
}

/// What a drive held when it was last connected, if it ever was.
pub fn drive(folder: &Path, of: &str) -> io::Result<Option<DriveSeen>> {
    read(folder, of, |content| {
        DriveSeen::from_text(std::str::from_utf8(content).ok()?)
    })
}

/// How the file about a place starts, when it names the drives that were
/// there: each a copy of a library, the last one first. Those kept by an
/// earlier rangée hold what the drive held instead.
const COPIES: &str = "copies\n";

fn copies_at(folder: &Path, root: &Path) -> io::Result<Vec<String>> {
    let of = root.display().to_string();
    let copies = read(folder, &of, |content| {
        let text = std::str::from_utf8(content).ok()?;
        let copies = text.strip_prefix(COPIES).unwrap_or_default();
        Some(copies.lines().map(str::to_string).collect())
    })?;
    Ok(copies.unwrap_or_default())
}

/// Keeps what the drive at `root`, which is this copy, holds. Several drives
/// may come at one place, one after the other.
pub fn keep_drive_at(folder: &Path, root: &Path, copy: &str, seen: &DriveSeen) -> io::Result<()> {
    keep_drive(folder, copy, seen)?;
    let mut copies = copies_at(folder, root)?;
    copies.retain(|one| one != copy);
    copies.insert(0, copy.to_string());
    let text = format!("{COPIES}{}\n", copies.join("\n"));
    keep(folder, &root.display().to_string(), text.as_bytes())
}

/// What each of the drives that were at `root` held, the last one first, with
/// the copy it is unless an earlier rangée kept it.
pub fn drives_at(folder: &Path, root: &Path) -> io::Result<Vec<(Option<String>, DriveSeen)>> {
    let copies = copies_at(folder, root)?;
    if copies.is_empty() {
        let seen = drive(folder, &root.display().to_string())?;
        return Ok(seen.into_iter().map(|seen| (None, seen)).collect());
    }
    let mut drives = Vec::new();
    for copy in copies {
        if let Some(seen) = drive(folder, &copy)? {
            drives.push((Some(copy), seen));
        }
    }
    Ok(drives)
}

/// Forgets the drives that were at `root`, but for those last seen at another
/// place, which their `albums` tell.
pub fn forget_drives_at(folder: &Path, albums_folder: &Path, root: &Path) -> io::Result<()> {
    for copy in last_seen_at(folder, albums_folder, root)? {
        forget(folder, &copy)?;
    }
    forget(folder, &root.display().to_string())
}

/// The drives that were at `root` and were not seen at another place since,
/// which their `albums` tell.
pub fn last_seen_at(folder: &Path, albums_folder: &Path, root: &Path) -> io::Result<Vec<String>> {
    let mut there = Vec::new();
    for copy in copies_at(folder, root)? {
        if albums(albums_folder, &copy)?.is_none_or(|drive| drive.root == root) {
            there.push(copy);
        }
    }
    Ok(there)
}

/// Where what the copies of the drives held of each album is kept.
pub fn copies_folder() -> PathBuf {
    glib::user_data_dir().join("rangee").join("copies")
}

/// Keeps what a copy holds of each album.
pub fn keep_copy(folder: &Path, root: &Path, seen: &Seen) -> io::Result<()> {
    keep(
        folder,
        &root.display().to_string(),
        seen.to_text().as_bytes(),
    )
}

/// What a copy held of each album when it was last read, if it ever was.
pub fn copy(folder: &Path, root: &Path) -> io::Result<Option<Seen>> {
    read(folder, &root.display().to_string(), |content| {
        Seen::from_text(std::str::from_utf8(content).ok()?)
    })
}

/// Where the albums of the drives are remembered, a file for each drive.
pub fn albums_folder() -> PathBuf {
    glib::user_data_dir().join("rangee").join("albums")
}

/// Where the albums shared by a link are remembered, a folder for each
/// library.
pub fn shares_folder() -> PathBuf {
    glib::user_data_dir().join("rangee").join("shares")
}

/// Each of the folders they are remembered in; none before any was shared.
pub fn shares(folder: &Path) -> Vec<io::Result<PathBuf>> {
    match fs::read_dir(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => vec![Err(error)],
        Ok(entries) => (entries.map(|entry| entry.map(|entry| entry.path()))).collect(),
    }
}

/// Where the pictures of those albums are. Not in the cache: while a drive is
/// away, nothing can make them again.
pub fn pictures_folder() -> PathBuf {
    glib::user_data_dir().join("rangee").join("album-pictures")
}

/// Keeps what the albums of a drive are.
pub fn keep_albums(folder: &Path, drive: &DriveAlbums) -> io::Result<()> {
    keep(folder, &drive.copy, drive.to_text().as_bytes())
}

fn albums_of(content: &[u8]) -> Option<DriveAlbums> {
    DriveAlbums::from_text(std::str::from_utf8(content).ok()?)
}

/// The albums of the drive that is this copy, if it was ever read.
pub fn albums(folder: &Path, copy: &str) -> io::Result<Option<DriveAlbums>> {
    read(folder, copy, albums_of)
}

/// The albums of every drive ever read, and why some cannot be told.
pub fn all_albums(folder: &Path) -> (Vec<DriveAlbums>, Vec<io::Error>) {
    let files = match fs::read_dir(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Default::default(),
        Err(error) => return (Vec::new(), vec![error]),
        Ok(files) => files,
    };
    let (mut drives, mut errors) = (Vec::new(), Vec::new());
    for entry in files {
        let content = entry.and_then(|entry| Ok((fs::read(entry.path())?, entry.path())));
        match content.map(|(content, path)| (albums_of(&content), path)) {
            Ok((Some(drive), _)) => drives.push(drive),
            Ok((None, path)) => errors.push(damaged(&path)),
            Err(error) => errors.push(error),
        }
    }
    (drives, errors)
}

/// What a drive is called whose backup is of this `library`: as the backup
/// tells, else as it was when it was last read here.
pub fn drive_called(library: &str, told: Option<&str>) -> String {
    if let Some(told) = told {
        return told.to_string();
    }
    // One that cannot be read is told elsewhere.
    let (drives, _) = all_albums(&albums_folder());
    let known = drives.iter().find(|drive| drive.library == library);
    let name = known.and_then(|drive| drive.root.file_name());
    name.map_or_else(
        || tr("A library without a name"),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// What the pictures of an album of a drive are kept as.
fn pictures_of(copy: &str, album: &str) -> String {
    format!("{copy}\n{album}")
}

/// The file they are kept in.
pub fn album_pictures_file(folder: &Path, copy: &str, album: &str) -> PathBuf {
    file(folder, &pictures_of(copy, album))
}

pub fn keep_album_pictures(
    folder: &Path,
    copy: &str,
    album: &str,
    pictures: &[Thumbnail],
) -> io::Result<()> {
    keep_covers(folder, &pictures_of(copy, album), pictures)
}

/// The pictures of an album that is away.
pub fn album_pictures(folder: &Path, away: &AlbumAway) -> io::Result<Vec<Thumbnail>> {
    match away.holders.first() {
        Some(holder) => covers(folder, &pictures_of(&holder.copy, &away.album.name)),
        None => Ok(Vec::new()),
    }
}

/// Deletes the pictures of an album that left its drive.
pub fn forget_album_pictures(folder: &Path, copy: &str, album: &str) -> io::Result<()> {
    forget(folder, &pictures_of(copy, album))
}

/// Forgets that the drive that is this `copy` holds an album, and its photos.
pub fn forget_album(
    drives: &Path,
    albums_folder: &Path,
    pictures: &Path,
    copy: &str,
    album: &str,
) -> io::Result<()> {
    let Some(mut known) = albums(albums_folder, copy)? else {
        return Ok(());
    };
    let mut seen = drive(drives, copy)?;
    if known.forget(album, seen.as_mut()) {
        if let Some(seen) = &seen {
            keep_drive(drives, copy, seen)?;
        }
        keep_albums(albums_folder, &known)?;
        forget_album_pictures(pictures, copy, album)?;
    }
    Ok(())
}

/// Forgets the albums of the drives that were at this place.
pub fn forget_albums_at(albums: &Path, pictures: &Path, root: &Path) -> io::Result<()> {
    let (drives, _) = all_albums(albums);
    for drive in drives.iter().filter(|drive| drive.root == root) {
        for album in &drive.albums {
            forget_album_pictures(pictures, &drive.copy, &album.name)?;
        }
        forget(albums, &drive.copy)?;
    }
    Ok(())
}

/// Each picture is a line that describes it, then its JPEG.
fn written(covers: &[Thumbnail]) -> Vec<u8> {
    let mut content = Vec::new();
    for cover in covers {
        let (width, height) = cover.photo_size.unwrap_or((0, 0));
        let line = format!(
            "{} {width} {height} {}\n",
            cover.orientation,
            cover.jpeg.len()
        );
        content.extend_from_slice(line.as_bytes());
        content.extend_from_slice(&cover.jpeg);
    }
    content
}

fn parsed(mut content: &[u8]) -> Option<Vec<Thumbnail>> {
    let mut covers = Vec::new();
    while !content.is_empty() {
        let end = content.iter().position(|byte| *byte == b'\n')?;
        let numbers: Vec<u32> = std::str::from_utf8(&content[..end])
            .ok()?
            .split(' ')
            .map(|number| number.parse().ok())
            .collect::<Option<_>>()?;
        let [orientation, width, height, length] = numbers[..] else {
            return None;
        };
        let (jpeg, rest) = content[end + 1..].split_at_checked(length as usize)?;
        covers.push(Thumbnail {
            jpeg: jpeg.to_vec(),
            orientation,
            photo_size: (width > 0 && height > 0).then_some((width, height)),
        });
        content = rest;
    }
    Some(covers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rangee_core::disk::DiskKind;

    const DRIVE: &str = "/run/media/me/Photos";

    fn pictures() -> Vec<Thumbnail> {
        vec![
            Thumbnail {
                jpeg: b"one\n8 1 1 3\nstill one".to_vec(),
                orientation: 6,
                photo_size: Some((6000, 4000)),
            },
            Thumbnail {
                jpeg: b"two".to_vec(),
                orientation: 1,
                photo_size: None,
            },
        ]
    }

    #[test]
    fn pictures_are_read_as_they_were_kept_each_card_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("covers");
        assert_eq!(covers(&folder, DRIVE).unwrap(), []);

        keep_covers(&folder, DRIVE, &pictures()).unwrap();
        keep_covers(&folder, "https://photos.example", &pictures()[1..]).unwrap();

        assert_eq!(covers(&folder, DRIVE).unwrap(), pictures());
        assert_eq!(
            covers(&folder, "https://photos.example").unwrap(),
            pictures()[1..]
        );
        keep_covers(&folder, DRIVE, &pictures()[..1]).unwrap();
        assert_eq!(covers(&folder, DRIVE).unwrap(), pictures()[..1]);
    }

    #[test]
    fn a_card_removed_from_the_page_leaves_no_picture_on_the_computer() {
        let dir = tempfile::tempdir().unwrap();
        keep_covers(dir.path(), DRIVE, &pictures()).unwrap();

        forget(dir.path(), DRIVE).unwrap();

        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
        forget(dir.path(), DRIVE).unwrap();
    }

    #[test]
    fn what_a_drive_held_is_remembered() {
        use rangee_core::disk::{Disk, DiskKind};
        use rangee_core::tally::{Room, Seen};
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(drive(dir.path(), DRIVE).unwrap(), None);
        let seen = DriveSeen {
            disk: Disk {
                id: "a disk".to_string(),
                kind: DiskKind::External,
            },
            room: Room::default(),
            photos: vec![Seen { id: 7, day: 1 }],
        };
        keep_drive(dir.path(), DRIVE, &seen).unwrap();
        assert_eq!(drive(dir.path(), DRIVE).unwrap(), Some(seen));
    }

    #[test]
    fn two_drives_that_come_at_one_place_are_two() {
        use rangee_core::disk::{Disk, DiskKind};
        use rangee_core::tally::{Room, Seen};
        let dir = tempfile::tempdir().unwrap();
        let (folder, texts) = (dir.path().join("drives"), dir.path().join("albums"));
        let seen = |id: u64| DriveSeen {
            disk: Disk {
                id: format!("disk {id}"),
                kind: DiskKind::External,
            },
            room: Room::default(),
            photos: vec![Seen { id, day: 1 }],
        };
        let root = Path::new(DRIVE);
        assert_eq!(drives_at(&folder, root).unwrap(), []);
        // As an earlier rangée kept it.
        keep_drive(&folder, DRIVE, &seen(9)).unwrap();
        assert_eq!(drives_at(&folder, root).unwrap(), [(None, seen(9))]);

        keep_drive_at(&folder, root, "a", &seen(1)).unwrap();
        keep_drive_at(&folder, root, "b", &seen(2)).unwrap();
        keep_drive_at(&folder, root, "a", &seen(3)).unwrap();

        let named = |copy: &str, id| (Some(copy.to_string()), seen(id));
        assert_eq!(
            drives_at(&folder, root).unwrap(),
            [named("a", 3), named("b", 2)]
        );

        // The second one is now at another place.
        let other = Path::new("/media/other");
        keep_drive_at(&folder, other, "b", &seen(2)).unwrap();
        let moved = DriveAlbums {
            library: "library".to_string(),
            copy: "b".to_string(),
            root: other.into(),
            kind: DiskKind::External,
            read_at: 1,
            albums: vec![],
        };
        keep_albums(&texts, &moved).unwrap();

        forget_drives_at(&folder, &texts, root).unwrap();

        assert_eq!(drives_at(&folder, root).unwrap(), []);
        assert_eq!(drive(&folder, "a").unwrap(), None);
        assert_eq!(drives_at(&folder, other).unwrap(), [named("b", 2)]);
    }

    #[test]
    fn the_albums_of_a_drive_are_forgotten_with_it_and_not_those_of_another() {
        use rangee_core::album_memory::{AlbumSeen, Holder};
        let dir = tempfile::tempdir().unwrap();
        let (texts, shown) = (dir.path().join("albums"), dir.path().join("pictures"));
        assert!(all_albums(&texts).0.is_empty());
        let album = AlbumSeen {
            name: "Rome".to_string(),
            folder: "2026/2026-08 Rome".to_string(),
            bytes: 1,
            given: Default::default(),
            photos: vec![],
            pictures: vec![],
            shares: vec![],
        };
        let drive = |copy: &str, root: &str| DriveAlbums {
            library: "library".to_string(),
            copy: copy.to_string(),
            root: root.into(),
            kind: DiskKind::External,
            read_at: 1,
            albums: vec![album.clone()],
        };
        // Two drives that come at the same place, and another one.
        let drives = [
            drive("a", DRIVE),
            drive("b", DRIVE),
            drive("c", "/media/other"),
        ];
        for drive in &drives {
            keep_albums(&texts, drive).unwrap();
            keep_album_pictures(&shown, &drive.copy, "Rome", &pictures()).unwrap();
        }
        assert_eq!(all_albums(&texts).0.len(), 3);
        fs::write(texts.join("other"), "cut").unwrap();
        let (read, errors) = all_albums(&texts);
        assert_eq!((read.len(), errors.len()), (3, 1));

        forget_albums_at(&texts, &shown, Path::new(DRIVE)).unwrap();

        assert_eq!(all_albums(&texts).0, drives[2..]);
        assert_eq!(albums(&texts, "a").unwrap(), None);
        let away = |copy: &str| AlbumAway {
            album: album.clone(),
            holders: vec![Holder {
                copy: copy.to_string(),
                album: "Rome".to_string(),
                connected: false,
                root: DRIVE.into(),
                kind: DiskKind::External,
                read_at: 1,
            }],
            online: vec![],
            safety: None,
        };
        assert_eq!(album_pictures(&shown, &away("a")).unwrap(), []);
        assert_eq!(album_pictures(&shown, &away("c")).unwrap(), pictures());
    }

    #[test]
    fn a_forgotten_album_leaves_the_others_of_its_drive() {
        let dir = tempfile::tempdir().unwrap();
        let folder = |name: &str| dir.path().join(name);
        let (drives, texts, shown) = (folder("drives"), folder("albums"), folder("pictures"));
        let photo = |id| rangee_core::tally::Seen { id, day: 1 };
        let album = |name: &str, id| rangee_core::album_memory::AlbumSeen {
            name: name.to_string(),
            folder: format!("2026/2026-08 {name}"),
            bytes: 5,
            given: Default::default(),
            photos: vec![photo(id)],
            pictures: vec![],
            shares: vec![],
        };
        let drive_albums = DriveAlbums {
            library: "ours".to_string(),
            copy: "a".to_string(),
            root: DRIVE.into(),
            kind: DiskKind::External,
            read_at: 1,
            albums: vec![album("Rome", 1), album("Oslo", 2)],
        };
        let seen = DriveSeen {
            disk: rangee_core::disk::Disk {
                id: "disk".to_string(),
                kind: DiskKind::External,
            },
            room: Default::default(),
            photos: vec![photo(1), photo(2)],
        };
        keep_albums(&texts, &drive_albums).unwrap();
        keep_drive(&drives, "a", &seen).unwrap();
        let of = |name: &str| pictures_of("a", name);
        keep_covers(&shown, &of("Rome"), &pictures()).unwrap();
        keep_covers(&shown, &of("Oslo"), &pictures()).unwrap();

        forget_album(&drives, &texts, &shown, "a", "Rome").unwrap();
        // A drive never read has nothing to forget.
        forget_album(&drives, &texts, &shown, "b", "Rome").unwrap();

        assert_eq!(
            albums(&texts, "a").unwrap().unwrap().albums,
            [album("Oslo", 2)]
        );
        assert_eq!(drive(&drives, "a").unwrap().unwrap().photos, [photo(2)]);
        assert_eq!(covers(&shown, &of("Rome")).unwrap(), []);
        assert_eq!(covers(&shown, &of("Oslo")).unwrap(), pictures());
    }

    #[test]
    fn a_file_cut_short_is_told_and_shows_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let whole = written(&pictures());
        fs::write(file(dir.path(), DRIVE), &whole[..whole.len() - 1]).unwrap();

        let error = covers(dir.path(), DRIVE).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }
}
