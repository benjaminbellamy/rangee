//! Brings to a library the photos of another one: those of a laptop taken
//! on a trip, to the drive used at home. The two were never copies of each other,
//! so a photo is known by the content of its files, wherever it is filed.
//! Nothing is written on the other drive, until asked to move to its trash
//! the photos that are proven to be here.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use chrono::NaiveDateTime;

use crate::albums::{Change, companions_among};
use crate::brought_home::{self, BroughtHome};
use crate::copy::{CopyError, copy_verified, remove_empty_incoming};
use crate::folder_db::{
    FileRecord, FolderDb, PositionOrigin, Said, SamePhoto, TAKEN_AT_FORMAT, listed_exports,
};
use crate::identity::Identity;
use crate::import::{Batch, ImportEvent, ImportReport, Outcome, import, import_batches};
use crate::library_db::{AlbumTarget, Library, discover_albums};
use crate::lock;
use crate::names::{file_part, numbered};
use crate::scan::SourceFile;
use crate::xmp::sidecar_name;
use crate::{Error, Result, keyword_tree, lens_ratio, now_utc};

mod emptying;
pub use emptying::{Emptying, Staying, Stays, empty_brought, look_at_trashes};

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
        /// What other software wrote of the photo there and not here, by
        /// its name there: the edits of darktable, the copies exported.
        beside: Vec<String>,
        /// The same, of what is here too but is not the same. Neither is
        /// written over: nothing tells which one is wanted.
        differing: Vec<String>,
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
    /// This library has an album of that name, and nothing tells that it is
    /// the same one: bringing it merges the two.
    pub is_another: bool,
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
        self.photos.iter().any(OtherPhoto::brings_something)
    }
}

impl OtherPhoto {
    /// Whether bringing it would change anything here.
    pub fn brings_something(&self) -> bool {
        match &self.fate {
            Fate::New => true,
            Fate::Held {
                lacking,
                said,
                beside,
                ..
            } => !lacking.is_empty() || !said.is_empty() || !beside.is_empty(),
            Fate::ThrownAway => false,
        }
    }
}

/// The time each kind of thing was said of the photos of a folder, by stem
/// in lower case and kind.
type SaidSince = HashMap<(String, &'static str), String>;

/// A file this library holds.
struct HeldFile {
    /// The index of its folder.
    folder: usize,
    name: String,
    stem: String,
}

/// What this library holds.
#[derive(Default)]
struct Holdings {
    /// By checksum.
    files: HashMap<String, HeldFile>,
    trashed: HashSet<String>,
    folders: Vec<(String, SaidSince)>,
    /// The names of its albums, by name in lower case: a name is one
    /// whatever its case.
    albums: HashMap<String, String>,
    /// The names of photos taken already, in lower case, by album and day:
    /// photos of one day of an album share a folder.
    stems: HashMap<(Option<String>, String), HashSet<String>>,
}

/// The day a photo was taken, as it begins its time.
fn day_of(file: &FileRecord) -> String {
    file.taken_at.chars().take(10).collect()
}

fn holdings(root: &Path) -> Result<Holdings> {
    let mut held = Holdings::default();
    for album in discover_albums(root)? {
        let place = album.relative_path();
        let name = album.name().map(str::to_string);
        if let Some(name) = &name {
            held.albums.insert(name.to_lowercase(), name.clone());
        }
        let db = FolderDb::open_read_only(&root.join(&place))?;
        let folder = held.folders.len();
        for file in db.files()? {
            held.stems
                .entry((name.clone(), day_of(&file)))
                .or_default()
                .insert(file.stem.to_lowercase());
            held.files.entry(file.sha256).or_insert(HeldFile {
                folder,
                name: file.name,
                stem: file.stem,
            });
        }
        held.trashed
            .extend(db.trashed()?.into_iter().map(|file| file.record.sha256));
        let since = db
            .said()?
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

/// The name a file about the photo `stem` takes when the photo is named
/// `new_stem`: `raw/A.RAF.xmp` becomes `raw/A-2.RAF.xmp`.
fn renamed(name: &str, stem: &str, new_stem: &str) -> String {
    let file = file_part(name);
    let dir = &name[..name.len() - file.len()];
    let rest: String = file.chars().skip(stem.chars().count()).collect();
    format!("{dir}{new_stem}{rest}")
}

/// Whether two files hold the same.
fn same_content(one: &Path, other: &Path) -> Result<bool> {
    let size = |path: &Path| {
        fs::metadata(path)
            .map(|metadata| metadata.len())
            .map_err(Error::io(path))
    };
    let read = |path: &Path| fs::read(path).map_err(Error::io(path));
    Ok(size(one)? == size(other)? && read(one)? == read(other)?)
}

/// A photo of the other library as it is looked at: its folder, its files,
/// and what is about it.
struct Looked<'a> {
    dir: &'a Path,
    files: &'a [FileRecord],
    exports: &'a [String],
    said: &'a [(Said, String)],
}

fn fate_of(photo: &Looked, held: &Holdings, here: &Path) -> Result<Fate> {
    let files = photo.files;
    let known = files.iter().find_map(|file| held.files.get(&file.sha256));
    let Some(known) = known else {
        return Ok(
            match files.iter().any(|file| held.trashed.contains(&file.sha256)) {
                true => Fate::ThrownAway,
                false => Fate::New,
            },
        );
    };
    let (folder, since) = &held.folders[known.folder];
    let (mut beside, mut differing) = (Vec::new(), Vec::new());
    let stem = &files[0].stem;
    for name in companions_among(photo.dir, photo.exports, files) {
        // Ours says what is said of the photo, and goes with it.
        if name == sidecar_name(stem) {
            continue;
        }
        let ours = here.join(folder).join(renamed(&name, stem, &known.stem));
        if !ours.exists() {
            beside.push(name);
        } else if !same_content(&photo.dir.join(&name), &ours)? {
            differing.push(name);
        }
    }
    Ok(Fate::Held {
        folder: folder.clone(),
        stem: known.stem.clone(),
        lacking: files
            .iter()
            .filter(|file| {
                !held.files.contains_key(&file.sha256) && !held.trashed.contains(&file.sha256)
            })
            .map(|file| file.name.clone())
            .collect(),
        said: photo
            .said
            .iter()
            .filter(|(kind, at)| {
                since
                    .get(&(known.stem.to_lowercase(), kind.as_str()))
                    .is_none_or(|ours| at > ours)
            })
            .map(|(kind, _)| *kind)
            .collect(),
        beside,
        differing,
    })
}

/// Which photos of the other library are looked at.
enum Picked<'a> {
    All,
    /// Those of the albums of these names, `None` being the photos filed by
    /// day.
    Albums(&'a [Option<String>]),
    /// These ones, by folder, to go to the album `to`.
    Photos {
        by_folder: &'a [(String, Vec<String>)],
        to: &'a str,
    },
}

impl Picked<'_> {
    fn has_folder(&self, folder: &AlbumTarget) -> bool {
        match self {
            Picked::All => true,
            Picked::Albums(names) => names.iter().any(|name| name.as_deref() == folder.name()),
            Picked::Photos { by_folder, .. } => {
                let folder = folder.relative_path();
                by_folder.iter().any(|(picked, _)| *picked == folder)
            }
        }
    }

    fn has_photo(&self, folder: &str, stem: &str) -> bool {
        match self {
            Picked::All | Picked::Albums(_) => true,
            Picked::Photos { by_folder, .. } => (by_folder.iter())
                .any(|(picked, stems)| picked == folder && stems.iter().any(|one| one == stem)),
        }
    }

    /// The album the photos of the album `name` go to.
    fn goes_to(&self, name: Option<&String>) -> Option<String> {
        match self {
            Picked::All | Picked::Albums(_) => name.cloned(),
            Picked::Photos { to, .. } => Some(to.to_string()),
        }
    }

    /// Whether a photo held in this folder is where it is to go. One that is
    /// picked may be in another album already.
    fn is_there(&self, folder: &str) -> bool {
        match self {
            Picked::All | Picked::Albums(_) => true,
            Picked::Photos { to, .. } => AlbumTarget::from_relative_path(folder)
                .and_then(|held| held.name().map(str::to_lowercase))
                .is_some_and(|name| name == to.to_lowercase()),
        }
    }
}

/// The albums of the library at `there`, by name, the photos filed by day
/// first, each photo with what the library at `here` knows of it. Nothing
/// is written on either drive.
pub fn look_at(here: &Path, there: &Path) -> Result<Vec<OtherAlbum>> {
    check_other(here, there)?;
    look(&holdings(here)?, here, there, &Picked::All)
}

fn look(held: &Holdings, here: &Path, there: &Path, picked: &Picked) -> Result<Vec<OtherAlbum>> {
    let mut albums: BTreeMap<Option<String>, Vec<OtherPhoto>> = BTreeMap::new();
    // Those some photos of which were brought before.
    let mut begun = brought_home::albums(there)?;
    let folders = discover_albums(there)?.into_iter();
    for target in folders.filter(|target| picked.has_folder(target)) {
        let folder = target.relative_path();
        let dir = there.join(&folder);
        let db = FolderDb::open_read_only(&dir)?;
        let exports = listed_exports(&dir)?;
        let mut said: HashMap<String, Vec<(Said, String)>> = HashMap::new();
        for (stem, kind, at) in db.said()? {
            said.entry(stem.to_lowercase())
                .or_default()
                .push((kind, at));
        }
        if let Some(name) = target.name() {
            let trashed = db.trashed()?;
            if (trashed.iter()).any(|file| held.files.contains_key(&file.record.sha256)) {
                begun.insert(name.to_string());
            }
        }
        let photos = albums.entry(target.name().map(str::to_string)).or_default();
        for files in db.files_by_photo()? {
            let stem = files[0].stem.clone();
            if !picked.has_photo(&folder, &stem) {
                continue;
            }
            let looked = Looked {
                dir: &dir,
                files: &files,
                exports: &exports,
                said: said
                    .get(&stem.to_lowercase())
                    .map_or(&[][..], Vec::as_slice),
            };
            let fate = fate_of(&looked, held, here)?;
            let bytes = files
                .iter()
                .filter(|file| match &fate {
                    Fate::New => true,
                    Fate::Held { lacking, .. } => lacking.contains(&file.name),
                    Fate::ThrownAway => false,
                })
                .map(|file| file.size)
                .sum();
            photos.push(OtherPhoto {
                folder: folder.clone(),
                stem,
                bytes,
                fate,
            });
        }
    }
    Ok(albums
        .into_iter()
        .filter(|(_, photos)| !photos.is_empty())
        .map(|(name, photos)| OtherAlbum {
            is_another: name.as_ref().is_some_and(|name| {
                held.albums.contains_key(&name.to_lowercase())
                    && !begun.contains(name)
                    && photos.iter().all(|photo| photo.fate == Fate::New)
            }),
            name,
            photos,
        })
        .collect())
}

/// What bringing the photos of another library did.
#[derive(Debug, Default)]
pub struct Brought {
    /// New photos now here.
    pub photos: usize,
    /// The files that were not brought, by their place there, each with
    /// why.
    pub failed: Vec<(String, String)>,
    /// It was stopped before the end: what is left is brought the next
    /// time.
    pub stopped: bool,
    /// Set when this drive stopped taking files.
    pub stopped_by: Option<Error>,
}

impl Brought {
    /// Keeps what an import said. Tells whether it went to its end.
    fn note(&mut self, reports: Vec<ImportReport>) -> bool {
        let mut completed = true;
        for report in reports {
            completed &= report.completed();
            self.stopped |= report.cancelled;
            for file in report.files {
                if let Outcome::Failed { reason } = file.outcome {
                    let place = file.source.path.display().to_string();
                    self.failed.push((place, reason));
                }
            }
            self.stopped_by = self.stopped_by.take().or(report.stopped_by);
        }
        completed
    }
}

/// A file of the other library as the import takes one, to be named `name`.
fn source_of(dir: &Path, record: &FileRecord, name: String) -> Result<SourceFile> {
    let path = dir.join(&record.name);
    Ok(SourceFile {
        name,
        size: record.size,
        // What its drive says now, when the file is still there: one that
        // is not fails on its own, and the others go on.
        modified: fs::metadata(&path)
            .and_then(|metadata| metadata.modified())
            .unwrap_or(UNIX_EPOCH + Duration::from_secs(record.mtime.max(0).unsigned_abs())),
        kind: record.kind,
        taken_at: NaiveDateTime::parse_from_str(&record.taken_at, TAKEN_AT_FORMAT).map_err(
            |_| Error::BadValue {
                path: path.clone(),
                value: record.taken_at.clone(),
            },
        )?,
        dated: record.dated,
        position: record.position,
        position_borrowed: record.position_origin == PositionOrigin::Borrowed,
        sha256: Some(record.sha256.clone()),
        path,
    })
}

/// The files of the photos of a folder there, by stem.
fn files_there(there: &Path, folder: &str) -> Result<HashMap<String, Vec<FileRecord>>> {
    Ok(FolderDb::open_read_only(&there.join(folder))?
        .files_by_photo()?
        .into_iter()
        .map(|files| (files[0].stem.clone(), files))
        .collect())
}

/// Brings to `library` the photos of the albums named `names` of the
/// library at `there`, `None` being the photos filed by day: the files, as
/// an import does, then what is said and known of each photo, and what
/// other software wrote of it. Stopped before the end, it leaves the rest
/// for the next time.
pub fn bring(
    library: &mut Library,
    there: &Path,
    names: &[Option<String>],
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
) -> Result<Brought> {
    bring_picked(library, there, &Picked::Albums(names), cancel, on_event)
}

/// What moving photos to an album of another drive did.
#[derive(Debug, Default)]
pub struct Moved {
    pub brought: Brought,
    /// How many went to the trash of the album they were in.
    pub moved: usize,
    /// The names of those that stay where they were: not copied, or in
    /// another album there already.
    pub kept: Vec<String>,
}

/// Moves photos of the library at `there`, by folder, to the album `to` of
/// `library`. Each is copied as [`bring`] does; those that are proven to be
/// in that album then go to the trash of the one they were in.
pub fn move_here(
    library: &mut Library,
    there: &Path,
    by_folder: &[(String, Vec<String>)],
    to: &str,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
) -> Result<Moved> {
    // Refused before anything is copied.
    lock::refuse(there)?;
    let picked = Picked::Photos { by_folder, to };
    let brought = bring_picked(library, there, &picked, cancel, on_event)?;
    let whole = wholly_here(library.root(), there, &picked)?;
    let kept = by_folder.iter().flat_map(|(folder, stems)| {
        let gone = whole.get(folder);
        let stays = move |stem: &&String| !gone.is_some_and(|gone| gone.contains(stem));
        stems.iter().filter(stays).cloned()
    });
    let kept = kept.collect();
    Ok(Moved {
        brought,
        kept,
        moved: trash_those(there, whole, &now_utc())?,
    })
}

fn bring_picked(
    library: &mut Library,
    there: &Path,
    picked: &Picked,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
) -> Result<Brought> {
    let here = library.root().to_path_buf();
    lock::refuse(&here)?;
    check_other(&here, there)?;
    let mut brought = Brought::default();
    // Before the photos: their small pictures are made on arrival.
    lens_ratio::take(&here, there)?;
    if !bring_new(library, there, picked, cancel, on_event, &mut brought)? {
        return Ok(brought);
    }

    // The photos just brought are now held here, like those that were: the
    // rest goes the same way for all.
    let mut left = None;
    loop {
        let albums = look(&holdings(&here)?, &here, there, picked)?;
        let first = left.is_none();
        let to_carry = to_carry(&albums, first);
        // Two photos there may be one here: the second waits for its turn.
        // What is still to do after a turn that changed nothing cannot be.
        if to_carry.is_empty() || left.as_ref() == Some(&to_carry) {
            break;
        }
        if !carry_all(library, there, &to_carry, cancel, on_event, &mut brought)? {
            break;
        }
        left = Some(to_carry);
    }
    library.sync()?;
    let moved = keyword_tree::take(&here, there)?;
    if !moved.is_empty() {
        library.sync()?;
        library.write_branches(&moved, cancel, &mut |_, _| {})?;
    }
    brought.failed.sort();
    brought.failed.dedup();
    Ok(brought)
}

/// Brings the files of the new photos. Tells whether it went to its end.
fn bring_new(
    library: &mut Library,
    there: &Path,
    picked: &Picked,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
    brought: &mut Brought,
) -> Result<bool> {
    let here = library.root().to_path_buf();
    let mut held = holdings(&here)?;
    let albums = look(&held, &here, there, picked)?;
    let mut records = HashMap::new();
    let mut batches = Vec::new();
    for album in &albums {
        let name = picked.goes_to(album.name.as_ref()).map(|name| {
            let known = held.albums.get(&name.to_lowercase());
            known.cloned().unwrap_or(name)
        });
        let mut files = Vec::new();
        let mut photos_of: HashMap<&str, HashMap<String, Vec<FileRecord>>> = HashMap::new();
        for photo in album.photos.iter().filter(|photo| photo.fate == Fate::New) {
            let folder = match photos_of.entry(&photo.folder) {
                std::collections::hash_map::Entry::Occupied(known) => known.into_mut(),
                std::collections::hash_map::Entry::Vacant(place) => {
                    place.insert(files_there(there, &photo.folder)?)
                }
            };
            let Some(of_photo) = folder.remove(&photo.stem) else {
                continue;
            };
            // Numbered as a whole when its name is taken: its raw file must
            // not go to the photo that has the name.
            let taken = held
                .stems
                .entry((name.clone(), day_of(&of_photo[0])))
                .or_default();
            let mut stem = photo.stem.clone();
            let mut n = 1;
            while !taken.insert(stem.to_lowercase()) {
                n += 1;
                stem = numbered(&photo.stem, n);
            }
            let dir = there.join(&photo.folder);
            for record in of_photo {
                let own = renamed(file_part(&record.name), &photo.stem, &stem);
                let source = source_of(&dir, &record, own)?;
                records.insert(source.path.display().to_string(), record);
                files.push(source);
            }
        }
        if !files.is_empty() {
            batches.push(Batch {
                album: name,
                files,
                said: Change::default(),
            });
        }
    }
    if batches.is_empty() {
        return Ok(true);
    }
    let reports = import_batches(library, batches, cancel, on_event)?;
    let photos: BTreeSet<(String, String)> = reports
        .iter()
        .flat_map(|report| &report.files)
        .filter(|file| matches!(file.outcome, Outcome::Copied { .. }))
        .filter_map(|file| {
            let dir = file.source.path.display().to_string();
            let record = records.get(&dir)?;
            Some((
                dir.strip_suffix(record.name.as_str())?.to_string(),
                record.stem.clone(),
            ))
        })
        .collect();
    brought.photos = photos.len();
    Ok(brought.note(reports))
}

/// The photos there of which something is to carry to the one held here,
/// each one here once. The first time all are, since what was worked out of
/// a photo is not looked at; then those of which something is left.
fn to_carry(albums: &[OtherAlbum], all: bool) -> Vec<OtherPhoto> {
    let mut seen = HashSet::new();
    albums
        .iter()
        .flat_map(|album| &album.photos)
        .filter(|photo| match &photo.fate {
            Fate::Held {
                folder,
                stem,
                lacking,
                said,
                beside,
                ..
            } => {
                (all || !lacking.is_empty() || !said.is_empty() || !beside.is_empty())
                    && seen.insert((folder.clone(), stem.clone()))
            }
            Fate::New | Fate::ThrownAway => false,
        })
        .cloned()
        .collect()
}

/// Carries to photos held here what those of the other library have
/// besides. Tells whether it went to its end.
fn carry_all(
    library: &mut Library,
    there: &Path,
    photos: &[OtherPhoto],
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
    brought: &mut Brought,
) -> Result<bool> {
    // One folder there with one here at a time.
    let mut pairs: BTreeMap<(&str, &str), Vec<&OtherPhoto>> = BTreeMap::new();
    for photo in photos {
        if let Fate::Held { folder, .. } = &photo.fate {
            pairs
                .entry((&photo.folder, folder))
                .or_default()
                .push(photo);
        }
    }
    for ((theirs, ours), photos) in pairs {
        if cancel.load(Ordering::Relaxed) {
            brought.stopped = true;
            return Ok(false);
        }
        let (from, to) = (there.join(theirs), library.root().join(ours));
        if !bring_lacking(library, &from, ours, &photos, cancel, on_event, brought)? {
            return Ok(false);
        }
        let mut both = Vec::new();
        let mut said = Vec::new();
        for photo in photos {
            let Fate::Held {
                stem,
                said: later,
                beside,
                ..
            } = &photo.fate
            else {
                continue;
            };
            for name in beside {
                let source = from.join(name);
                let modified = fs::metadata(&source)
                    .and_then(|metadata| metadata.modified())
                    .map_err(Error::io(&source))?;
                let name = renamed(name, &photo.stem, stem);
                match copy_verified(&source, &to, &name, modified, cancel, &mut |_| {}) {
                    Ok(_) => {}
                    Err(CopyError::Cancelled) => {
                        brought.stopped = true;
                        return Ok(false);
                    }
                    Err(error) => brought
                        .failed
                        .push((source.display().to_string(), error.to_string())),
                }
            }
            both.push(SamePhoto {
                there: photo.stem.clone(),
                here: stem.clone(),
            });
            said.extend(later.iter().map(|kind| (stem.clone(), *kind)));
        }
        remove_empty_incoming(&to).map_err(Error::io(&to))?;
        FolderDb::open_or_create(&to)?.take_from(&from, &both, &said)?;
    }
    Ok(true)
}

/// Brings to photos of the folder `ours` the files they lack, such as raw
/// files, from the folder at `from`. Tells whether it went to its end.
fn bring_lacking(
    library: &mut Library,
    from: &Path,
    ours: &str,
    photos: &[&OtherPhoto],
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
    brought: &mut Brought,
) -> Result<bool> {
    let wanted: HashMap<&str, &str> = photos
        .iter()
        .filter_map(|photo| match &photo.fate {
            Fate::Held { stem, lacking, .. } => Some((stem, lacking)),
            Fate::New | Fate::ThrownAway => None,
        })
        .flat_map(|(stem, lacking)| {
            lacking
                .iter()
                .map(move |name| (name.as_str(), stem.as_str()))
        })
        .collect();
    if wanted.is_empty() {
        return Ok(true);
    }
    let Some(target) = AlbumTarget::from_relative_path(ours) else {
        return Ok(true);
    };
    let folder = FolderDb::open_read_only(&library.root().join(ours))?;
    let mut files = Vec::new();
    for record in FolderDb::open_read_only(from)?.files()? {
        let Some(stem) = wanted.get(record.name.as_str()) else {
            continue;
        };
        let name = renamed(&record.name, &record.stem, stem);
        // Numbered, it would be another photo.
        if folder.has_name(&name)? {
            brought.failed.push((
                from.join(&record.name).display().to_string(),
                "its photo here has another file of that name".to_string(),
            ));
            continue;
        }
        files.push(source_of(from, &record, file_part(&name).to_string())?);
    }
    drop(folder);
    if files.is_empty() {
        return Ok(true);
    }
    let report = import(library, files, &target, cancel, on_event)?;
    Ok(brought.note(vec![report]))
}

/// The photos picked at `there` of which all is held at `here`: their files, looked for on the drive, what is said of them
/// and what other software wrote. By folder.
fn wholly_here(
    here: &Path,
    there: &Path,
    picked: &Picked,
) -> Result<BTreeMap<String, Vec<String>>> {
    let held = holdings(here)?;
    let mut whole: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut photos_of: HashMap<String, HashMap<String, Vec<FileRecord>>> = HashMap::new();
    for photo in look(&held, here, there, picked)?
        .into_iter()
        .flat_map(|album| album.photos)
    {
        let Fate::Held {
            folder,
            lacking,
            said,
            beside,
            differing,
            ..
        } = &photo.fate
        else {
            continue;
        };
        if !picked.is_there(folder) {
            continue;
        }
        if !(lacking.is_empty() && said.is_empty() && beside.is_empty() && differing.is_empty()) {
            continue;
        }
        if !photos_of.contains_key(&photo.folder) {
            photos_of.insert(photo.folder.clone(), files_there(there, &photo.folder)?);
        }
        // A file in the trash here is not lacking, but is not held either.
        let on_drive = photos_of[&photo.folder]
            .get(&photo.stem)
            .is_some_and(|files| {
                files.iter().all(|file| {
                    held.files.get(&file.sha256).is_some_and(|ours| {
                        let folder = here.join(&held.folders[ours.folder].0);
                        fs::metadata(folder.join(&ours.name))
                            .is_ok_and(|metadata| metadata.len() == file.size)
                    })
                })
            });
        if on_drive {
            whole.entry(photo.folder).or_default().push(photo.stem);
        }
    }
    Ok(whole)
}

/// How many photos [`trash_brought`] would move.
pub fn count_brought(here: &Path, there: &Path, names: &[Option<String>]) -> Result<usize> {
    check_other(here, there)?;
    Ok(wholly_here(here, there, &Picked::Albums(names))?
        .values()
        .map(Vec::len)
        .sum())
}

/// Moves to the trash of their albums, at `there`, the photos of the albums
/// named `names` of which all is held at `here`. Each can be put back from
/// there. That drive remembers their files, which are then not taken for
/// new ones on a card once its trash is emptied. Returns how many moved.
pub fn trash_brought(
    here: &Path,
    there: &Path,
    names: &[Option<String>],
    when: &str,
) -> Result<usize> {
    check_other(here, there)?;
    let whole = wholly_here(here, there, &Picked::Albums(names))?;
    trash_those(there, whole, when)
}

/// Moves photos of the library at `there`, by folder, to the trash of their
/// album. Returns how many moved.
fn trash_those(there: &Path, whole: BTreeMap<String, Vec<String>>, when: &str) -> Result<usize> {
    let mut files = Vec::new();
    for (folder, stems) in &whole {
        let mut photos = files_there(there, folder)?;
        files.extend(
            stems
                .iter()
                .filter_map(|stem| photos.remove(stem))
                .flatten()
                .map(|record| BroughtHome::new(folder, &record)),
        );
    }
    // Before they move: stopped on the way, no photo is left unknown.
    brought_home::add(there, files)?;
    let mut library = Library::open_or_create(there)?;
    let mut moved = 0;
    for (folder, stems) in whole {
        if let Some(album) = AlbumTarget::from_relative_path(&folder) {
            moved += library.trash_photos(&album, &stems, when)?.moved;
        }
    }
    Ok(moved)
}
