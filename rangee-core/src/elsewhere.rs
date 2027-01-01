//! What is known of every drive, kept on the computer and passed on to all
//! the drives: a copy of the database of each, with what else is told of it.
//! A drive that is not connected can then be searched, even from a computer
//! that never saw it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::error::{Error, Result};
use crate::folder_db::{FileRecord, RANGEE_DIR, TAKEN_AT_FORMAT, write_atomically};
use crate::hash::hash_reader;
use crate::library_db::{KnownThere, Library, unix_seconds};
use crate::names::file_part;
use crate::scan::SourceFile;
use crate::search::Search;
use crate::sync::album_of;

/// Where a drive keeps what is known of the others, under its `.rangee`
/// folder.
const ON_DRIVE: &str = "known-drives";

/// What is in the folder of a drive or of a backup: when it was last seen
/// otherwise than before, what it is called, and its files, each with a stamp
/// that changes with it. It is written last, so that what was cut short is
/// done again.
const ABOUT: &str = "ABOUT";
const READ: &str = "read ";
const NAME: &str = "name ";
const FILE: &str = "file ";

/// The folder of a drive is laid out as the drive is, so that its database
/// opens like any other.
const DATABASE: &str = ".rangee/library.db";
const IDENTITY: &str = ".rangee/IDENTITY";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct About {
    /// In seconds since 1970.
    read_at: i64,
    name: String,
    /// The stamp of each file, by its place.
    files: BTreeMap<String, String>,
}

impl About {
    /// When it changes, `now`: later than the last time, even if the clock was
    /// set back meanwhile.
    fn after(&self, now: i64) -> i64 {
        now.max(self.read_at + 1)
    }

    /// `None` when nothing is there, or nothing that can be understood:
    /// another takes its place.
    fn read(folder: &Path) -> Result<Option<About>> {
        let path = folder.join(ABOUT);
        match fs::read(&path) {
            Ok(content) => Ok(std::str::from_utf8(&content).ok().and_then(About::of_text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(Error::io(&path)(error)),
        }
    }

    fn of_text(text: &str) -> Option<About> {
        let mut lines = text.lines();
        let read_at = lines.next()?.strip_prefix(READ)?.parse().ok()?;
        let name = lines.next()?.strip_prefix(NAME)?.to_string();
        let mut files = BTreeMap::new();
        for line in lines {
            let (stamp, place) = line.strip_prefix(FILE)?.split_once(' ')?;
            // The drive may come from anywhere: nothing out of its folder.
            let inside = place
                .split('/')
                .all(|part| !matches!(part, "" | "." | ".."));
            if !inside {
                return None;
            }
            files.insert(place.to_string(), stamp.to_string());
        }
        Some(About {
            read_at,
            name,
            files,
        })
    }

    fn write(&self, folder: &Path) -> Result<()> {
        let mut text = format!("{READ}{}\n{NAME}{}\n", self.read_at, self.name);
        for (place, stamp) in &self.files {
            text.push_str(&format!("{FILE}{stamp} {place}\n"));
        }
        fs::create_dir_all(folder).map_err(Error::io(folder))?;
        write_atomically(&folder.join(ABOUT), &text)
    }
}

/// Where the content of a file comes from.
pub enum Content {
    Text(String),
    File(PathBuf),
}

/// A file that tells something of a drive, besides its database. Its stamp
/// is one word, which changes with it.
pub struct Told {
    pub place: String,
    pub stamp: String,
    pub content: Content,
}

/// The folder of the backup of this name: a backup has no identifier.
pub fn backup_folder(name: &str) -> String {
    let sum = hash_reader(name.as_bytes()).expect("reading from memory cannot fail");
    format!("online-{}", &sum[..32])
}

fn is_backup(folder: &str) -> bool {
    folder.starts_with("online-")
}

/// Written beside, then put in place: what is there is whole.
fn put(place: &Path, write: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let folder = place.parent().unwrap_or(place);
    fs::create_dir_all(folder).map_err(Error::io(folder))?;
    let beside = place.with_extension("new");
    remove(&beside)?;
    write(&beside)?;
    fs::rename(&beside, place).map_err(Error::io(place))
}

fn copy_file(from: &Path, to: &Path) -> Result<()> {
    put(to, |beside| {
        fs::copy(from, beside).map_err(Error::io(from))?;
        Ok(())
    })
}

fn remove(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(Error::io(path)(error)),
        _ => Ok(()),
    }
}

/// The folders there are, each named after a drive or a backup.
fn folders_in(known: &Path) -> Result<Vec<String>> {
    let entries = match fs::read_dir(known) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::io(known)(error)),
    };
    let mut folders = Vec::new();
    for entry in entries {
        let name = entry.map_err(Error::io(known))?.file_name();
        folders.extend(name.to_str().map(str::to_string));
    }
    folders.sort();
    Ok(folders)
}

/// Copies the database of a connected drive to the folder `known` of the
/// computer, if it changed. `now` is in seconds since 1970.
pub fn remember(library: &Library, known: &Path, now: i64) -> Result<()> {
    let root = library.root();
    let source = root.join(DATABASE);
    let metadata = fs::metadata(&source).map_err(Error::io(&source))?;
    let modified = metadata.modified().map_err(Error::io(&source))?;
    let since = modified.duration_since(UNIX_EPOCH).unwrap_or_default();
    let stamp = format!("{}-{}", since.as_nanos(), metadata.len());
    let folder = known.join(&library.identity().copy);
    let mut about = About::read(&folder)?.unwrap_or_default();
    let name = root.display().to_string();
    if about.name == name && about.files.get(DATABASE) == Some(&stamp) {
        return Ok(());
    }
    put(&folder.join(DATABASE), |beside| library.copy_to(beside))?;
    copy_file(&root.join(IDENTITY), &folder.join(IDENTITY))?;
    about.files.insert(DATABASE.to_string(), stamp);
    // It never changes.
    about.files.insert(IDENTITY.to_string(), "1".to_string());
    about.name = name;
    about.read_at = about.after(now);
    about.write(&folder)
}

/// Keeps what else is told of a drive, or of a backup, that is called `name`:
/// all of it, in place of what was told before.
pub fn tell(known: &Path, folder: &str, name: &str, told: Vec<Told>, now: i64) -> Result<()> {
    let folder = known.join(folder);
    let before = About::read(&folder)?.unwrap_or_default();
    let of_library = |place: &str| place == DATABASE || place == IDENTITY;
    let mut about = About {
        read_at: before.after(now),
        name: name.to_string(),
        files: (before.files.iter())
            .filter(|(place, _)| of_library(place))
            .map(|(place, stamp)| (place.clone(), stamp.clone()))
            .collect(),
    };
    for one in told {
        if before.files.get(&one.place) != Some(&one.stamp) {
            let to = folder.join(&one.place);
            match one.content {
                Content::Text(text) => put(&to, |beside| {
                    fs::write(beside, &text).map_err(Error::io(beside))
                })?,
                Content::File(from) => copy_file(&from, &to)?,
            }
        }
        about.files.insert(one.place, one.stamp);
    }
    if about.files != before.files || about.name != before.name {
        about.write(&folder)?;
        remove_others(&folder, &before, &about)?;
    }
    Ok(())
}

/// Deletes the files that were there before and are no more.
fn remove_others(folder: &Path, before: &About, now: &About) -> Result<()> {
    let gone = before
        .files
        .keys()
        .filter(|place| !now.files.contains_key(*place));
    for place in gone {
        remove(&folder.join(place))?;
    }
    Ok(())
}

/// Gives to the connected drive at `root` what the computer knows of the
/// others, and to the computer what the drive knows of them: the most recent
/// wins. Tells which folders of the computer changed.
pub fn exchange(known: &Path, root: &Path, copy: &str) -> Result<Vec<String>> {
    let drive = root.join(RANGEE_DIR).join(ON_DRIVE);
    pass(known, &drive, copy)?;
    pass(&drive, known, copy)
}

fn pass(from: &Path, to: &Path, but: &str) -> Result<Vec<String>> {
    let mut passed = Vec::new();
    for name in folders_in(from)?.into_iter().filter(|name| name != but) {
        let (source, target) = (from.join(&name), to.join(&name));
        let Some(about) = About::read(&source)? else {
            continue;
        };
        let before = About::read(&target)?;
        if before
            .as_ref()
            .is_some_and(|before| before.read_at >= about.read_at)
        {
            continue;
        }
        let before = before.unwrap_or_default();
        for (place, stamp) in &about.files {
            if before.files.get(place) != Some(stamp) {
                copy_file(&source.join(place), &target.join(place))?;
            }
        }
        about.write(&target)?;
        remove_others(&target, &before, &about)?;
        passed.push(name);
    }
    Ok(passed)
}

/// Forgets a drive or a backup. That it was forgotten is more recent than what
/// the other drives say of it: only itself, seen again, says otherwise.
pub fn forget(known: &Path, folder: &str, now: i64) -> Result<()> {
    let folder = known.join(folder);
    let Some(before) = About::read(&folder)? else {
        return Ok(());
    };
    let about = About {
        read_at: before.after(now),
        name: before.name.clone(),
        files: BTreeMap::new(),
    };
    about.write(&folder)?;
    remove_others(&folder, &before, &about)
}

/// Forgets that the drive that is this `copy` holds an album.
pub fn forget_album(known: &Path, copy: &str, album: &str, now: i64) -> Result<()> {
    let folder = known.join(copy);
    let Some(mut about) = About::read(&folder)? else {
        return Ok(());
    };
    if !about.files.contains_key(DATABASE) {
        return Ok(());
    }
    let mut library = Library::open_or_create(&folder)?;
    for path in library.album_paths()? {
        if album_of(&path).as_deref() == Some(album) {
            library.forget_album(&path)?;
        }
    }
    about
        .files
        .insert(DATABASE.to_string(), format!("without-{now}"));
    about.read_at = about.after(now);
    about.write(&folder)
}

/// What the computer keeps of a drive or of a backup.
pub struct Kept {
    /// Where the drive was, or what the backup is called.
    pub name: String,
    folder: PathBuf,
    about: About,
}

impl Kept {
    /// `None` for one never seen.
    pub fn read(known: &Path, folder: &str) -> Result<Option<Kept>> {
        let folder = known.join(folder);
        Ok(About::read(&folder)?.map(|about| Kept {
            name: about.name.clone(),
            folder,
            about,
        }))
    }

    pub fn is_forgotten(&self) -> bool {
        self.about.files.is_empty()
    }

    /// The files under a folder, `""` for all, by their places.
    pub fn files<'a>(&'a self, under: &'a str) -> impl Iterator<Item = (&'a str, PathBuf)> + 'a {
        (self.about.files.keys())
            .filter(move |place| place.starts_with(under))
            .map(|place| (place.as_str(), self.folder.join(place)))
    }
}

/// The names of the backups that are known.
pub fn backups(known: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for folder in folders_in(known)?.iter().filter(|folder| is_backup(folder)) {
        let kept = Kept::read(known, folder)?;
        names.extend(
            kept.filter(|kept| !kept.is_forgotten())
                .map(|kept| kept.name),
        );
    }
    Ok(names)
}

/// The databases kept of the drives but these `open` copies, each with where
/// its drive was, and why some cannot be read.
fn others(known: &Path, open: &[&str]) -> (Vec<(PathBuf, Library)>, Vec<Error>) {
    let folders = match folders_in(known) {
        Ok(folders) => folders,
        Err(error) => return (Vec::new(), vec![error]),
    };
    let (mut libraries, mut errors) = (Vec::new(), Vec::new());
    for folder in folders
        .iter()
        .filter(|folder| !open.contains(&folder.as_str()))
    {
        let opened = Kept::read(known, folder).and_then(|kept| {
            let kept = kept.filter(|kept| kept.about.files.contains_key(DATABASE));
            // One kept by an earlier rangée is brought up to date.
            kept.map(|kept| {
                Ok((
                    PathBuf::from(&kept.name),
                    Library::open_or_create(&kept.folder)?,
                ))
            })
            .transpose()
        });
        match opened {
            Ok(library) => libraries.extend(library),
            Err(error) => errors.push(error),
        }
    }
    (libraries, errors)
}

/// The files of the drives that are not the active one, by what a card tells
/// of a file without its content being read: its size and its name in lower
/// case.
#[derive(Debug, Default)]
pub struct FilesElsewhere {
    drives: Vec<PathBuf>,
    files: HashMap<(u64, String), Vec<KnownFile>>,
}

#[derive(Debug)]
struct KnownFile {
    /// Its rank among the drives.
    drive: usize,
    mtime: Option<i64>,
    taken_at: String,
}

impl FilesElsewhere {
    /// Reads what the computer knows of the drives but the `active` copy.
    pub fn read(known: &Path, active: &str) -> (FilesElsewhere, Vec<Error>) {
        let mut found = FilesElsewhere::default();
        let (libraries, mut errors) = others(known, &[active]);
        for (root, library) in libraries {
            let files = match library.files_known() {
                Ok(files) => files,
                Err(error) => {
                    errors.push(error);
                    continue;
                }
            };
            let drive = found.drives.len();
            found.drives.push(root);
            for file in files {
                let key = (file.size, file_part(&file.name).to_lowercase());
                found.files.entry(key).or_default().push(KnownFile {
                    drive,
                    mtime: file.mtime,
                    taken_at: file.taken_at,
                });
            }
        }
        (found, errors)
    }

    /// Where the drive was that seems to hold this file: one with the same
    /// name, size and time, as [`Library::looks_imported`] tells. Not a
    /// proof: nothing is to be deleted for it.
    pub fn holder(&self, file: &SourceFile) -> Option<&Path> {
        let known = self.files.get(&(file.size, file.name.to_lowercase()))?;
        let taken_at = file.taken_at.format(TAKEN_AT_FORMAT).to_string();
        let mtime = unix_seconds(file.modified);
        let same = |one: &&KnownFile| one.taken_at == taken_at || one.mtime == Some(mtime);
        let found = known.iter().find(same)?;
        Some(&self.drives[found.drive])
    }
}

impl KnownThere {
    /// Whether it seems to be the same file: neither is read.
    fn is(&self, other: &KnownThere) -> bool {
        self.size == other.size
            && file_part(&self.name).eq_ignore_ascii_case(file_part(&other.name))
            && (self.taken_at == other.taken_at
                || (self.mtime.is_some() && self.mtime == other.mtime))
    }
}

impl From<&SourceFile> for KnownThere {
    fn from(file: &SourceFile) -> KnownThere {
        KnownThere {
            name: file.name.clone(),
            size: file.size,
            mtime: Some(unix_seconds(file.modified)),
            taken_at: file.taken_at.format(TAKEN_AT_FORMAT).to_string(),
        }
    }
}

impl From<&FileRecord> for KnownThere {
    fn from(file: &FileRecord) -> KnownThere {
        KnownThere {
            name: file.name.clone(),
            size: file.size,
            mtime: Some(file.mtime),
            taken_at: file.taken_at.clone(),
        }
    }
}

/// One name is one album over all the drives: refuses to a drive that has no
/// album of that name one that is to hold these files, when a drive it knows
/// of has another. The same album, on a copy of the drive say, holds some of
/// the files.
pub(crate) fn refuse_name_elsewhere(
    library: &Library,
    name: &str,
    files: &[KnownThere],
) -> Result<()> {
    let known = library.root().join(RANGEE_DIR).join(ON_DRIVE);
    // What cannot be read of another drive is no reason to stop working on
    // this one.
    let (others, _) = others(&known, &[&library.identity().copy]);
    for (drive, other) in others {
        let Some(there) = other.files_of_album_named(name)? else {
            continue;
        };
        if !there
            .iter()
            .any(|one| files.iter().any(|file| file.is(one)))
        {
            return Err(Error::AlbumNamedElsewhere {
                name: name.to_string(),
                drive,
            });
        }
    }
    Ok(())
}

impl Library {
    /// Whether files can be imported to the album of that name: refused when
    /// it would be new here, and is the name of another album on a drive that
    /// is known.
    pub fn can_import_to(&self, name: &str, files: &[SourceFile]) -> Result<()> {
        if !self.folders_of_album(name)?.is_empty() {
            return Ok(());
        }
        let files: Vec<KnownThere> = files.iter().map(KnownThere::from).collect();
        refuse_name_elsewhere(self, name, &files)
    }
}

/// An album some photos of which were found on drives that are not the active
/// one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundElsewhere {
    /// `None` for photos filed by day.
    pub album: Option<String>,
    /// How many were found, each counted once.
    pub photos: usize,
    /// The copies that hold some, and where each was.
    pub drives: Vec<(String, PathBuf)>,
}

/// Looks for photos on every drive but the open ones, and leaves out those
/// that an open one holds too.
pub fn search(
    known: &Path,
    open: &[&Library],
    search: &Search,
) -> Result<(Vec<FoundElsewhere>, Vec<Error>)> {
    struct Group {
        album: Option<String>,
        libraries: BTreeSet<String>,
        photos: HashSet<u64>,
        drives: Vec<(String, PathBuf)>,
    }
    let mut here: HashSet<u64> = HashSet::new();
    for library in open {
        here.extend(library.photos_seen()?.iter().map(|photo| photo.id));
    }
    let copies: Vec<&str> = open
        .iter()
        .map(|one| one.identity().copy.as_str())
        .collect();
    let (libraries, mut errors) = others(known, &copies);
    let search = search.with_names(|name| {
        let away = libraries.iter().map(|(_, library)| library);
        for library in open.iter().copied().chain(away) {
            if library.is_named(name)? {
                return Ok(true);
            }
        }
        Ok(false)
    })?;
    let mut groups: Vec<Group> = Vec::new();
    for (root, library) in libraries {
        let found = match library.ids_matching(&search) {
            Ok(found) => found,
            Err(error) => {
                errors.push(error);
                continue;
            }
        };
        let mut albums: BTreeMap<Option<String>, HashSet<u64>> = BTreeMap::new();
        for (folder, id) in found.into_iter().filter(|(_, id)| !here.contains(id)) {
            albums.entry(album_of(&folder)).or_default().insert(id);
        }
        let identity = library.identity();
        for (album, photos) in albums {
            // As the albums of the left panel are gathered.
            let same = groups.iter_mut().find(|group| {
                group.album == album
                    && (group.libraries.contains(&identity.library)
                        || !group.photos.is_disjoint(&photos))
            });
            let drive = (identity.copy.clone(), root.clone());
            match same {
                Some(group) => {
                    group.libraries.insert(identity.library.clone());
                    group.photos.extend(photos);
                    group.drives.push(drive);
                }
                None => groups.push(Group {
                    album,
                    libraries: BTreeSet::from([identity.library.clone()]),
                    photos,
                    drives: vec![drive],
                }),
            }
        }
    }
    // Those in no album last.
    groups.sort_by_key(|group| (group.album.is_none(), group.album.clone()));
    let found = groups.into_iter().map(|group| FoundElsewhere {
        album: group.album,
        photos: group.photos.len(),
        drives: group.drives,
    });
    Ok((found.collect(), errors))
}
