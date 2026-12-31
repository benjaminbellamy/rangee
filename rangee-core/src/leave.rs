//! Frees a copy of the albums it is to hold no longer. This deletes files
//! for good, on the copy only: a photo goes once the other drive was seen
//! to hold it, by reading it there again. Whatever could not be found or
//! was not the same there stays on the copy, and is told.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::albums::{by_photo, companions_among};
use crate::folder_db::{FileRecord, FolderDb, RANGEE_DIR, TRASH_DIR, listed_exports};
use crate::hash::{hash_file, hash_file_from_drive};
use crate::kept_albums::KeptAlbums;
use crate::library_db::{AlbumTarget, Library, discover_albums};
use crate::lock;
use crate::sync::{SyncEvent, Synced, compare, sync};
use crate::thumbs::ThumbStore;
use crate::xmp::{is_own, read_sidecar, sidecar_name};
use crate::{Error, Result};

/// Where an album waits for its files to be deleted, under the `.rangee`
/// folder of the copy. It gets there in one step: a copy unplugged
/// meanwhile holds the album whole, or no longer.
const LEAVING_DIR: &str = "leaving";

/// Why a photo stays on the copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhotoStays {
    /// The other drive does not hold one of its files.
    Missing,
    /// One of its files is not the same there, or went bad.
    Differs,
    /// One of its files could not be read there.
    Unreadable(String),
    /// Something said of it on the copy did not reach the other drive.
    SaidHereOnly,
}

/// Why a whole album stays on the copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlbumStays {
    /// So many files are in its trash.
    InTrash(usize),
    /// It holds these files, which are no photos of rangée, and which the
    /// other drive has not, or not the same.
    OtherFiles(Vec<String>),
    /// The other drive holds nothing of it.
    OnlyHere,
}

/// What became of an album that was to leave the copy.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Left {
    /// The drive it was to leave.
    pub drive: PathBuf,
    /// `None` for the photos filed by day, without an album.
    pub album: Option<String>,
    /// The photos deleted from the copy, and the size of their files.
    pub photos: usize,
    pub bytes: u64,
    /// The photos that stay, by folder and name.
    pub kept: Vec<(String, String, PhotoStays)>,
    pub stays: Option<AlbumStays>,
}

/// What freeing a copy did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Freed {
    pub synced: Synced,
    pub left: Vec<Left>,
    /// It was stopped: what is left goes the next time.
    pub stopped: bool,
}

/// Syncs the two drives, then deletes from each the albums that are to leave
/// it, once the other was seen to hold them. An album that is to leave both
/// goes from the copy only: `main` is then the last to hold it. Nothing is
/// recorded as deleted: a later sync does not take these photos for thrown
/// away.
pub fn free_copy(
    main: &Path,
    copy: &Path,
    when: &str,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(SyncEvent),
) -> Result<Freed> {
    for root in [main, copy] {
        lock::refuse(root)?;
    }
    // Left by a computer that went off meanwhile.
    end_waiting(main)?;
    end_waiting(copy)?;
    free_once(main, copy, when, cancel, on_event)
}

/// Lets come the albums that waited for the room of those that left.
pub(crate) fn end_waiting(copy: &Path) -> Result<()> {
    let mut choice = KeptAlbums::read(copy)?;
    if choice.waiting {
        choice.waiting = false;
        choice.write(copy)?;
    }
    Ok(())
}

/// The same, whether those that come wait or not.
pub(crate) fn free_once(
    main: &Path,
    copy: &Path,
    when: &str,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(SyncEvent),
) -> Result<Freed> {
    empty_leaving(main)?;
    empty_leaving(copy)?;
    let mut freed = Freed {
        synced: sync(main, copy, when, cancel, on_event)?,
        ..Freed::default()
    };
    if freed.synced.to_here.stopped || freed.synced.to_there.stopped {
        freed.stopped = true;
        return Ok(freed);
    }
    // One after the other: the second finds what the first left.
    for (keeper, leaver) in [(main, copy), (copy, main)] {
        if !freed.stopped {
            free_one(keeper, leaver, cancel, on_event, &mut freed)?;
        }
    }
    Ok(freed)
}

/// Deletes from the drive at `copy` the albums that are to leave it, as far as
/// the one at `main` holds them.
fn free_one(
    main: &Path,
    copy: &Path,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(SyncEvent),
    freed: &mut Freed,
) -> Result<()> {
    let mut choice = KeptAlbums::read(copy)?;
    if choice.leaving.is_empty() {
        return Ok(());
    }
    // What the sync could not carry to the other drive.
    let said_here_only: BTreeSet<(String, String)> = compare(main, copy)?
        .said_there
        .into_iter()
        .map(|said| (said.folder, said.stem.to_lowercase()))
        .collect();
    let mut groups: BTreeMap<Option<String>, Vec<AlbumTarget>> = choice
        .leaving
        .iter()
        .map(|name| (name.clone(), Vec::new()))
        .collect();
    for folder in discover_albums(copy)? {
        if let Some(folders) = groups.get_mut(&folder.name().map(str::to_string)) {
            folders.push(folder);
        }
    }
    let mut library = Library::open_or_create(copy)?;
    for (album, folders) in groups {
        let mut left = Left {
            drive: copy.to_path_buf(),
            album: album.clone(),
            ..Left::default()
        };
        // Each day without an album stands for itself; the folders of an
        // album go together.
        let parts: Vec<Vec<AlbumTarget>> = match album {
            Some(_) if folders.is_empty() => Vec::new(),
            Some(_) => vec![folders],
            None => folders.into_iter().map(|folder| vec![folder]).collect(),
        };
        for folders in parts {
            let looked = Looked {
                main,
                copy,
                said_here_only: &said_here_only,
            };
            if !looked.free(&folders, &mut library, &mut left, cancel, on_event)? {
                freed.left.push(left);
                freed.stopped = true;
                return Ok(());
            }
        }
        if left.kept.is_empty() && left.stays.is_none() {
            choice.leaving.remove(&left.album);
            choice.write(copy)?;
        }
        freed.left.push(left);
    }
    Ok(())
}

/// The two drives, as an album is looked at before it leaves the copy.
struct Looked<'a> {
    main: &'a Path,
    copy: &'a Path,
    said_here_only: &'a BTreeSet<(String, String)>,
}

impl Looked<'_> {
    /// Deletes from the copy what may leave of an album, whose folders are
    /// `folders`. Tells whether it went to the end; stopped, it deleted
    /// nothing.
    fn free(
        &self,
        folders: &[AlbumTarget],
        library: &mut Library,
        left: &mut Left,
        cancel: &AtomicBool,
        on_event: &mut dyn FnMut(SyncEvent),
    ) -> Result<bool> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let roots: BTreeSet<String> = folders
            .iter()
            .map(|folder| folder.album_root().unwrap_or(folder.relative_path()))
            .collect();
        let there = |folder: &AlbumTarget| self.main.join(folder.relative_path()).join(RANGEE_DIR);
        if !folders.iter().any(|folder| there(folder).is_dir()) {
            left.stays = Some(AlbumStays::OnlyHere);
            return Ok(true);
        }
        if let Some(stays) = self.why_whole(folders, &roots)? {
            left.stays = Some(stays);
            return Ok(true);
        }
        let mut going: Vec<(&AlbumTarget, Vec<Vec<FileRecord>>)> = Vec::new();
        let mut staying = Vec::new();
        for folder in folders {
            let place = folder.relative_path();
            let there = records(&self.main.join(&place))?;
            let mut photos = Vec::new();
            for files in by_photo(FolderDb::open_read_only(&self.copy.join(&place))?.files()?) {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(false);
                }
                match self.why_photo(&place, &files, &there, on_event) {
                    Some(why) => staying.push((place.clone(), files[0].stem.clone(), why)),
                    None => photos.push(files),
                }
            }
            going.push((folder, photos));
        }
        for files in going.iter().flat_map(|(_, photos)| photos) {
            left.photos += 1;
            left.bytes += files.iter().map(|file| file.size).sum::<u64>();
        }
        if staying.is_empty() {
            self.delete_whole(folders, &roots, library)?;
        } else {
            for (folder, photos) in going {
                self.delete_photos(folder, &photos, library)?;
            }
        }
        left.kept.extend(staying);
        Ok(true)
    }

    /// Why none of an album may leave, if so.
    fn why_whole(
        &self,
        folders: &[AlbumTarget],
        roots: &BTreeSet<String>,
    ) -> Result<Option<AlbumStays>> {
        let mut photos: BTreeSet<String> = BTreeSet::new();
        let mut sidecars: BTreeSet<String> = BTreeSet::new();
        let mut in_trash = 0;
        for folder in folders {
            let place = folder.relative_path();
            let db = FolderDb::open_read_only(&self.copy.join(&place))?;
            for file in db.files()? {
                sidecars.insert(format!("{place}/{}", sidecar_name(&file.stem)));
                photos.insert(format!("{place}/{}", file.name));
            }
            let trash = format!("{place}/{RANGEE_DIR}/{TRASH_DIR}");
            let mut trashed = Vec::new();
            if self.copy.join(&trash).is_dir() {
                files_under(self.copy, &trash, &mut trashed)?;
            }
            in_trash += trashed.len().max(db.trashed()?.len());
        }
        if in_trash > 0 {
            return Ok(Some(AlbumStays::InTrash(in_trash)));
        }
        let mut found = Vec::new();
        for root in roots {
            files_under(self.copy, root, &mut found)?;
        }
        let mut others = Vec::new();
        for place in found {
            if photos.contains(&place) {
                continue;
            }
            let (there, here) = (self.main.join(&place), self.copy.join(&place));
            let same = same_file(&there, &here)?
                || (sidecars.contains(&place) && says_the_same(&there, &here)?);
            if !same {
                others.push(place);
            }
        }
        Ok((!others.is_empty()).then_some(AlbumStays::OtherFiles(others)))
    }

    /// Why a photo may not leave, if so: each of its files is read again on
    /// the other drive.
    fn why_photo(
        &self,
        place: &str,
        files: &[FileRecord],
        there: &BTreeMap<String, FileRecord>,
        on_event: &mut dyn FnMut(SyncEvent),
    ) -> Option<PhotoStays> {
        if self
            .said_here_only
            .contains(&(place.to_string(), files[0].stem.to_lowercase()))
        {
            return Some(PhotoStays::SaidHereOnly);
        }
        on_event(SyncEvent::Checking(place, &files[0].stem));
        for file in files {
            let Some(held) = there.get(&file.name.to_lowercase()) else {
                return Some(PhotoStays::Missing);
            };
            if held.sha256 != file.sha256 {
                return Some(PhotoStays::Differs);
            }
            match hash_file_from_drive(&self.main.join(place).join(&held.name)) {
                Ok(sha256) if sha256 == file.sha256 => on_event(SyncEvent::Bytes(file.size)),
                Ok(_) => return Some(PhotoStays::Differs),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    return Some(PhotoStays::Missing);
                }
                Err(error) => return Some(PhotoStays::Unreadable(error.to_string())),
            }
        }
        None
    }

    fn delete_whole(
        &self,
        folders: &[AlbumTarget],
        roots: &BTreeSet<String>,
        library: &mut Library,
    ) -> Result<()> {
        let leaving = self.copy.join(RANGEE_DIR).join(LEAVING_DIR);
        fs::create_dir_all(&leaving).map_err(Error::io(&leaving))?;
        for (index, root) in roots.iter().enumerate() {
            let from = self.copy.join(root);
            fs::rename(&from, leaving.join(index.to_string())).map_err(Error::io(&from))?;
            remove_empty_parents(self.copy, &from)?;
        }
        for folder in folders {
            library.forget_album(&folder.relative_path())?;
        }
        empty_leaving(self.copy)
    }

    /// Deletes some photos of a folder, with the files that are about them.
    fn delete_photos(
        &self,
        folder: &AlbumTarget,
        photos: &[Vec<FileRecord>],
        library: &mut Library,
    ) -> Result<()> {
        let dir = self.copy.join(folder.relative_path());
        let exports = listed_exports(&dir)?;
        let mut db = FolderDb::open_or_create(&dir)?;
        let thumbs = ThumbStore::open_or_create(&dir)?;
        for files in photos {
            // First: the database never tells of a file that is not there.
            db.forget_photo(&files[0].stem)?;
            thumbs.remove(&files[0].stem)?;
            let about = companions_among(&dir, &exports, files);
            for name in files.iter().map(|file| &file.name).chain(&about) {
                let path = dir.join(name);
                fs::remove_file(&path).map_err(Error::io(&path))?;
            }
        }
        db.write_manifest_and_state()?;
        library.refresh_from(folder, &db)
    }
}

/// The files the folder at `dir` holds, by name in lower case; none when
/// there is no such folder.
fn records(dir: &Path) -> Result<BTreeMap<String, FileRecord>> {
    if !dir.join(RANGEE_DIR).is_dir() {
        return Ok(BTreeMap::new());
    }
    Ok(FolderDb::open_read_only(dir)?
        .files()?
        .into_iter()
        .map(|file| (file.name.to_lowercase(), file))
        .collect())
}

/// Adds the place, from `root`, of every file under the folder at `place`,
/// but for what rangée keeps of its own.
fn files_under(root: &Path, place: &str, found: &mut Vec<String>) -> Result<()> {
    let dir = root.join(place);
    for entry in fs::read_dir(&dir).map_err(Error::io(&dir))? {
        let entry = entry.map_err(Error::io(&dir))?;
        // One that cannot be written as text is told as it can be, and is
        // then found nowhere else: it stays.
        let name = entry.file_name().to_string_lossy().into_owned();
        let below = format!("{place}/{name}");
        if !entry.file_type().map_err(Error::io(&dir))?.is_dir() {
            found.push(below);
        } else if name != RANGEE_DIR {
            files_under(root, &below, found)?;
        }
    }
    Ok(())
}

/// Whether the two files hold the same; not when either is missing or is
/// no plain file.
fn same_file(there: &Path, here: &Path) -> Result<bool> {
    for path in [there, here] {
        match fs::symlink_metadata(path) {
            Ok(metadata) if metadata.is_file() => {}
            Ok(_) => return Ok(false),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(Error::io(path)(error)),
        }
    }
    Ok(hash_file(there).map_err(Error::io(there))? == hash_file(here).map_err(Error::io(here))?)
}

/// Whether the XMP file at `here` holds nothing but what rangée writes, and
/// says of its photo what the one at `there` does.
fn says_the_same(there: &Path, here: &Path) -> Result<bool> {
    let text = fs::read_to_string(here).map_err(Error::io(here))?;
    // One nothing can be made of is the file of someone else.
    if !is_own(&text).unwrap_or(false) {
        return Ok(false);
    }
    Ok(read_sidecar(here)?.unwrap_or_default() == read_sidecar(there)?.unwrap_or_default())
}

/// Removes the folders left empty above what was at `gone`.
fn remove_empty_parents(root: &Path, gone: &Path) -> Result<()> {
    let mut left = gone.parent();
    while let Some(dir) = left.filter(|dir| *dir != root)
        && fs::read_dir(dir).map_err(Error::io(dir))?.next().is_none()
    {
        fs::remove_dir(dir).map_err(Error::io(dir))?;
        left = dir.parent();
    }
    Ok(())
}

/// Deletes the albums that wait for it, also those a stopped run left.
fn empty_leaving(copy: &Path) -> Result<()> {
    let leaving: PathBuf = copy.join(RANGEE_DIR).join(LEAVING_DIR);
    match fs::remove_dir_all(&leaving) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(Error::io(&leaving)(error)),
        _ => Ok(()),
    }
}
