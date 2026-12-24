//! Tells what differs between two copies of a library: the working drive
//! and another drive, or a folder of a network drive, that holds the same
//! photos. Nothing is written on either.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::folder_db::{FolderDb, Said};
use crate::gone;
use crate::identity::Identity;
use crate::library_db::discover_albums;
use crate::{Error, Result};

/// A file of a copy: its folder, from the root of the drive with `/`, and
/// its name there.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct FileAt {
    pub folder: String,
    pub name: String,
    pub size: u64,
}

/// A kind of thing said of a photo that one copy says since later than the
/// other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaidOf {
    pub folder: String,
    pub stem: String,
    pub kind: Said,
}

/// What differs between this copy and the other one. All empty: they are
/// the same.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Differences {
    /// Files only this copy holds, which the other never had: to copy
    /// there.
    pub to_there: Vec<FileAt>,
    /// Files only the other copy holds, which this one never had: to copy
    /// here.
    pub to_here: Vec<FileAt>,
    /// Files the other copy holds that left this one, for its trash or
    /// with their album: to move to the trash there.
    pub left_here: Vec<FileAt>,
    /// Files this copy holds that left the other one: to move to the trash
    /// here.
    pub left_there: Vec<FileAt>,
    /// Files of the same name and folder that are not the same on both.
    pub differ: Vec<FileAt>,
    /// What this copy says since later than the other.
    pub said_here: Vec<SaidOf>,
    /// What the other copy says since later than this one.
    pub said_there: Vec<SaidOf>,
}

impl Differences {
    pub fn is_empty(&self) -> bool {
        *self == Differences::default()
    }
}

/// What one folder of a copy holds and remembers.
#[derive(Default)]
struct Folder {
    /// By name in lower case: a name is one whatever its case.
    files: BTreeMap<String, Held>,
    /// The files that left it, by name in lower case and checksum, with
    /// when.
    gone: BTreeMap<(String, String), String>,
    /// When each kind of thing said of a photo last changed, by stem in
    /// lower case and kind.
    changed: BTreeMap<(String, &'static str), (String, Said, String)>,
}

struct Held {
    name: String,
    stem: String,
    size: u64,
    sha256: String,
    placed_at: String,
}

/// The folders of a copy, by place, and the files of the albums deleted
/// from it, by place of the file and checksum, with when.
struct Copy {
    folders: BTreeMap<String, Folder>,
    deleted: BTreeMap<(String, String), String>,
}

fn read_copy(root: &Path) -> Result<Copy> {
    let mut folders = BTreeMap::new();
    for album in discover_albums(root)? {
        let place = album.relative_path();
        let db = FolderDb::open_read_only(&root.join(&place))?;
        let placed: BTreeMap<String, String> = db.placed()?.into_iter().collect();
        let mut folder = Folder::default();
        for file in db.files()? {
            folder.files.insert(
                file.name.to_lowercase(),
                Held {
                    placed_at: placed.get(&file.name).cloned().unwrap_or_default(),
                    name: file.name,
                    stem: file.stem,
                    size: file.size,
                    sha256: file.sha256,
                },
            );
        }
        for left in db.gone()? {
            folder
                .gone
                .insert((left.name.to_lowercase(), left.sha256), left.at);
        }
        for (stem, kind, at) in db.changed()? {
            folder
                .changed
                .insert((stem.to_lowercase(), kind.as_str()), (stem, kind, at));
        }
        folders.insert(place, folder);
    }
    let deleted = gone::read(root)?
        .into_iter()
        .map(|file| ((file.place.to_lowercase(), file.sha256), file.at))
        .collect();
    Ok(Copy { folders, deleted })
}

/// Checks that the two drives are two copies of one library.
fn check_copies(here: &Path, there: &Path) -> Result<()> {
    let identity =
        |root: &Path| Identity::read(root)?.ok_or_else(|| Error::NoIdentity(root.to_path_buf()));
    let (ours, theirs) = (identity(here)?, identity(there)?);
    if ours.library != theirs.library {
        return Err(Error::OtherLibrary {
            here: here.to_path_buf(),
            there: there.to_path_buf(),
        });
    }
    if ours.copy == theirs.copy {
        return Err(Error::SameCopy {
            here: here.to_path_buf(),
            there: there.to_path_buf(),
        });
    }
    Ok(())
}

/// The files of `holder` that `other` lacks, sorted into those `other`
/// never had and those that left it. A file that left `other` and was
/// placed in `holder` since is one it never had: it came back.
fn lacking(holder: &Copy, other: &Copy, never_had: &mut Vec<FileAt>, left: &mut Vec<FileAt>) {
    for (place, folder) in &holder.folders {
        let there = other.folders.get(place);
        for (key, held) in &folder.files {
            if there.is_some_and(|there| there.files.contains_key(key)) {
                continue;
            }
            let left_at = match there {
                Some(there) => there.gone.get(&(key.clone(), held.sha256.clone())),
                None => other
                    .deleted
                    .get(&(format!("{place}/{key}").to_lowercase(), held.sha256.clone())),
            };
            let file = FileAt {
                folder: place.clone(),
                name: held.name.clone(),
                size: held.size,
            };
            match left_at {
                Some(left_at) if *left_at >= held.placed_at => left.push(file),
                _ => never_had.push(file),
            }
        }
    }
}

/// What differs between the copy at `here` and the one at `there`.
pub fn compare(here: &Path, there: &Path) -> Result<Differences> {
    check_copies(here, there)?;
    let (ours, theirs) = (read_copy(here)?, read_copy(there)?);
    let mut differences = Differences::default();
    lacking(
        &ours,
        &theirs,
        &mut differences.to_there,
        &mut differences.left_there,
    );
    lacking(
        &theirs,
        &ours,
        &mut differences.to_here,
        &mut differences.left_here,
    );
    for (place, folder) in &ours.folders {
        let Some(other) = theirs.folders.get(place) else {
            continue;
        };
        for (key, held) in &folder.files {
            if other
                .files
                .get(key)
                .is_some_and(|theirs| theirs.sha256 != held.sha256)
            {
                differences.differ.push(FileAt {
                    folder: place.clone(),
                    name: held.name.clone(),
                    size: held.size,
                });
            }
        }
        // Of the photos both hold: what each says since later.
        let stems = |folder: &Folder| -> BTreeSet<String> {
            folder
                .files
                .values()
                .map(|held| held.stem.to_lowercase())
                .collect()
        };
        let both: BTreeSet<String> = stems(folder).intersection(&stems(other)).cloned().collect();
        let newer = |from: &Folder, than: &Folder, said: &mut Vec<SaidOf>| {
            for (key, (stem, kind, at)) in &from.changed {
                if !both.contains(&key.0) {
                    continue;
                }
                if than.changed.get(key).is_none_or(|(_, _, other)| at > other) {
                    said.push(SaidOf {
                        folder: place.clone(),
                        stem: stem.clone(),
                        kind: *kind,
                    });
                }
            }
        };
        newer(folder, other, &mut differences.said_here);
        newer(other, folder, &mut differences.said_there);
    }
    Ok(differences)
}
