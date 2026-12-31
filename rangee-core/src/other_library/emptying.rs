//! Empties a drive for the next trip: deletes from its trash the photos the
//! drive at home holds, each read there and found the same first.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use super::{Fate, Holdings, Looked, check_other, fate_of, holdings, renamed};
use crate::albums::by_photo;
use crate::brought_home::{self, BroughtHome};
use crate::folder_db::{self, FileRecord, FolderDb, RANGEE_DIR, Said, listed_exports};
use crate::hash::hash_file_from_drive;
use crate::library_db::{AlbumTarget, Library, discover_albums};
use crate::lock;
use crate::{Error, Result};

/// Why a photo in the trash of the other library is not to be deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stays {
    /// It was thrown away: there without ever being brought, or here since.
    ThrownAway,
    /// It was brought, and this library no longer holds all its files.
    MissingHere,
    /// Something said or made of it there is not here.
    MoreThere,
    /// A file of it here cannot be read, or is no longer the same.
    DamagedHere,
}

/// A photo that stays in its trash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staying {
    /// Its folder there, from the root of the drive with `/`.
    pub folder: String,
    pub stem: String,
    /// What its files weigh.
    pub bytes: u64,
    pub why: Stays,
}

/// What the trashes of the other library hold, or what emptying them did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Emptying {
    /// The photos that can be deleted, or were.
    pub photos: usize,
    /// What their files weigh.
    pub bytes: u64,
    pub staying: Vec<Staying>,
    /// It was stopped before the end: what is left can be deleted the next
    /// time.
    pub stopped: bool,
}

/// A photo in a trash there that this library holds with all that goes
/// with it, and where its files are here, each with its checksum.
struct Safe {
    files: Vec<FileRecord>,
    here: Vec<(PathBuf, String)>,
}

impl Safe {
    fn bytes(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }
}

/// Whether what is said and made of a photo of the trash at `trash` is
/// here, or was made anew here since.
fn nothing_more_there(trash: &Path, files: &[FileRecord], fate: &Fate, here: &Path) -> bool {
    let Fate::Held {
        folder,
        stem,
        said,
        beside,
        differing,
        ..
    } = fate
    else {
        return false;
    };
    let changed = |path: &Path| fs::metadata(path).and_then(|metadata| metadata.modified());
    let later_here = |name: &String| {
        let ours = here.join(folder).join(renamed(name, &files[0].stem, stem));
        matches!(
            (changed(&ours), changed(&trash.join(name))),
            (Ok(ours), Ok(theirs)) if ours > theirs
        )
    };
    said.is_empty() && beside.is_empty() && differing.iter().all(later_here)
}

/// The photos in the trash of the folder `folder` of the library at
/// `there`: those that are safe here, and those that stay. Their content is
/// not read.
fn sort_trash(
    held: &Holdings,
    brought: &HashSet<String>,
    here: &Path,
    there: &Path,
    folder: &str,
) -> Result<(Vec<Safe>, Vec<Staying>)> {
    let dir = there.join(folder);
    let trash = dir.join(RANGEE_DIR).join(folder_db::TRASH_DIR);
    let (mut safe, mut staying) = (Vec::new(), Vec::new());
    let photos = by_photo(
        FolderDb::open_read_only(&dir)?
            .trashed()?
            .into_iter()
            .map(|file| file.record),
    );
    if photos.is_empty() {
        return Ok((safe, staying));
    }
    let exports = listed_exports(&trash)?;
    let mut said: HashMap<String, Vec<(Said, String)>> = HashMap::new();
    // An earlier rangée kept nothing beside the photos in the trash.
    if trash.join(RANGEE_DIR).is_dir() {
        for (stem, kind, at) in FolderDb::open_read_only(&trash)?.changed()? {
            said.entry(stem.to_lowercase())
                .or_default()
                .push((kind, at));
        }
    }
    for files in photos {
        let stem = files[0].stem.clone();
        let looked = Looked {
            dir: &trash,
            files: &files,
            exports: &exports,
            said: said
                .get(&stem.to_lowercase())
                .map_or(&[][..], Vec::as_slice),
        };
        let fate = fate_of(&looked, held, here)?;
        let ours: Option<Vec<_>> = files
            .iter()
            .map(|file| {
                let ours = held.files.get(&file.sha256)?;
                let folder = here.join(&held.folders[ours.folder].0);
                Some((folder.join(&ours.name), file.sha256.clone()))
            })
            .collect();
        let why = match (&fate, ours) {
            (Fate::ThrownAway, _) => Stays::ThrownAway,
            (Fate::New, _) if !files.iter().any(|file| brought.contains(&file.sha256)) => {
                Stays::ThrownAway
            }
            (Fate::New, _) | (_, None) => Stays::MissingHere,
            (Fate::Held { .. }, Some(ours)) => {
                if nothing_more_there(&trash, &files, &fate, here) {
                    safe.push(Safe { files, here: ours });
                    continue;
                }
                Stays::MoreThere
            }
        };
        staying.push(Staying {
            folder: folder.to_string(),
            stem,
            bytes: files.iter().map(|file| file.size).sum(),
            why,
        });
    }
    Ok((safe, staying))
}

/// What [`empty_brought`] would delete, as far as can be told without
/// reading the photos. Nothing is written on either drive.
pub fn look_at_trashes(here: &Path, there: &Path) -> Result<Emptying> {
    check_other(here, there)?;
    let held = holdings(here)?;
    let brought = brought_home::checksums(there)?;
    let mut found = Emptying::default();
    for target in discover_albums(there)? {
        let (safe, staying) = sort_trash(&held, &brought, here, there, &target.relative_path())?;
        found.photos += safe.len();
        found.bytes += safe.iter().map(Safe::bytes).sum::<u64>();
        found.staying.extend(staying);
    }
    Ok(found)
}

/// Deletes for good, from the trashes of the library at `there`, the photos
/// the library at `here` holds with all that goes with them: each file is
/// read here from the drive, and must be the same. The others stay, but for
/// those that were thrown away when `thrown_away` asks for them too. That
/// drive remembers the photos deleted, and its albums left with nothing go
/// to its trash. `on_bytes` is told how much was read.
pub fn empty_brought(
    here: &Path,
    there: &Path,
    thrown_away: bool,
    when: &str,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<Emptying> {
    lock::refuse(there)?;
    check_other(here, there)?;
    let held = holdings(here)?;
    let brought = brought_home::checksums(there)?;
    let mut library = Library::open_or_create(there)?;
    let mut done = Emptying::default();
    let mut emptied: BTreeMap<String, Vec<AlbumTarget>> = BTreeMap::new();
    for target in discover_albums(there)? {
        let folder = target.relative_path();
        let (safe, staying) = sort_trash(&held, &brought, here, there, &folder)?;
        let mut going: HashSet<String> = HashSet::new();
        let mut files = Vec::new();
        for photo in staying {
            if thrown_away && photo.why == Stays::ThrownAway {
                going.insert(photo.stem.to_lowercase());
            } else {
                done.staying.push(photo);
            }
        }
        if !going.is_empty() {
            files.extend(
                FolderDb::open_read_only(&there.join(&folder))?
                    .trashed()?
                    .iter()
                    .filter(|file| going.contains(&file.record.stem.to_lowercase()))
                    .map(|file| BroughtHome::new(&folder, &file.record)),
            );
        }
        for photo in safe {
            let mut same = true;
            for ((path, sha256), file) in photo.here.iter().zip(&photo.files) {
                if cancel.load(Ordering::Relaxed) {
                    // Of this folder nothing was deleted yet.
                    done.stopped = true;
                    return Ok(done);
                }
                same = same && hash_file_from_drive(path).is_ok_and(|found| found == *sha256);
                on_bytes(file.size);
            }
            let stem = photo.files[0].stem.clone();
            if same {
                going.insert(stem.to_lowercase());
                files.extend(
                    photo
                        .files
                        .iter()
                        .map(|record| BroughtHome::new(&folder, record)),
                );
            } else {
                done.staying.push(Staying {
                    folder: folder.clone(),
                    stem,
                    bytes: photo.bytes(),
                    why: Stays::DamagedHere,
                });
            }
        }
        if !going.is_empty() {
            // Before they go: stopped on the way, no photo is left unknown.
            brought_home::add(there, files)?;
            let gone =
                library.empty_trash_of(&target, &|stem| going.contains(&stem.to_lowercase()))?;
            done.photos += gone.photos;
            done.bytes += gone.bytes;
        }
        if let Some(name) = target.name() {
            emptied.entry(name.to_string()).or_default().push(target);
        }
    }
    for (name, folders) in emptied {
        if nothing_left(there, &folders)? {
            match library.trash_album(&name, when) {
                // Its folders are at several places of the drive: it stays.
                Ok(_) | Err(Error::AlbumScattered(_)) => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(done)
}

/// Whether these folders hold no photo, in their trash neither.
fn nothing_left(there: &Path, folders: &[AlbumTarget]) -> Result<bool> {
    for folder in folders {
        let db = FolderDb::open_read_only(&there.join(folder.relative_path()))?;
        if !db.files()?.is_empty() || !db.trashed()?.is_empty() {
            return Ok(false);
        }
    }
    Ok(true)
}
