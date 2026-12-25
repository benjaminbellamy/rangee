//! Tells what another library holds that this one lacks: the one of a
//! laptop taken on a trip, for the main drive. The two were never copies of
//! each other, so a photo is known by the content of its files, wherever it
//! is filed. Nothing is written on either drive.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use crate::folder_db::{FileRecord, FolderDb, Said};
use crate::identity::Identity;
use crate::library_db::discover_albums;
use crate::{Error, Result};

/// What this library knows of a photo of the other one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fate {
    /// Nothing: the photo is to bring, with all its files.
    New,
    /// It holds it, in its own folder and under its own name.
    Held {
        folder: String,
        stem: String,
        /// The files of the photo it lacks, such as the raw file of a JPEG.
        lacking: Vec<String>,
        /// What the other library says of the photo since later.
        said: Vec<Said>,
    },
    /// It holds it in a trash: it was thrown away here, and stays so.
    ThrownAway,
}

/// A photo of the other library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherPhoto {
    /// Its folder there, from the root of the drive with `/`.
    pub folder: String,
    pub stem: String,
    /// What its files weigh that would be brought.
    pub bytes: u64,
    pub fate: Fate,
}

/// An album of the other library, over all its folders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherAlbum {
    /// `None` for the photos filed by day only.
    pub name: Option<String>,
    pub photos: Vec<OtherPhoto>,
}

impl OtherAlbum {
    /// How many of its photos this library knows nothing of.
    pub fn new_photos(&self) -> usize {
        self.photos
            .iter()
            .filter(|photo| photo.fate == Fate::New)
            .count()
    }

    pub fn bytes(&self) -> u64 {
        self.photos.iter().map(|photo| photo.bytes).sum()
    }

    /// Whether bringing it would change anything here.
    pub fn brings_something(&self) -> bool {
        self.photos.iter().any(|photo| match &photo.fate {
            Fate::New => true,
            Fate::Held { lacking, said, .. } => !lacking.is_empty() || !said.is_empty(),
            Fate::ThrownAway => false,
        })
    }
}

/// The time each kind of thing was said of the photos of a folder, by stem
/// in lower case and kind.
type SaidSince = HashMap<(String, &'static str), String>;

/// What this library holds, by the checksum of the files.
#[derive(Default)]
struct Holdings {
    /// The index of the folder, and the photo there.
    files: HashMap<String, (usize, String)>,
    trashed: HashSet<String>,
    folders: Vec<(String, SaidSince)>,
}

fn holdings(root: &Path) -> Result<Holdings> {
    let mut held = Holdings::default();
    for album in discover_albums(root)? {
        let place = album.relative_path();
        let db = FolderDb::open_read_only(&root.join(&place))?;
        let index = held.folders.len();
        for file in db.files()? {
            held.files.entry(file.sha256).or_insert((index, file.stem));
        }
        held.trashed
            .extend(db.trashed()?.into_iter().map(|file| file.record.sha256));
        let since = db
            .changed()?
            .into_iter()
            .map(|(stem, kind, at)| ((stem.to_lowercase(), kind.as_str()), at))
            .collect();
        held.folders.push((place, since));
    }
    Ok(held)
}

/// Refuses two copies of one library: syncing is what brings them together.
fn check_other(here: &Path, there: &Path) -> Result<()> {
    let library = |root: &Path| {
        Identity::read(root)?
            .map(|identity| identity.library)
            .ok_or_else(|| Error::NoIdentity(root.to_path_buf()))
    };
    if library(here)? == library(there)? {
        return Err(Error::SameLibrary {
            here: here.to_path_buf(),
            there: there.to_path_buf(),
        });
    }
    Ok(())
}

fn fate_of(files: &[FileRecord], said: &[(Said, String)], held: &Holdings) -> Fate {
    let known = files.iter().find_map(|file| held.files.get(&file.sha256));
    let Some((index, stem)) = known else {
        return match files.iter().any(|file| held.trashed.contains(&file.sha256)) {
            true => Fate::ThrownAway,
            false => Fate::New,
        };
    };
    let (folder, since) = &held.folders[*index];
    Fate::Held {
        folder: folder.clone(),
        stem: stem.clone(),
        lacking: files
            .iter()
            .filter(|file| {
                !held.files.contains_key(&file.sha256) && !held.trashed.contains(&file.sha256)
            })
            .map(|file| file.name.clone())
            .collect(),
        said: said
            .iter()
            .filter(|(kind, at)| {
                since
                    .get(&(stem.to_lowercase(), kind.as_str()))
                    .is_none_or(|ours| at > ours)
            })
            .map(|(kind, _)| *kind)
            .collect(),
    }
}

/// The albums of the library at `there`, by name, the photos filed by day
/// first, each photo with what the library at `here` knows of it.
pub fn look_at(here: &Path, there: &Path) -> Result<Vec<OtherAlbum>> {
    check_other(here, there)?;
    let held = holdings(here)?;
    let mut albums: BTreeMap<Option<String>, Vec<OtherPhoto>> = BTreeMap::new();
    for target in discover_albums(there)? {
        let folder = target.relative_path();
        let db = FolderDb::open_read_only(&there.join(&folder))?;
        let mut said: HashMap<String, Vec<(Said, String)>> = HashMap::new();
        for (stem, kind, at) in db.changed()? {
            said.entry(stem.to_lowercase())
                .or_default()
                .push((kind, at));
        }
        let photos = albums.entry(target.name().map(str::to_string)).or_default();
        for files in db.files_by_photo()? {
            let stem = files[0].stem.clone();
            let said = said
                .get(&stem.to_lowercase())
                .map_or(&[][..], Vec::as_slice);
            let fate = fate_of(&files, said, &held);
            let brought: BTreeSet<&str> = match &fate {
                Fate::New => files.iter().map(|file| file.name.as_str()).collect(),
                Fate::Held { lacking, .. } => lacking.iter().map(String::as_str).collect(),
                Fate::ThrownAway => BTreeSet::new(),
            };
            photos.push(OtherPhoto {
                folder: folder.clone(),
                bytes: files
                    .iter()
                    .filter(|file| brought.contains(file.name.as_str()))
                    .map(|file| file.size)
                    .sum(),
                stem,
                fate,
            });
        }
    }
    Ok(albums
        .into_iter()
        .filter(|(_, photos)| !photos.is_empty())
        .map(|(name, photos)| OtherAlbum { name, photos })
        .collect())
}
