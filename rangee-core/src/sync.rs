//! Tells what differs between two copies of a library: the working drive
//! and another drive, or a folder of a network drive, that holds the same
//! photos, which writes nothing on either; and brings files from one to
//! the other.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::choose::{HoldsSome, holds_some};
use crate::copy::{CopyError, copy_verified, remove_empty_incoming};
use crate::folder_db::{FileRecord, FolderDb, RANGEE_DIR, Said};
use crate::gone;
use crate::identity::Identity;
use crate::kept_albums::KeptAlbums;
use crate::keyword_tree;
use crate::lens_ratio;
use crate::library_db::{AlbumTarget, Library, discover_albums, unix_seconds};
use crate::link;
use crate::lock;
use crate::thumbs::{ThumbStore, make_thumbnail};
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
    /// Albums of this copy that the other one named or filed otherwise
    /// since: to move here first. The places told below are those after.
    pub moves_here: Moves,
    /// The same, of the other copy.
    pub moves_there: Moves,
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
    /// How many albums the other copy holds, when it does not hold them all.
    pub albums_there: Option<HoldsSome>,
    /// The same, of this copy.
    pub albums_here: Option<HoldsSome>,
}

impl Differences {
    /// Whether a sync has nothing to do.
    pub fn is_empty(&self) -> bool {
        let leaving = [self.albums_there, self.albums_here];
        if leaving.iter().flatten().any(|some| some.leaving > 0) {
            return false;
        }
        *self
            == Differences {
                albums_there: self.albums_there,
                albums_here: self.albums_here,
                ..Differences::default()
            }
    }
}

/// What is to move on a copy for its albums to be where the other has them.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Moves {
    /// The albums to rename: the name each has, and its new one.
    pub renamed: Vec<(String, String)>,
    /// The folders to move, once albums are renamed: an album that grew
    /// has one for each day. From where, and to where.
    pub folders: Vec<(AlbumTarget, AlbumTarget)>,
}

impl Moves {
    /// How many albums it is about.
    pub fn albums(&self) -> usize {
        let named = self.renamed.iter().map(|(_, new)| new.as_str());
        let filed = self.folders.iter().filter_map(|(folder, _)| folder.name());
        named.chain(filed).collect::<BTreeSet<&str>>().len()
    }
}

/// What one folder of a copy holds and remembers.
#[derive(Default)]
pub(crate) struct Folder {
    /// By name in lower case: a name is one whatever its case.
    pub(crate) files: BTreeMap<String, Held>,
    /// The files that left it, by name in lower case and checksum, with
    /// when.
    gone: BTreeMap<(String, String), String>,
    /// When each kind of thing said of a photo last changed, by stem in
    /// lower case and kind.
    changed: BTreeMap<(String, &'static str), (String, Said, String)>,
}

pub(crate) struct Held {
    name: String,
    pub(crate) stem: String,
    pub(crate) size: u64,
    sha256: String,
    placed_at: String,
}

/// The folders of a copy, by place, and the files of the albums deleted
/// from it, by place of the file and checksum, with when.
#[derive(Default)]
pub(crate) struct Copy {
    pub(crate) folders: BTreeMap<String, Folder>,
    deleted: BTreeMap<(String, String), String>,
    pub(crate) chosen: KeptAlbums,
}

/// The files of an album, or of one folder, by checksum, with when each was
/// placed there.
type Placed = BTreeMap<String, String>;

impl Copy {
    /// Whether what the other copy holds in the folder at `place` is to be
    /// here too.
    fn wants(&self, place: &str) -> bool {
        self.wants_album(album_of(place).as_deref())
    }

    /// The same of an album; `None` for the photos without one.
    pub(crate) fn wants_album(&self, name: Option<&str>) -> bool {
        if self.chosen.leaving.contains(&name.map(str::to_string)) {
            return false;
        }
        let there = match name {
            Some(name) => self.names().contains(name),
            None => self.holds_days(),
        };
        if self.chosen.waiting {
            return there;
        }
        // An album that is there without being chosen was made there.
        self.chosen.albums.wants(name) || (there && name.is_some())
    }

    /// Whether it holds photos filed by day, without an album.
    pub(crate) fn holds_days(&self) -> bool {
        self.folders.keys().any(|place| album_of(place).is_none())
    }

    pub(crate) fn names(&self) -> BTreeSet<String> {
        self.folders
            .keys()
            .filter_map(|place| album_of(place))
            .collect()
    }

    /// The albums it has something of, `None` being the photos filed by day.
    pub(crate) fn held(&self) -> BTreeSet<Option<String>> {
        let days = self.holds_days().then_some(None);
        self.names().into_iter().map(Some).chain(days).collect()
    }

    /// The files of each group of folders, by the group `group` gives a
    /// folder of an album.
    fn placed<K: Ord>(&self, group: impl Fn(&str) -> Option<K>) -> BTreeMap<K, Placed> {
        let mut groups: BTreeMap<K, Placed> = BTreeMap::new();
        for (place, folder) in &self.folders {
            if let Some(key) = group(place) {
                let files = folder.files.values();
                groups
                    .entry(key)
                    .or_default()
                    .extend(files.map(|held| (held.sha256.clone(), held.placed_at.clone())));
            }
        }
        groups
    }

    /// Moves a folder in what was read of the copy, not on the drive.
    fn move_folder(&mut self, from: &str, to: String) {
        if let Some(folder) = self.folders.remove(from) {
            self.folders.insert(to, folder);
        }
    }

    /// Renames an album in what was read of the copy, not on the drive.
    fn rename_album(&mut self, name: &str, new_name: &str) {
        let places: Vec<String> = self.folders.keys().cloned().collect();
        for place in places {
            let folder = AlbumTarget::from_relative_path(&place);
            if let Some(folder) = folder.filter(|folder| folder.name() == Some(name)) {
                self.move_folder(&place, folder.renamed(new_name).relative_path());
            }
        }
    }
}

/// The name of the album of a folder; `None` for a day without an album.
pub(crate) fn album_of(place: &str) -> Option<String> {
    AlbumTarget::from_relative_path(place)?
        .name()
        .map(str::to_string)
}

/// Pairs what only one copy has, here, with what only the other has, there,
/// when most of the files are the same: it is one album or folder, that
/// moved on one of them. Tells for each pair whether this copy moved it
/// last.
fn same_moved<K: Ord + Clone>(
    ours: &BTreeMap<K, Placed>,
    theirs: &BTreeMap<K, Placed>,
) -> Vec<(K, K, bool)> {
    let only = |of: &BTreeMap<K, Placed>, not: &BTreeMap<K, Placed>| -> Vec<K> {
        of.keys()
            .filter(|key| !not.contains_key(key))
            .cloned()
            .collect()
    };
    let mut there = only(theirs, ours);
    let mut pairs = Vec::new();
    for our_key in only(ours, theirs) {
        let mine = &ours[&our_key];
        let shared = |key: &K| -> usize {
            let other = &theirs[key];
            mine.keys().filter(|file| other.contains_key(*file)).count()
        };
        let most = there
            .iter()
            .enumerate()
            .map(|(index, key)| (shared(key), index))
            .max();
        let Some((count, index)) = most else {
            break;
        };
        // One photo that happens to be in two albums does not make them one.
        if count == 0 || 2 * count < mine.len().min(theirs[&there[index]].len()) {
            continue;
        }
        let their_key = there.remove(index);
        let other = &theirs[&their_key];
        // Of the files both hold: those added since tell nothing of it.
        let last = |of: &Placed, with: &Placed| {
            of.iter()
                .filter(|(file, _)| with.contains_key(*file))
                .map(|(_, at)| at.clone())
                .max()
        };
        let ours_is_last = last(mine, other) >= last(other, mine);
        pairs.push((our_key, their_key, ours_is_last));
    }
    pairs
}

/// Finds the albums named or filed otherwise on the two copies, and moves
/// them, in what was read, to where the last to move them has them.
pub(crate) fn follow_moves(ours: &mut Copy, theirs: &mut Copy, differences: &mut Differences) {
    let pairs = same_moved(&ours.placed(album_of), &theirs.placed(album_of));
    for (our_name, their_name, ours_is_last) in pairs {
        let (copy, moves, old, new) = if ours_is_last {
            (
                &mut *theirs,
                &mut differences.moves_there,
                their_name,
                our_name,
            )
        } else {
            (
                &mut *ours,
                &mut differences.moves_here,
                our_name,
                their_name,
            )
        };
        copy.rename_album(&old, &new);
        for chosen in [&mut ours.chosen, &mut theirs.chosen] {
            chosen.rename(&old, &new);
        }
        moves.renamed.push((old, new));
    }
    // Then the folders of one album, which has the same name on both.
    let shared: BTreeSet<String> = ours
        .names()
        .intersection(&theirs.names())
        .cloned()
        .collect();
    for name in shared {
        let folder = |place: &str| {
            AlbumTarget::from_relative_path(place)
                .filter(|folder| folder.name() == Some(&name))
                .map(|_| place.to_string())
        };
        for (our_place, their_place, ours_is_last) in
            same_moved(&ours.placed(folder), &theirs.placed(folder))
        {
            let (copy, moves, from, to) = if ours_is_last {
                (
                    &mut *theirs,
                    &mut differences.moves_there,
                    their_place,
                    our_place,
                )
            } else {
                (
                    &mut *ours,
                    &mut differences.moves_here,
                    our_place,
                    their_place,
                )
            };
            let target = |place: &str| {
                AlbumTarget::from_relative_path(place).expect("it was found by its shape")
            };
            moves.folders.push((target(&from), target(&to)));
            copy.move_folder(&from, to);
        }
    }
}

pub(crate) fn read_copy(root: &Path) -> Result<Copy> {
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
        for (stem, kind, at) in db.said()? {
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
    Ok(Copy {
        folders,
        deleted,
        chosen: KeptAlbums::read(root)?,
    })
}

/// Checks that the two drives are two copies of one library.
pub(crate) fn check_copies(here: &Path, there: &Path) -> Result<()> {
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
///
/// Of a folder `other` neither wants nor has, nothing is told: an album it
/// was not to hold is not one that was deleted.
fn lacking(holder: &Copy, other: &Copy, never_had: &mut Vec<FileAt>, left: &mut Vec<FileAt>) {
    for (place, folder) in &holder.folders {
        let there = other.folders.get(place);
        let wanted = other.wants(place);
        if there.is_none() && !wanted {
            continue;
        }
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
                _ if wanted => never_had.push(file),
                _ => {}
            }
        }
    }
}

/// What differs between the copy at `here` and the one at `there`.
pub fn compare(here: &Path, there: &Path) -> Result<Differences> {
    check_copies(here, there)?;
    let (mut ours, mut theirs) = (read_copy(here)?, read_copy(there)?);
    let mut differences = Differences::default();
    follow_moves(&mut ours, &mut theirs, &mut differences);
    differences.albums_there = holds_some(&ours, &theirs);
    differences.albums_here = holds_some(&theirs, &ours);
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

/// What bringing files across tells while it goes.
pub enum SyncEvent<'a> {
    /// Bytes written or read back: a file tells twice its size in all.
    Bytes(u64),
    /// A file is on the other copy, proven the same.
    Brought(&'a FileAt),
    /// A photo that leaves a copy is read again on the other drive: its
    /// folder and its name.
    Checking(&'a str, &'a str),
    /// A file was not brought, and why. The others go on.
    Failed(&'a FileAt, &'a str),
}

/// What bringing files across did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Brought {
    pub files: usize,
    /// The files that were not brought, each with why.
    pub failed: Vec<(FileAt, String)>,
    /// It was stopped before the end: what is left is brought the next
    /// time.
    pub stopped: bool,
}

/// Copies `files` of the copy at `from` to the same places on the copy at
/// `to`, each read back from there and compared with the checksum its own
/// copy keeps of it, and writes them in the databases of their folders.
///
/// Nothing is written at `from`. A file that could not be brought is told
/// and leaves nothing behind; stopping leaves the files already brought,
/// whole and recorded.
pub fn bring_across(
    from: &Path,
    to: &Path,
    files: &[FileAt],
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(SyncEvent),
) -> Result<Brought> {
    lock::refuse(to)?;
    let mut by_folder: BTreeMap<&str, Vec<&FileAt>> = BTreeMap::new();
    for file in files {
        by_folder.entry(&file.folder).or_default().push(file);
    }
    let mut brought = Brought::default();
    for (place, files) in by_folder {
        // Before its folder is made: an empty one would pass for an album.
        if brought.stopped || cancel.load(Ordering::Relaxed) {
            brought.stopped = true;
            break;
        }
        let records: BTreeMap<String, FileRecord> = FolderDb::open_read_only(&from.join(place))?
            .files()?
            .into_iter()
            .map(|record| (record.name.to_lowercase(), record))
            .collect();
        let folder_dir = to.join(place);
        let mut folder = FolderDb::open_or_create(&folder_dir)?;
        let thumbs = ThumbStore::open_or_create(&folder_dir)?;
        for file in files {
            if cancel.load(Ordering::Relaxed) {
                brought.stopped = true;
                break;
            }
            let outcome = match records.get(&file.name.to_lowercase()) {
                Some(record) => bring_one(
                    &from.join(place),
                    &folder_dir,
                    record,
                    &mut folder,
                    &thumbs,
                    cancel,
                    &mut |bytes| on_event(SyncEvent::Bytes(bytes)),
                )?,
                None => One::Failed("its copy no longer holds it".to_string()),
            };
            match outcome {
                One::Brought => {
                    brought.files += 1;
                    on_event(SyncEvent::Brought(file));
                }
                One::Failed(reason) => {
                    on_event(SyncEvent::Failed(file, &reason));
                    brought.failed.push((file.clone(), reason));
                }
                One::Stopped => {
                    brought.stopped = true;
                    break;
                }
            }
        }
        remove_empty_incoming(&folder_dir).map_err(Error::io(&folder_dir))?;
        folder.write_manifest_and_state()?;
    }
    Ok(brought)
}

/// What became of one file to bring.
enum One {
    Brought,
    Failed(String),
    Stopped,
}

/// Brings the file of `record` from the folder at `from` to the one at
/// `to`, and writes it in the database of that folder.
fn bring_one(
    from: &Path,
    to: &Path,
    record: &FileRecord,
    folder: &mut FolderDb,
    thumbs: &ThumbStore,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<One> {
    if folder.has_name(&record.name)? {
        return Ok(One::Failed(
            "a file of that name is already there".to_string(),
        ));
    }
    let source = from.join(&record.name);
    let modified = match fs::metadata(&source).and_then(|metadata| metadata.modified()) {
        Ok(modified) => modified,
        Err(error) => return Ok(One::Failed(CopyError::Source(error).to_string())),
    };
    let destination = to.join(&record.name);
    match copy_verified(&source, to, &record.name, modified, cancel, on_bytes) {
        Err(CopyError::Cancelled) => return Ok(One::Stopped),
        Err(error) => return Ok(One::Failed(error.to_string())),
        // The copy is what was read at the source, but the source is no
        // longer what its own copy took in.
        Ok(sha256) if sha256 != record.sha256 => {
            fs::remove_file(&destination).map_err(Error::io(&destination))?;
            return Ok(One::Failed(
                "it no longer matches the checksum its copy keeps of it".to_string(),
            ));
        }
        Ok(_) => {}
    }
    // Read from the drive: its file system may keep a coarser time.
    let modified = fs::metadata(&destination)
        .and_then(|metadata| metadata.modified())
        .map_err(Error::io(&destination))?;
    folder.insert_file(&FileRecord {
        mtime: unix_seconds(modified),
        verified_at: None,
        ..record.clone()
    })?;
    if !thumbs.has(&record.stem)? {
        match make_thumbnail(&destination) {
            Ok(Some(jpeg)) => thumbs.put(&record.stem, &jpeg)?,
            // A file that holds no picture, or one that cannot be read as
            // one, has no small picture: as at import.
            Ok(None) | Err(Error::Picture { .. }) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(One::Brought)
}

/// Brings to each copy what the other says of the photos both hold since
/// later, kind by kind as `differences` tells, and what the other knows of
/// them that it lacks: what was measured, described and published, and the
/// faces found. Returns how many folders changed on either copy.
pub fn merge_said(here: &Path, there: &Path, differences: &Differences) -> Result<usize> {
    check_copies(here, there)?;
    let places = |root: &Path| -> Result<BTreeSet<String>> {
        Ok(discover_albums(root)?
            .iter()
            .map(|album| album.relative_path())
            .collect())
    };
    let said_in = |said: &[SaidOf], place: &str| -> Vec<(String, Said)> {
        said.iter()
            .filter(|said| said.folder == place)
            .map(|said| (said.stem.clone(), said.kind))
            .collect()
    };
    let mut changed = 0;
    for place in places(here)?.intersection(&places(there)?) {
        let (ours, theirs) = (here.join(place), there.join(place));
        let took = FolderDb::open_or_create(&ours)?
            .take_from_copy(&theirs, &said_in(&differences.said_there, place))?;
        let gave = FolderDb::open_or_create(&theirs)?
            .take_from_copy(&ours, &said_in(&differences.said_here, place))?;
        changed += usize::from(took) + usize::from(gave);
    }
    Ok(changed)
}

/// Moves to the trash of their folders, on the copy at `root`, the photos
/// whose files are `left`: those that left the other copy. Each can be put
/// back from there. A photo that has a file the other copy did not let go
/// stays; returns how many photos moved.
pub fn trash_left(root: &Path, left: &[FileAt], when: &str) -> Result<usize> {
    let mut by_folder: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for file in left {
        by_folder
            .entry(&file.folder)
            .or_default()
            .insert(file.name.to_lowercase());
    }
    let mut library = Library::open_or_create(root)?;
    let mut moved = 0;
    for (place, names) in by_folder {
        let Some(album) = AlbumTarget::from_relative_path(place) else {
            continue;
        };
        let files = FolderDb::open_or_create(&root.join(place))?.files()?;
        let whole = |stem: &str| {
            files
                .iter()
                .filter(|file| file.stem == stem)
                .all(|file| names.contains(&file.name.to_lowercase()))
        };
        let stems: BTreeSet<String> = files
            .iter()
            .filter(|file| names.contains(&file.name.to_lowercase()) && whole(&file.stem))
            .map(|file| file.stem.clone())
            .collect();
        let stems: Vec<String> = stems.into_iter().collect();
        moved += library.trash_photos(&album, &stems, when)?.moved;
    }
    Ok(moved)
}

/// Makes the empty folder at `to` a new copy of the library at `from`: the
/// same library, a copy name of its own, and nothing else yet. Syncing the
/// two then fills it.
pub fn start_copy(from: &Path, to: &Path) -> Result<Identity> {
    let library = Identity::read(from)?
        .ok_or_else(|| Error::NoIdentity(from.to_path_buf()))?
        .library;
    if fs::read_dir(to).map_err(Error::io(to))?.next().is_some() {
        return Err(Error::NotEmpty(to.to_path_buf()));
    }
    let rangee_dir = to.join(RANGEE_DIR);
    fs::create_dir(&rangee_dir).map_err(Error::io(&rangee_dir))?;
    let identity = Identity::new_copy_of(&library, to)?;
    // With its index, empty for now, it is a working drive like another.
    Library::open_or_create(to)?;
    Ok(identity)
}

/// Moves the albums of the copy at `root` to where the other copy has them.
fn move_albums(root: &Path, moves: &Moves) -> Result<()> {
    if *moves == Moves::default() {
        return Ok(());
    }
    let mut library = Library::open_or_create(root)?;
    for (name, new_name) in &moves.renamed {
        library.follow_rename(name, new_name)?;
    }
    for (from, to) in &moves.folders {
        library.move_folder(from, to)?;
    }
    Ok(())
}

/// Brings up to date the choice of albums written on the copy at `root`:
/// those renamed keep their place in it, and those made there are held.
fn follow_choice(root: &Path, renamed: &[&(String, String)]) -> Result<()> {
    let before = KeptAlbums::read(root)?;
    let mut choice = before.clone();
    for (name, new_name) in renamed {
        choice.rename(name, new_name);
        // Also where the album itself is not held.
        link::follow_rename(root, name, new_name)?;
    }
    for folder in discover_albums(root)? {
        let leaves = choice.leaving.contains(&folder.name().map(str::to_string));
        if folder.name().is_some() && !leaves && !choice.albums.wants(folder.name()) {
            choice.albums.say(folder.name(), Some(true));
        }
    }
    if choice != before {
        choice.write(root)?;
    }
    Ok(())
}

/// What syncing two copies did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Synced {
    /// Files brought to the copy at `here`, and to the one at `there`.
    pub to_here: Brought,
    pub to_there: Brought,
    /// Photos moved to the trash of each copy, for having left the other.
    pub trashed_here: usize,
    pub trashed_there: usize,
    /// Folders in which what is said or known of photos changed.
    pub folders_merged: usize,
    /// Albums renamed or filed otherwise on either copy, as on the other.
    pub albums_moved: usize,
}

impl Synced {
    /// Adds what a second sync of the same copies did.
    pub(crate) fn add(&mut self, more: Synced) {
        for (brought, more) in [
            (&mut self.to_here, more.to_here),
            (&mut self.to_there, more.to_there),
        ] {
            brought.files += more.files;
            // Those that failed the first time were tried again.
            brought.failed = more.failed;
            brought.stopped = more.stopped;
        }
        self.trashed_here += more.trashed_here;
        self.trashed_there += more.trashed_there;
        self.folders_merged += more.folders_merged;
        self.albums_moved += more.albums_moved;
    }
}

/// Makes the copies at `here` and `there` the same, but for the albums not
/// chosen for one of them: names and files the albums of each as the last
/// to change them did, brings to each the files it lacks, moves to the trash
/// of each the photos that left the other, then carries what is said and known of the photos both hold.
/// Stopped before the end, it leaves the rest for the next time.
pub fn sync(
    here: &Path,
    there: &Path,
    when: &str,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(SyncEvent),
) -> Result<Synced> {
    for root in [here, there] {
        lock::refuse(root)?;
    }
    let mut synced = Synced::default();
    let done = sync_steps(here, there, when, cancel, on_event, &mut synced);
    if synced != Synced::default() {
        // The index of each copy follows what its folders now hold, also
        // when the sync was stopped or failed on the way.
        for root in [here, there] {
            Library::open_or_create(root)?.sync()?;
        }
    }
    done.map(|()| synced)
}

/// Names and files the albums of each copy as the last to change them did,
/// and tells what differs besides.
pub(crate) fn follow_albums(here: &Path, there: &Path) -> Result<Differences> {
    let differences = compare(here, there)?;
    move_albums(here, &differences.moves_here)?;
    move_albums(there, &differences.moves_there)?;
    let renamed: Vec<&(String, String)> = [&differences.moves_here, &differences.moves_there]
        .into_iter()
        .flat_map(|moves| &moves.renamed)
        .collect();
    // Before files are brought, which would look like albums made there.
    follow_choice(here, &renamed)?;
    follow_choice(there, &renamed)?;
    Ok(differences)
}

fn sync_steps(
    here: &Path,
    there: &Path,
    when: &str,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(SyncEvent),
    synced: &mut Synced,
) -> Result<()> {
    // First: files are brought to where the albums are then.
    let differences = follow_albums(here, there)?;
    synced.albums_moved = differences.moves_here.albums() + differences.moves_there.albums();
    // Before files are brought: their small pictures are made on arrival.
    lens_ratio::merge(here, there)?;
    link::merge(here, there)?;
    synced.to_there = bring_across(here, there, &differences.to_there, cancel, on_event)?;
    if synced.to_there.stopped {
        return Ok(());
    }
    synced.to_here = bring_across(there, here, &differences.to_here, cancel, on_event)?;
    if synced.to_here.stopped {
        return Ok(());
    }
    synced.trashed_here = trash_left(here, &differences.left_there, when)?;
    synced.trashed_there = trash_left(there, &differences.left_here, when)?;
    // Compared again: the photos just brought are now held by both.
    synced.folders_merged = merge_said(here, there, &compare(here, there)?)?;
    let moved = keyword_tree::merge(here, there)?;
    for (root, moved) in [here, there].into_iter().zip(moved) {
        if !moved.is_empty() {
            let mut library = Library::open_or_create(root)?;
            library.sync()?;
            library.write_branches(&moved, cancel, &mut |_, _| {})?;
        }
    }
    if synced.to_here.failed.is_empty() && synced.to_there.failed.is_empty() {
        crate::synced::note(here, there, when)?;
    }
    Ok(())
}
