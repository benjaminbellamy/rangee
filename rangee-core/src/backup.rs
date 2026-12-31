//! Keeps an encrypted copy of libraries on an online storage, and brings them
//! back from there.
//!
//! What a storage holds, all of it age files (<https://age-encryption.org>):
//!
//! - `key.age`, opened by the passphrase: the key that opens the rest;
//! - `files/…`, each content once, whatever its names and places;
//! - `lists/<library>/<when>.age`, one for each backup: every file of the
//!   library, where it is and what tells its content. Those of an earlier
//!   rangée, `lists/<when>.age`, are all of one library.
//!
//! Without rangée, `age -d key.age > key` then `age -d -i key <file>` read
//! them, with an age that knows its post-quantum keys. Nothing is ever
//! deleted there.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::iter;
use std::path::{Component, Path};
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use age::secrecy::{ExposeSecret, SecretString};
use chrono::{DateTime, Datelike};
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::copy::{CopyError, copy_verified_from, remove_empty_incoming};
use crate::drives::{holds_nothing, in_no_library};
use crate::folder_db::{FolderDb, RANGEE_DIR, TRASH_DIR, has_folder_db, listed_files};
use crate::folder_db::{file_stamp, write_atomically};
use crate::gone;
use crate::hash::{CHUNK_SIZE, hash_file, to_hex};
use crate::identity::Identity;
use crate::kept_albums::KeptAlbums;
use crate::library_db::{AlbumTarget, Library, discover_albums};
use crate::names::{EXPORT_DIRS, RAW_DIR, split_extension};
use crate::platform::available_space;
use crate::s3::keyed_hash;
use crate::store::{Arrived, Arriving, Place, Store};
use crate::sync::album_of;
use crate::tally::{Seen, seen_id};
use crate::{Error, Result};

pub mod look;

const KEY: &str = "key.age";
pub(crate) const FILES: &str = "files/";
pub(crate) const LISTS: &str = "lists/";
const LIST_VERSION: u64 = 1;
/// How hard a passphrase is to guess: as the age tool does, about a second
/// for each try. The same on every computer, for a slow one to be able to
/// restore what a fast one sent.
const PASSPHRASE_WORK: u8 = 18;
/// A file no larger than this is sent whole, and a larger one in parts of
/// this size, or more for them to be no more than a storage accepts.
const PART: usize = 8 * 1024 * 1024;
const MOST_PARTS: u64 = 9_000;
/// Files in a row that could not be read before giving up: the drive is
/// then more likely gone than each of them damaged.
const MOST_FAILURES: usize = 20;
/// Names the files being restored until all are there.
const RESTORING: &str = "RESTORING";
/// What the root of a drive keeps for itself: who it is, what can be made
/// again from the folders, and what is only true of that drive.
const NOT_BACKED_UP: [&str; 12] = [
    "library.db",
    "IDENTITY",
    "SYNCED",
    "IN_USE",
    "QUEUE",
    "import-speed",
    "panel",
    "leaving",
    // Which albums one drive holds: restored whole, a library holds them all.
    crate::kept_albums::FILE_NAME,
    crate::lock::FILE_NAME,
    crate::speed::FILE,
    RESTORING,
];
const INCOMING: &str = "incoming";

/// What backing up and restoring tell while they go.
pub enum BackupEvent<'a> {
    /// How many files are to be sent, or restored, and their size.
    ToDo { files: usize, bytes: u64 },
    /// Bytes sent, or restored.
    Bytes(u64),
    /// A file is there: its place.
    Done(&'a str),
    /// The files that follow are those of this album; `None` for the photos
    /// filed by day.
    Album(Option<&'a str>),
    /// A file was left out, and why. The others go on.
    Failed(&'a str, &'a str),
}

/// What backing up or restoring did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub files: usize,
    /// The place of each file left out, with why.
    pub failed: Vec<(String, String)>,
    /// It was stopped before the end: the next time goes on from there.
    pub stopped: bool,
    /// After a backup, the places of the files of the library the store
    /// does not hold. `None` when it was stopped too early to know.
    pub lacking: Option<BTreeSet<String>>,
    /// The photos the store holds whole, whichever drive sent them.
    pub photos: Vec<Seen>,
}

/// What a store holds of a library.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Held {
    /// The places of the files that could not be brought back from it.
    pub lacking: BTreeSet<String>,
    /// The photos it holds whole, whichever drive sent them.
    pub photos: Vec<Seen>,
}

/// A file of a library as a list tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Listed {
    /// From its folder, with `/`.
    name: String,
    size: u64,
    /// In nanoseconds since the Unix epoch.
    modified: i64,
    sha256: String,
}

/// The albums a backup is made of, or a copy. An album goes whole or not at
/// all.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Albums {
    /// Whether an album nothing was said of is sent.
    pub by_default: bool,
    /// Whether these are, whatever goes for the others. `None` stands for the
    /// photos filed by day, without an album.
    pub said: BTreeMap<Option<String>, bool>,
}

impl Albums {
    pub fn all() -> Albums {
        Albums {
            by_default: true,
            said: BTreeMap::new(),
        }
    }

    /// This one and no other.
    pub fn only(album: &str) -> Albums {
        Albums {
            by_default: false,
            said: BTreeMap::from([(Some(album.to_string()), true)]),
        }
    }

    pub fn wants(&self, album: Option<&str>) -> bool {
        self.said_of(album).unwrap_or(self.by_default)
    }

    /// Whether there may be anything to send.
    pub fn sends_any(&self) -> bool {
        self.by_default || self.said.values().any(|send| *send)
    }

    /// What was said of this album, `None` when it goes as the others.
    pub fn said_of(&self, album: Option<&str>) -> Option<bool> {
        self.said.get(&album.map(str::to_string)).copied()
    }

    pub fn say(&mut self, album: Option<&str>, send: Option<bool>) {
        let album = album.map(str::to_string);
        match send {
            Some(send) => self.said.insert(album, send),
            None => self.said.remove(&album),
        };
    }
}

/// How a storage keeps the photos: what it keeps for less costs something
/// to read again, and is paid for a while even when deleted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StorageClass {
    #[default]
    Standard,
    InfrequentAccess,
    ActiveArchive,
}

impl StorageClass {
    pub const ALL: [StorageClass; 3] = [
        StorageClass::Standard,
        StorageClass::InfrequentAccess,
        StorageClass::ActiveArchive,
    ];

    /// Its name among those of S3.
    pub fn code(self) -> &'static str {
        match self {
            StorageClass::Standard => "STANDARD",
            StorageClass::InfrequentAccess => "STANDARD_IA",
            StorageClass::ActiveArchive => "GLACIER_IR",
        }
    }
}

/// When a backup was made, as a [`Day`] has it: colons are awkward in the
/// names of objects.
fn list_name(when: &str) -> String {
    when.replace(':', "-")
}

/// One backup of one library. The latest is the greatest.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day {
    /// When it was made, with dashes in place of colons.
    pub when: String,
    pub library: String,
    /// Whether its list is where an earlier rangée put them: a storage was
    /// then for one library alone.
    alone: bool,
}

impl Day {
    /// The backup made at `when` of a library.
    pub fn new(library: &str, when: &str) -> Day {
        Day {
            when: list_name(when),
            library: library.to_string(),
            alone: false,
        }
    }

    fn key(&self) -> String {
        match self.alone {
            true => format!("{LISTS}{}.age", self.when),
            false => format!("{LISTS}{}/{}.age", self.library, self.when),
        }
    }
}

/// The last backup of each library as things were at `when`, in the order of
/// `days`, which are sorted.
pub fn as_of(days: &[Day], when: &str) -> Vec<Day> {
    let until = days.iter().filter(|day| day.when.as_str() <= when);
    let last: BTreeMap<&str, &Day> = until.map(|day| (day.library.as_str(), day)).collect();
    let mut last: Vec<Day> = last.into_values().cloned().collect();
    last.sort();
    last
}

/// An album a list tells of, as it can be brought back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Restorable {
    /// `None` for the photos filed by day.
    pub name: Option<String>,
    /// Its folders, from the root of the drive.
    pub folders: Vec<String>,
    /// How many photos and videos the store holds with all their files.
    pub photos: usize,
    /// How many others it was told of, but was not sent whole.
    pub lacking: usize,
    /// The size of what would come back.
    pub bytes: u64,
}

/// A restore that did not reach its end, as its folder tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Begun {
    /// Which list it is of.
    pub when: String,
    /// Not told by an earlier rangée: a storage then held one library.
    pub library: Option<String>,
    /// The folders asked for; `None` for all.
    pub folders: Option<BTreeSet<String>>,
}

impl Begun {
    /// What a restore stopped in the folder at `to` was doing, if one was.
    pub fn read(to: &Path) -> Result<Option<Begun>> {
        let mark = to.join(RANGEE_DIR).join(RESTORING);
        let text = match fs::read_to_string(&mark) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(Error::io(&mark)(error)),
        };
        let mut lines = text.lines();
        let list = lines.next().unwrap_or_default();
        let (when, library) = match list.split_once(' ') {
            Some((when, library)) => (when, Some(library.to_string())),
            None => (list, None),
        };
        let folders: BTreeSet<String> = lines.map(str::to_string).collect();
        Ok(Some(Begun {
            when: when.to_string(),
            library,
            folders: (!folders.is_empty()).then_some(folders),
        }))
    }

    fn write(&self, to: &Path) -> Result<()> {
        let list = match &self.library {
            Some(library) => format!("{} {library}", self.when),
            None => self.when.clone(),
        };
        let folders = self.folders.iter().flatten().map(String::as_str);
        let lines: Vec<&str> = iter::once(list.as_str()).chain(folders).collect();
        write_atomically(&to.join(RANGEE_DIR).join(RESTORING), &lines.join("\n"))
    }

    fn is_of_library(&self, library: &str) -> bool {
        self.library.as_deref().is_none_or(|own| own == library)
    }

    /// Whether it is of this backup.
    pub fn is_of(&self, day: &Day) -> bool {
        list_name(&self.when) == day.when && self.is_of_library(&day.library)
    }
}

/// Checks that a library can be restored in the folder at `to`: it holds
/// nothing, or a restore that was stopped, which is returned, and it is in no
/// other library.
pub fn can_restore_in(to: &Path) -> Result<Option<Begun>> {
    in_no_library(to)?;
    if let Some(begun) = Begun::read(to)? {
        return Ok(Some(begun));
    }
    holds_nothing(to)?;
    Ok(None)
}

/// Why a file is not restored.
pub const NOT_THERE: &str = "it is not in this storage";
pub const NOT_AS_SENT: &str = "it is not the file that was sent";

/// The photo or the video a file of a folder is part of; `None` for what
/// goes with one, or was made from it.
fn photo_of(name: &str) -> Option<String> {
    let in_raw = format!("{RAW_DIR}/");
    let file = name.strip_prefix(&in_raw).unwrap_or(name);
    let (stem, extension) = split_extension(file);
    let is_photo =
        !file.contains('/') && extension.is_some_and(|it| !it.eq_ignore_ascii_case("xmp"));
    is_photo.then(|| stem.to_lowercase())
}

fn is_raw(name: &str) -> bool {
    name.starts_with(&format!("{RAW_DIR}/"))
}

/// Which drive a folder was sent from.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SentFrom {
    copy: String,
    /// When the last thing said of its photos had changed; empty when
    /// nothing was said.
    said: String,
}

/// An album the backup holds newer words of than a drive does.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct NewerThere {
    /// `None` for the photos filed by day.
    pub album: Option<String>,
    /// The drive that sent them, by what tells copies of a library apart.
    pub copy: String,
}

/// Every file a library held when it was backed up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    pub library: String,
    pub when: String,
    /// What the drive that was backed up is called. Not told by the lists of
    /// an earlier rangée.
    pub drive: Option<String>,
    /// By folder, from the root of the drive with `/`; the root is empty.
    folders: BTreeMap<String, Vec<Listed>>,
    /// Not told by the lists of an earlier rangée.
    from: BTreeMap<String, SentFrom>,
}

impl List {
    /// The folders of photos, as [`Library::album_paths`] tells them.
    pub fn folders(&self) -> impl Iterator<Item = &str> {
        self.folders
            .keys()
            .map(String::as_str)
            .filter(|folder| !folder.is_empty() && !folder.starts_with(RANGEE_DIR))
    }

    /// Its albums, those filed by day first, and what is held of each.
    fn restorable(&self, is_held: impl Fn(&Listed) -> bool) -> Vec<Restorable> {
        let mut albums: BTreeMap<Option<String>, Restorable> = BTreeMap::new();
        for folder in self.folders() {
            let name = album_of(folder);
            let album = albums.entry(name.clone()).or_insert_with(|| Restorable {
                name,
                ..Restorable::default()
            });
            album.folders.push(folder.to_string());
            // Whether all the files of each photo are there.
            let mut photos: BTreeMap<String, bool> = BTreeMap::new();
            for file in &self.folders[folder] {
                let is_there = is_held(file);
                if is_there {
                    album.bytes += file.size;
                }
                if let Some(photo) = photo_of(&file.name) {
                    *photos.entry(photo).or_insert(true) &= is_there;
                }
            }
            let whole = photos.values().filter(|whole| **whole).count();
            album.photos += whole;
            album.lacking += photos.len() - whole;
        }
        albums.into_values().collect()
    }

    /// The photos all the files of which are held, those of the trash apart.
    /// The day of each is that of its file: when it was taken is not told.
    fn photos(&self, is_held: impl Fn(&Listed) -> bool) -> Vec<Seen> {
        let mut seen = Vec::new();
        for folder in self.folders() {
            let mut photos: BTreeMap<String, Vec<&Listed>> = BTreeMap::new();
            for file in &self.folders[folder] {
                if let Some(photo) = photo_of(&file.name) {
                    photos.entry(photo).or_default().push(file);
                }
            }
            for files in photos.into_values() {
                // The one a library knows the photo by.
                let first = files
                    .iter()
                    .min_by_key(|file| (is_raw(&file.name), &file.sha256));
                if files.iter().all(|file| is_held(file))
                    && let Some(first) = first
                    && let Some(id) = seen_id(&first.sha256)
                {
                    let day = DateTime::from_timestamp_nanos(first.modified).num_days_from_ce();
                    seen.push(Seen { id, day });
                }
            }
        }
        seen
    }

    fn write(&self) -> Vec<u8> {
        let folders: Vec<Value> = self
            .folders
            .iter()
            .map(|(folder, files)| {
                let files: Vec<Value> = files
                    .iter()
                    .map(|file| json!([file.name, file.size, file.modified, file.sha256]))
                    .collect();
                let mut told = json!({ "folder": folder, "files": files });
                if let Some(from) = self.from.get(folder) {
                    told["from"] = json!([from.copy, from.said]);
                }
                told
            })
            .collect();
        json!({
            "version": LIST_VERSION, "library": self.library, "when": self.when,
            "drive": self.drive, "folders": folders
        })
        .to_string()
        .into_bytes()
    }

    fn parse(text: &[u8]) -> Option<List> {
        let value: Value = serde_json::from_slice(text).ok()?;
        if value["version"] != LIST_VERSION {
            return None;
        }
        let mut folders = BTreeMap::new();
        let mut from = BTreeMap::new();
        for folder in value["folders"].as_array()? {
            let mut files = Vec::new();
            for file in folder["files"].as_array()? {
                files.push(Listed {
                    name: file[0].as_str()?.to_string(),
                    size: file[1].as_u64()?,
                    modified: file[2].as_i64()?,
                    sha256: file[3].as_str()?.to_string(),
                });
            }
            let name = folder["folder"].as_str()?;
            if let Some(told) = folder.get("from") {
                let sent = SentFrom {
                    copy: told[0].as_str()?.to_string(),
                    said: told[1].as_str()?.to_string(),
                };
                from.insert(name.to_string(), sent);
            }
            folders.insert(name.to_string(), files);
        }
        Some(List {
            library: value["library"].as_str()?.to_string(),
            when: value["when"].as_str()?.to_string(),
            drive: value["drive"].as_str().map(str::to_string),
            folders,
            from,
        })
    }
}

fn place_of(folder: &str, name: &str) -> String {
    match folder {
        "" => name.to_string(),
        _ => format!("{folder}/{name}"),
    }
}

/// Whether a place told by a list stays inside the drive it is restored on.
fn stays_inside(place: &str) -> bool {
    Path::new(place)
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
}

/// Where encrypted bytes wait until there are enough of them to be sent.
#[derive(Clone, Default)]
struct Waiting(Rc<RefCell<Vec<u8>>>);

impl Write for Waiting {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// What became of one file to send.
enum One {
    Sent,
    Failed(String),
    Stopped,
}

impl From<Arrived> for One {
    fn from(arrived: Arrived) -> One {
        match arrived {
            Arrived::Whole => One::Sent,
            Arrived::Damaged => One::Failed(NOT_AS_SENT.to_string()),
            Arrived::Stopped => One::Stopped,
        }
    }
}

/// The backup of some libraries, opened.
pub struct Backup {
    store: Box<dyn Store>,
    identity: age::pq::Identity,
    recipient: age::pq::Recipient,
    /// What the names of contents are made with: the storage cannot tell
    /// from them whether a known picture is there.
    naming: Vec<u8>,
    class: StorageClass,
    /// Whose the lists an earlier rangée put there are, once it was asked.
    alone: OnceLock<String>,
}

fn unreadable(what: &str) -> Error {
    Error::Backup(format!("{what} cannot be read"))
}

impl Backup {
    /// Opens the backup of a store; `None` when the store holds none yet.
    pub fn open(place: &dyn Place, passphrase: &str) -> Result<Option<Backup>> {
        let store = place.store()?;
        let Some(encrypted) = whole(store.as_ref(), KEY)? else {
            // Another key would make unreadable all that is there.
            if !store.keys_in(LISTS)?.is_empty() || !store.keys_in(FILES)?.is_empty() {
                return Err(Error::Backup(format!(
                    "the storage holds a backup, but its {KEY} is gone"
                )));
            }
            return Ok(None);
        };
        let mut opened = age::scrypt::Identity::new(SecretString::from(passphrase.to_string()));
        opened.set_max_work_factor(PASSPHRASE_WORK);
        let text = age::decrypt(&opened, &encrypted).map_err(|error| match error {
            age::DecryptError::DecryptionFailed
            | age::DecryptError::KeyDecryptionFailed
            | age::DecryptError::NoMatchingKeys => Error::WrongPassphrase,
            _ => unreadable(KEY),
        })?;
        let identity = std::str::from_utf8(&text)
            .ok()
            .and_then(|text| text.trim().parse().ok())
            .ok_or_else(|| unreadable(KEY))?;
        Ok(Some(Backup::with(store, identity)))
    }

    /// Opens the backup of a store, begun now when it holds none.
    pub fn open_or_start(place: &dyn Place, passphrase: &str) -> Result<Backup> {
        if let Some(backup) = Backup::open(place, passphrase)? {
            return Ok(backup);
        }
        let key = locked(&age::pq::Identity::generate(), passphrase)?;
        place.store()?.put_new(KEY, &key)?;
        // Read again: what counts is the key the store holds, and that
        // this passphrase opens it.
        Backup::open(place, passphrase)?.ok_or_else(|| unreadable(KEY))
    }

    /// Makes `new` open the backup in place of `old`; one is begun when the
    /// store holds none. Only the key is sent again: a store that keeps
    /// versions still has the one `old` opens.
    pub fn change_passphrase(place: &dyn Place, old: &str, new: &str) -> Result<Backup> {
        let Some(backup) = Backup::open(place, old)? else {
            return Backup::open_or_start(place, new);
        };
        backup.store.put(KEY, &locked(&backup.identity, new)?)?;
        Backup::open(place, new)?.ok_or_else(|| unreadable(KEY))
    }

    fn with(store: Box<dyn Store>, identity: age::pq::Identity) -> Backup {
        let secret = identity.to_string();
        Backup {
            store,
            recipient: identity.to_public(),
            naming: keyed_hash(secret.expose_secret().as_bytes(), b"names of contents"),
            identity,
            class: StorageClass::default(),
            alone: OnceLock::new(),
        }
    }

    /// The same backup, the photos sent from now on being kept so.
    pub fn stored_as(self, class: StorageClass) -> Backup {
        Backup { class, ..self }
    }

    /// The key of the object that holds a content.
    fn object_of(&self, sha256: &str) -> String {
        let name = to_hex(&keyed_hash(&self.naming, sha256.as_bytes()));
        format!("{FILES}{}/{name}.age", &name[..2])
    }

    /// Each backup of each library, the last one at the end.
    pub fn lists(&self) -> Result<Vec<Day>> {
        let mut days = Vec::new();
        let mut alone = Vec::new();
        for key in self.store.keys_in(LISTS)? {
            let name = key
                .strip_prefix(LISTS)
                .and_then(|key| key.strip_suffix(".age"));
            let Some(name) = name.filter(|name| stays_inside(name)) else {
                continue;
            };
            match name.split_once('/') {
                None => alone.push(name.to_string()),
                Some((library, when)) if !when.contains('/') => days.push(Day {
                    when: when.to_string(),
                    library: library.to_string(),
                    alone: false,
                }),
                Some(_) => {}
            }
        }
        if !alone.is_empty() {
            alone.sort();
            let library = self.library_of(&alone)?;
            days.extend(alone.into_iter().map(|when| Day {
                when,
                library: library.clone(),
                alone: true,
            }));
        }
        days.sort();
        Ok(days)
    }

    /// Whose the lists an earlier rangée made are: it refused to send two
    /// libraries to one store, and any of them tells.
    fn library_of(&self, alone: &[String]) -> Result<String> {
        if let Some(library) = self.alone.get() {
            return Ok(library.clone());
        }
        let mut told = Err(unreadable(LISTS));
        for when in alone.iter().rev() {
            told = self.list_at(&format!("{LISTS}{when}.age"));
            // Another one may be whole when this one is damaged.
            if !matches!(told, Err(Error::Backup(_))) {
                break;
            }
        }
        let library = told?.library;
        Ok(self.alone.get_or_init(|| library).clone())
    }

    /// The last backup of a library, if there is one.
    fn last_of(&self, library: &str) -> Result<Option<List>> {
        let days = self.lists()?;
        let last = days.iter().rfind(|day| day.library == library);
        last.map(|day| self.list(day)).transpose()
    }

    /// The list of one of [`Backup::lists`].
    pub fn list(&self, day: &Day) -> Result<List> {
        let key = day.key();
        let list = self.list_at(&key)?;
        match list.library == day.library {
            true => Ok(list),
            false => Err(unreadable(&key)),
        }
    }

    fn list_at(&self, key: &str) -> Result<List> {
        let mut reading = self.store.read(key)?.ok_or_else(|| unreadable(key))?;
        let mut text = Vec::new();
        let read = self
            .decrypted(&mut reading)
            .and_then(|mut opened| opened.read_to_end(&mut text));
        if read.is_err() {
            return Err(reading.failure().unwrap_or_else(|| unreadable(key)));
        }
        List::parse(&text).ok_or_else(|| unreadable(key))
    }

    /// The albums a list tells of, those filed by day first, and what the
    /// store holds of each now.
    pub fn restorable(&self, list: &List) -> Result<Vec<Restorable>> {
        let held = self.held()?;
        Ok(list.restorable(|file| held.contains(&self.object_of(&file.sha256))))
    }

    fn decrypted<'a>(&self, encrypted: impl Read + 'a) -> io::Result<impl Read + 'a> {
        age::Decryptor::new_buffered(BufReader::new(encrypted))
            .and_then(|sealed| sealed.decrypt(iter::once(&self.identity as &dyn age::Identity)))
            .map_err(io::Error::other)
    }

    /// The contents the store holds, by their key.
    fn held(&self) -> Result<HashSet<String>> {
        Ok(self.store.keys_in(FILES)?.into_iter().collect())
    }

    /// What could be brought back from this store alone, whoever filled it,
    /// of the library at `root` and of the last backup of it: another storage
    /// may copy itself there. `None` when no backup of any library reached it
    /// yet.
    pub fn held_of(&self, root: &Path) -> Result<Option<Held>> {
        let days = self.lists()?;
        let Some(latest) = days.last() else {
            return Ok(None);
        };
        let library = Identity::of(root)?.library;
        let (mut own, mut others) = (None, Vec::new());
        for day in as_of(&days, &latest.when) {
            match day.library == library {
                true => own = Some(self.list(&day)?),
                false => others.push(self.list(&day)?),
            }
        }
        let held = self.held()?;
        // Without a list that tells of it, a file cannot be restored.
        let mut told = HashSet::new();
        let mut lacking = BTreeSet::new();
        // What goes with the photos too, such as what was said of them.
        for (folder, files) in own.iter().flat_map(|list| &list.folders) {
            for file in files {
                if held.contains(&self.object_of(&file.sha256)) {
                    told.insert(&file.sha256);
                } else {
                    lacking.insert(place_of(folder, &file.name));
                }
            }
        }
        for folder in discover_albums(root)? {
            let place = folder.relative_path();
            for file in FolderDb::open_read_only(&root.join(&place))?.files()? {
                if !told.contains(&file.sha256) {
                    lacking.insert(place_of(&place, &file.name));
                }
            }
        }
        let mut photos = Vec::new();
        for list in own.iter().chain(&others) {
            let there = list.photos(|file| held.contains(&self.object_of(&file.sha256)));
            photos.extend(there);
        }
        Ok(Some(Held { lacking, photos }))
    }

    /// Encrypts what `source` hands over and sends it as `key`, kept as
    /// `class`, unless it is not the content `sha256` tells.
    #[allow(clippy::too_many_arguments)]
    fn send(
        &self,
        key: &str,
        class: StorageClass,
        source: &mut dyn Read,
        size: u64,
        sha256: &str,
        cancel: &AtomicBool,
        on_bytes: &mut dyn FnMut(u64),
    ) -> Result<One> {
        let mut upload = None;
        let outcome = self.send_parts(
            key,
            class,
            source,
            size,
            sha256,
            cancel,
            on_bytes,
            &mut upload,
        );
        if let Some(upload) = upload {
            if matches!(outcome, Ok(One::Sent)) {
                return upload.finish(cancel).map(One::from);
            } else {
                let dropped = upload.drop_it();
                // Why it was not sent matters more than the parts left.
                if outcome.is_ok() {
                    dropped?;
                }
            }
        }
        outcome
    }

    /// Sends a small file whole, a large one in parts: then `upload` is
    /// theirs, to finish or to drop.
    #[allow(clippy::too_many_arguments)]
    fn send_parts<'a>(
        &'a self,
        key: &str,
        class: StorageClass,
        source: &mut dyn Read,
        size: u64,
        sha256: &str,
        cancel: &AtomicBool,
        on_bytes: &mut dyn FnMut(u64),
        upload: &mut Option<Box<dyn Arriving + 'a>>,
    ) -> Result<One> {
        let part = PART.max((size / MOST_PARTS) as usize);
        let waiting = Waiting::default();
        let sealed = |error: io::Error| Error::Backup(error.to_string());
        let mut sealing =
            age::Encryptor::with_recipients(iter::once(&self.recipient as &dyn age::Recipient))
                .map_err(|error| Error::Backup(error.to_string()))?
                .wrap_output(waiting.clone())
                .map_err(sealed)?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; CHUNK_SIZE];
        // What was read since the last part left.
        let mut read_since = 0;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Ok(One::Stopped);
            }
            let read = match source.read(&mut buffer) {
                Ok(read) => read,
                Err(error) => return Ok(One::Failed(CopyError::Source(error).to_string())),
            };
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            sealing.write_all(&buffer[..read]).map_err(sealed)?;
            read_since += read as u64;
            if waiting.0.borrow().len() > part {
                let rest = waiting.0.borrow_mut().split_off(part);
                let full = waiting.0.replace(rest);
                if upload.is_none() {
                    *upload = Some(self.store.begin(key, class.code())?);
                }
                let upload = upload.as_mut().expect("it was just begun");
                upload.send(&full)?;
                on_bytes(std::mem::take(&mut read_since));
            }
        }
        if to_hex(&hasher.finalize()) != sha256 {
            return Ok(One::Failed(
                "it no longer matches the checksum its album keeps of it".to_string(),
            ));
        }
        sealing.finish().map_err(sealed)?;
        let last = waiting.0.take();
        let sent = match upload {
            Some(upload) => {
                upload.send(&last)?;
                One::Sent
            }
            None => {
                let arrived = self.store.send_whole(key, class.code(), &last, cancel)?;
                One::from(arrived)
            }
        };
        on_bytes(read_since);
        Ok(sent)
    }

    /// Sends what the library at `root` holds and the store lacks, and
    /// deletes nothing there: a photo that left the library stays. Nothing
    /// is written on the drive.
    ///
    /// The list of the library is sent before its photos: stopped at any
    /// time, what was sent can be restored.
    ///
    /// Only `albums` are sent; what the store holds of the others stays in
    /// the list, as it was. So does what another drive sent and this one
    /// lacks, unless it is known to have been deleted here.
    pub fn send_library(
        &self,
        root: &Path,
        albums: &Albums,
        when: &str,
        cancel: &AtomicBool,
        on_event: &mut dyn FnMut(BackupEvent),
    ) -> Result<Report> {
        let Identity { library, copy, .. } =
            Identity::read(root)?.ok_or_else(|| Error::NoIdentity(root.to_path_buf()))?;
        let before = self.last_of(&library)?;
        let drive = root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        let mut sending = Sending {
            backup: self,
            root,
            albums,
            left_out: Vec::new(),
            held: self.held()?,
            before,
            list: List {
                library,
                when: when.to_string(),
                drive,
                folders: BTreeMap::new(),
                from: BTreeMap::new(),
            },
            copy,
            to_send: Vec::new(),
            report: Report::default(),
            failures_in_a_row: 0,
            cancel,
            on_event,
        };
        sending.run()?;
        Ok(sending.report)
    }

    /// The albums, of those wanted, that another drive sent with things said
    /// of their photos since it was last synced with the drive at `root`:
    /// sent from there now, older words would replace them.
    pub fn newer_there(&self, root: &Path, albums: &Albums) -> Result<Vec<NewerThere>> {
        let Identity { library, copy: own } = Identity::of(root)?;
        let Some(last) = self.last_of(&library)? else {
            return Ok(Vec::new());
        };
        let mut newer = BTreeSet::new();
        for (folder, from) in &last.from {
            let album = album_of(folder);
            let folder_dir = root.join(folder);
            if from.copy == own || !albums.wants(album.as_deref()) || !has_folder_db(&folder_dir) {
                continue;
            }
            let synced = crate::synced::with(root, &from.copy)?.unwrap_or_default();
            if from.said <= synced {
                continue;
            }
            let here = match FolderDb::open_read_only(&folder_dir).and_then(|db| db.last_said()) {
                Ok(here) => here.unwrap_or_default(),
                // Backing up tells it, and leaves this album as it was sent.
                Err(Error::Db { .. } | Error::SchemaVersion { .. }) => continue,
                Err(error) => return Err(error),
            };
            if from.said != here {
                let copy = from.copy.clone();
                newer.insert(NewerThere { album, copy });
            }
        }
        Ok(newer.into_iter().collect())
    }

    /// Brings back to the empty folder at `to` the library as `list` tells
    /// it, or only the photos of `folders` when they are given. Each file is
    /// read back and compared with the checksum it was sent with. Stopped,
    /// it goes on when asked again with the same list.
    pub fn restore(
        &self,
        list: &List,
        folders: Option<&BTreeSet<String>>,
        to: &Path,
        cancel: &AtomicBool,
        on_event: &mut dyn FnMut(BackupEvent),
    ) -> Result<Report> {
        let asked = Begun {
            when: list.when.clone(),
            library: Some(list.library.clone()),
            folders: folders.cloned(),
        };
        let begun = can_restore_in(to)?;
        let is_same = |begun: &Begun| {
            begun.when == asked.when
                && begun.folders == asked.folders
                && begun.is_of_library(&list.library)
        };
        if begun.as_ref().is_some_and(|begun| !is_same(begun)) {
            return Err(Error::NotEmpty(to.to_path_buf()));
        }
        let held = self.held()?;
        let mut report = Report::default();
        let mut to_bring = Vec::new();
        let drive_trash = format!("{RANGEE_DIR}/{TRASH_DIR}/");
        for (folder, files) in &list.folders {
            // With only some albums, what is said of the whole library
            // comes too, but not the albums thrown away.
            if let Some(folders) = folders
                && !folder.is_empty()
                && !folders.contains(folder)
            {
                continue;
            }
            for file in files {
                let place = place_of(folder, &file.name);
                if folders.is_some() && place.starts_with(&drive_trash) {
                    continue;
                }
                if !stays_inside(&place) {
                    return Err(unreadable(&place));
                }
                // Only files proven whole are ever at their place.
                if to.join(&place).exists() {
                    continue;
                }
                if held.contains(&self.object_of(&file.sha256)) {
                    to_bring.push((folder, file, place));
                } else {
                    on_event(BackupEvent::Failed(&place, NOT_THERE));
                    report.failed.push((place, NOT_THERE.to_string()));
                }
            }
        }
        let bytes = to_bring.iter().map(|(_, file, _)| file.size).sum();
        let available = available_space(to).map_err(Error::io(to))?;
        if bytes > available {
            return Err(Error::DriveFull {
                needed: bytes,
                available,
            });
        }
        // Only now: refused, it leaves the folder as it was.
        if begun.is_none() {
            let rangee_dir = to.join(RANGEE_DIR);
            fs::create_dir(&rangee_dir).map_err(Error::io(&rangee_dir))?;
            asked.write(to)?;
        }
        on_event(BackupEvent::ToDo {
            files: to_bring.len(),
            bytes,
        });

        let mut visited = BTreeSet::new();
        for (folder, file, place) in to_bring {
            let folder_dir = to.join(folder);
            visited.insert(folder_dir.clone());
            match self.restore_one(file, &folder_dir, cancel, on_event)? {
                One::Sent => {
                    report.files += 1;
                    on_event(BackupEvent::Done(&place));
                }
                One::Failed(why) => {
                    on_event(BackupEvent::Failed(&place, &why));
                    report.failed.push((place, why));
                }
                One::Stopped => {
                    report.stopped = true;
                    break;
                }
            }
        }
        for folder_dir in visited {
            remove_empty_incoming(&folder_dir).map_err(Error::io(&folder_dir))?;
        }
        if report.stopped {
            return Ok(report);
        }
        // Another copy of the same library, that syncs with those left.
        if Identity::read(to)?.is_none() {
            Identity::new_copy_of(&list.library, to)?;
        }
        if let Some(folders) = folders {
            let mut choice = KeptAlbums::default();
            for folder in folders {
                let album = AlbumTarget::from_relative_path(folder);
                let album = album.as_ref().and_then(AlbumTarget::name);
                choice.albums.say(album, Some(true));
            }
            choice.write(to)?;
        }
        // It holds what was said on the drives that sent it, until then.
        let senders: Vec<&str> = list.from.values().map(|from| from.copy.as_str()).collect();
        crate::synced::note_with(to, &senders, &list.when)?;
        Library::open_or_create(to)?.sync()?;
        let mark = to.join(RANGEE_DIR).join(RESTORING);
        fs::remove_file(&mark).map_err(Error::io(&mark))?;
        Ok(report)
    }

    fn restore_one(
        &self,
        file: &Listed,
        folder_dir: &Path,
        cancel: &AtomicBool,
        on_event: &mut dyn FnMut(BackupEvent),
    ) -> Result<One> {
        let key = self.object_of(&file.sha256);
        let mut reading = self.store.read(&key)?.ok_or_else(|| unreadable(&key))?;
        let modified = match file.modified >= 0 {
            true => UNIX_EPOCH + Duration::from_nanos(file.modified.unsigned_abs()),
            false => UNIX_EPOCH - Duration::from_nanos(file.modified.unsigned_abs()),
        };
        // Told once as it is written, and again as it is read back: the
        // first is what the line brought.
        let mut written = 0;
        let copied = self
            .decrypted(&mut reading)
            .map_err(CopyError::Source)
            .and_then(|mut opened| {
                copy_verified_from(
                    &mut opened,
                    file.size,
                    folder_dir,
                    &file.name,
                    modified,
                    cancel,
                    &mut |bytes| {
                        if written < file.size {
                            written += bytes;
                            on_event(BackupEvent::Bytes(bytes));
                        }
                    },
                )
            });
        let destination = folder_dir.join(&file.name);
        match copied {
            Ok(sha256) if sha256 == file.sha256 => Ok(One::Sent),
            Ok(_) => {
                fs::remove_file(&destination).map_err(Error::io(&destination))?;
                Ok(One::Failed(NOT_AS_SENT.to_string()))
            }
            Err(CopyError::Cancelled) => Ok(One::Stopped),
            Err(CopyError::Destination(error)) => Err(Error::io(&destination)(error)),
            Err(error) => match reading.failure() {
                Some(failure) => Err(failure),
                // All of it came, and the key does not open it.
                None if matches!(error, CopyError::Source(_)) => {
                    Ok(One::Failed(NOT_AS_SENT.to_string()))
                }
                None => Ok(One::Failed(error.to_string())),
            },
        }
    }
}

/// A file to be sent, its place and its album.
struct ToSend {
    album: Option<String>,
    place: String,
    file: Listed,
}

/// A backup going on.
struct Sending<'a> {
    backup: &'a Backup,
    root: &'a Path,
    /// `None` for all of them.
    albums: &'a Albums,
    /// The folders of the others.
    left_out: Vec<String>,
    held: HashSet<String>,
    /// The list of the last backup.
    before: Option<List>,
    /// What tells the drive apart from the other copies of its library.
    copy: String,
    list: List,
    /// The files whose album keeps their checksum, that the store lacks.
    to_send: Vec<ToSend>,
    report: Report,
    failures_in_a_row: usize,
    cancel: &'a AtomicBool,
    on_event: &'a mut dyn FnMut(BackupEvent),
}

/// When a file was last changed, in nanoseconds since the Unix epoch.
fn modified_at(modified: SystemTime) -> i64 {
    match modified.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_nanos() as i64,
        Err(before) => -(before.duration().as_nanos() as i64),
    }
}

/// A database as it is between two changes, even while rangée works in it.
fn database_bytes(path: &Path) -> Result<Vec<u8>> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .and_then(|mut conn| conn.serialize("main").map(|data| data.to_vec()))
        .map_err(Error::db(path))
}

impl Sending<'_> {
    fn stopped(&mut self) -> bool {
        self.report.stopped = self.report.stopped || self.cancel.load(Ordering::Relaxed);
        self.report.stopped
    }

    fn failed(&mut self, place: &str, why: String) -> Result<()> {
        (self.on_event)(BackupEvent::Failed(place, &why));
        self.report.failed.push((place.to_string(), why));
        self.failures_in_a_row += 1;
        if self.failures_in_a_row == MOST_FAILURES {
            return Err(Error::Backup(format!(
                "{MOST_FAILURES} files in a row could not be read"
            )));
        }
        Ok(())
    }

    fn run(&mut self) -> Result<()> {
        self.root_files()?;
        for album in discover_albums(self.root)? {
            let folder = album.relative_path();
            if !self.wants(&folder) {
                self.left_out.push(folder);
                continue;
            }
            match self.folder(&folder) {
                // The other albums are worth sending all the same.
                Err(error @ (Error::Db { .. } | Error::SchemaVersion { .. })) => {
                    self.failed(&folder, error.to_string())?;
                }
                outcome => outcome?,
            }
        }
        if self.stopped() {
            return Ok(());
        }
        self.list_what_this_drive_lacks()?;
        let not_sent = self.list_what_was_sent()?;
        let list = self.list.write();
        let sha256 = to_hex(&Sha256::digest(&list));
        let day = Day::new(&self.list.library, &self.list.when);
        let key = day.key();
        let size = list.len() as u64;
        let sent = self.backup.send(
            &key,
            StorageClass::Standard,
            &mut list.as_slice(),
            size,
            &sha256,
            self.cancel,
            &mut |_| {},
        )?;
        match sent {
            One::Sent => {}
            One::Failed(why) => return Err(Error::Backup(format!("{key}: {why}"))),
            One::Stopped => {
                self.report.stopped = true;
                return Ok(());
            }
        }

        let mut to_send = std::mem::take(&mut self.to_send);
        // One album after the other, whatever the folders it has: stopped,
        // the first ones are whole.
        to_send.sort_by(|one, other| one.album.cmp(&other.album));
        (self.on_event)(BackupEvent::ToDo {
            files: to_send.len(),
            bytes: to_send.iter().map(|next| next.file.size).sum(),
        });
        let mut album = None;
        for next in &to_send {
            if self.stopped() {
                break;
            }
            if album != Some(&next.album) {
                album = Some(&next.album);
                (self.on_event)(BackupEvent::Album(next.album.as_deref()));
            }
            self.send_file(&next.place, &next.file)?;
        }
        let mut lacking: BTreeSet<String> = self
            .report
            .failed
            .iter()
            .map(|(place, _)| place.clone())
            .chain(not_sent)
            .collect();
        for (folder, files) in &self.list.folders {
            for file in files {
                if !self.held.contains(&self.backup.object_of(&file.sha256)) {
                    lacking.insert(place_of(folder, &file.name));
                }
            }
        }
        self.report.lacking = Some(lacking);
        let is_held = |file: &Listed| self.held.contains(&self.backup.object_of(&file.sha256));
        self.report.photos = self.list.photos(is_held);
        self.photos_of_others(&day)
    }

    /// Adds the photos the store holds of the other libraries.
    fn photos_of_others(&mut self, own: &Day) -> Result<()> {
        let days = self.backup.lists()?;
        for day in days
            .last()
            .map_or(Vec::new(), |last| as_of(&days, &last.when))
        {
            if day.library == own.library {
                continue;
            }
            match self.backup.list(&day) {
                Ok(list) => {
                    let is_held =
                        |file: &Listed| self.held.contains(&self.backup.object_of(&file.sha256));
                    self.report.photos.extend(list.photos(is_held));
                }
                // This library is backed up all the same.
                Err(Error::Backup(why)) => self.failed(&day.key(), why)?,
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// Whether the album of a folder, or of one in the trash of the drive,
    /// is to be sent.
    fn wants(&self, folder: &str) -> bool {
        let trash = format!("{RANGEE_DIR}/{TRASH_DIR}/");
        let folder = folder.strip_prefix(&trash).unwrap_or(folder);
        self.albums.wants(album_of(folder).as_deref())
    }

    /// Lists the photos the last backup told of that this drive neither holds
    /// nor deleted: another drive sent them, and they did not come here, or
    /// only some of them yet.
    fn list_what_this_drive_lacks(&mut self) -> Result<()> {
        let Some(before) = self.before.take() else {
            return Ok(());
        };
        let deleted: HashSet<(String, String)> = gone::read(self.root)?
            .into_iter()
            .map(|file| (file.place.to_lowercase(), file.sha256))
            .collect();
        // A photo that moved is told where it is now.
        let told: HashSet<String> = (self.list.folders.values().flatten())
            .map(|file| file.sha256.clone())
            .collect();
        for (folder, files) in &before.folders {
            if folder.is_empty() || folder.starts_with(RANGEE_DIR) || !self.wants(folder) {
                continue;
            }
            let folder_dir = self.root.join(folder);
            let is_there = has_folder_db(&folder_dir);
            let left = match is_there {
                true => FolderDb::open_read_only(&folder_dir).and_then(|db| db.gone()),
                false => Ok(Vec::new()),
            };
            let left: HashSet<(String, String)> = match left {
                Ok(left) => left
                    .into_iter()
                    .map(|file| (file.name.to_lowercase(), file.sha256))
                    .collect(),
                // Told already: all that was sent of this album stays.
                Err(Error::Db { .. } | Error::SchemaVersion { .. }) => HashSet::new(),
                Err(error) => return Err(error),
            };
            let here: HashSet<String> = (self.list.folders.get(folder).into_iter().flatten())
                .map(|file| file.name.to_lowercase())
                .collect();
            let is_held = |file: &Listed| self.held.contains(&self.backup.object_of(&file.sha256));
            let lacks = |file: &Listed| {
                let name = file.name.to_lowercase();
                let place = place_of(folder, &file.name).to_lowercase();
                !here.contains(&name)
                    && !told.contains(&file.sha256)
                    && !left.contains(&(name, file.sha256.clone()))
                    && !deleted.contains(&(place, file.sha256.clone()))
                    && is_held(file)
            };
            let lacking: HashSet<String> = files
                .iter()
                .filter(|file| lacks(file))
                .filter_map(|file| photo_of(&file.name))
                .collect();
            if lacking.is_empty() {
                continue;
            }
            let goes_along = |file: &&Listed| match photo_of(&file.name) {
                Some(_) => lacks(file),
                None => {
                    let (stem, extension) = split_extension(&file.name);
                    let of_a_photo = extension.is_some_and(|it| it.eq_ignore_ascii_case("xmp"));
                    let of_one_lacking = lacking.contains(&stem.to_lowercase());
                    // What this drive says of the album is told already.
                    is_held(file)
                        && !here.contains(&file.name.to_lowercase())
                        && if of_a_photo {
                            of_one_lacking
                        } else {
                            !is_there
                        }
                }
            };
            let kept: Vec<Listed> = files.iter().filter(goes_along).cloned().collect();
            let listed = self.list.folders.entry(folder.clone()).or_default();
            listed.extend(kept);
            if let Some(from) = before.from.get(folder) {
                let told = self.list.from.entry(folder.clone());
                told.or_insert_with(|| from.clone());
            }
        }
        self.before = Some(before);
        Ok(())
    }

    /// Lists, of the albums left out, what the store holds: as the last
    /// backup told it, then the photos moved there since. Tells the places of
    /// the files it does not hold.
    fn list_what_was_sent(&mut self) -> Result<Vec<String>> {
        for (folder, files) in self.before.iter().flat_map(|list| &list.folders) {
            // The root of the drive is always sent.
            if folder.is_empty() || self.wants(folder) {
                continue;
            }
            let held = |file: &&Listed| self.held.contains(&self.backup.object_of(&file.sha256));
            let files: Vec<Listed> = files.iter().filter(held).cloned().collect();
            self.list.folders.insert(folder.clone(), files);
        }
        for (folder, from) in self.before.iter().flat_map(|list| &list.from) {
            if !self.wants(folder) {
                self.list.from.insert(folder.clone(), from.clone());
            }
        }
        let mut told: HashSet<String> = (self.list.folders.values().flatten())
            .map(|file| file.sha256.clone())
            .collect();
        let mut not_sent = Vec::new();
        for folder in std::mem::take(&mut self.left_out) {
            for record in FolderDb::open_read_only(&self.root.join(&folder))?.files()? {
                if told.contains(&record.sha256) {
                    continue;
                }
                let files = self.list.folders.entry(folder.clone()).or_default();
                if self.held.contains(&self.backup.object_of(&record.sha256))
                    && files.iter().all(|file| file.name != record.name)
                {
                    told.insert(record.sha256.clone());
                    files.push(Listed {
                        name: record.name,
                        size: record.size,
                        modified: record.mtime * 1_000_000_000,
                        sha256: record.sha256,
                    });
                } else {
                    not_sent.push(place_of(&folder, &record.name));
                }
            }
        }
        self.list.folders.retain(|_, files| !files.is_empty());
        let List { folders, from, .. } = &mut self.list;
        from.retain(|folder, _| folders.contains_key(folder));
        Ok(not_sent)
    }

    /// Sends a file of the drive that is the content `file` tells; whether
    /// the store holds it now.
    fn send_file(&mut self, place: &str, file: &Listed) -> Result<bool> {
        let key = self.backup.object_of(&file.sha256);
        // The same content may be at several places.
        if self.held.contains(&key) {
            (self.on_event)(BackupEvent::Bytes(file.size));
            return Ok(true);
        }
        let outcome = match File::open(self.root.join(place)) {
            Ok(mut source) => self.backup.send(
                &key,
                self.backup.class,
                &mut source,
                file.size,
                &file.sha256,
                self.cancel,
                &mut |bytes| (self.on_event)(BackupEvent::Bytes(bytes)),
            )?,
            // Moved or thrown away since the backup began: the next one
            // finds it where it is. All of them are when the drive left.
            Err(error)
                if error.kind() == io::ErrorKind::NotFound
                    && self.root.join(RANGEE_DIR).is_dir() =>
            {
                self.failures_in_a_row = 0;
                One::Failed("it is no longer there".to_string())
            }
            Err(error) => One::Failed(CopyError::Source(error).to_string()),
        };
        match outcome {
            One::Sent => {
                self.sent(place, key);
                Ok(true)
            }
            One::Failed(why) => {
                self.failed(place, why)?;
                Ok(false)
            }
            One::Stopped => {
                self.report.stopped = true;
                Ok(false)
            }
        }
    }

    fn sent(&mut self, place: &str, key: String) {
        self.held.insert(key);
        self.report.files += 1;
        self.failures_in_a_row = 0;
        (self.on_event)(BackupEvent::Done(place));
    }

    /// What the root of the drive says of the whole library, and the albums
    /// in its trash.
    fn root_files(&mut self) -> Result<()> {
        let rangee_dir = self.root.join(RANGEE_DIR);
        for (name, is_dir) in entries(&rangee_dir)? {
            if NOT_BACKED_UP.contains(&name.as_str()) || is_journal(&name) {
                continue;
            }
            let place = format!("{RANGEE_DIR}/{name}");
            match (name.as_str(), is_dir) {
                (TRASH_DIR, true) => self.trashed_albums(&place)?,
                (_, true) => self.tree("", &place, &BTreeSet::new())?,
                (_, false) => self.loose_file("", &place)?,
            }
        }
        Ok(())
    }

    /// The albums in the trash of the drive, wherever their days are.
    fn trashed_albums(&mut self, place: &str) -> Result<()> {
        let dir = self.root.join(place);
        let is_album = has_folder_db(&dir);
        if is_album && self.wants(place) {
            self.folder(place)?;
        }
        for (name, is_dir) in entries(&dir)? {
            if is_dir && !name.starts_with('.') && !(is_album && name == RAW_DIR) {
                self.trashed_albums(&format!("{place}/{name}"))?;
            }
        }
        Ok(())
    }

    /// A folder of photos: its files, those in its trash, and what rangée
    /// keeps of them.
    fn folder(&mut self, folder: &str) -> Result<()> {
        if self.stopped() {
            return Ok(());
        }
        let folder_dir = self.root.join(folder);
        let db = FolderDb::open_read_only(&folder_dir)?;
        let from = SentFrom {
            copy: self.copy.clone(),
            said: db.last_said()?.unwrap_or_default(),
        };
        self.list.from.insert(folder.to_string(), from);
        let mut recorded = BTreeSet::new();
        let trash = format!("{RANGEE_DIR}/{TRASH_DIR}/");
        let there = db
            .files()?
            .into_iter()
            .map(|record| (record.name.clone(), record));
        let thrown = db
            .trashed()?
            .into_iter()
            .map(|file| (format!("{trash}{}", file.record.name), file.record));
        for (name, record) in there.chain(thrown) {
            let path = folder_dir.join(&name);
            let modified = match fs::metadata(&path).and_then(|metadata| metadata.modified()) {
                // Changed since its album took it in: it is told apart
                // below, by what it holds now.
                Ok(_) if file_stamp(&path)? != (record.size as i64, record.mtime) => continue,
                Ok(modified) => modified_at(modified),
                // Lost from the drive: the store may hold it.
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    record.mtime * 1_000_000_000
                }
                Err(error) => return Err(Error::io(&path)(error)),
            };
            let file = Listed {
                name: name.clone(),
                size: record.size,
                modified,
                sha256: record.sha256,
            };
            recorded.insert(name);
            if !self.held.contains(&self.backup.object_of(&file.sha256)) {
                self.to_send.push(ToSend {
                    album: album_of(folder),
                    place: place_of(folder, &file.name),
                    file: file.clone(),
                });
            }
            self.keep(folder, file);
        }
        drop(db);
        for listed in listed_files(&folder_dir)? {
            let (path, name) = (listed.path, listed.name);
            match name {
                Some(name) if recorded.contains(&name) => {}
                Some(name) => self.loose_file(folder, &name)?,
                None => {
                    let error = Error::NonUnicodeName(path.clone());
                    self.failed(&path.to_string_lossy(), error.to_string())?;
                }
            }
        }
        // The pictures other software made of the photos.
        for exports in EXPORT_DIRS {
            if folder_dir.join(exports).is_dir() {
                self.tree(folder, exports, &recorded)?;
            }
        }
        self.tree(folder, RANGEE_DIR, &recorded)
    }

    /// Every file under `inside`, a place in `folder`, but those `recorded`.
    fn tree(&mut self, folder: &str, inside: &str, recorded: &BTreeSet<String>) -> Result<()> {
        for (name, is_dir) in entries(&self.root.join(folder).join(inside))? {
            let place = format!("{inside}/{name}");
            if is_dir && name != INCOMING {
                self.tree(folder, &place, recorded)?;
            } else if !is_dir && !is_journal(&name) && !recorded.contains(&place) {
                self.loose_file(folder, &place)?;
            }
        }
        Ok(())
    }

    fn keep(&mut self, folder: &str, file: Listed) {
        let files = self.list.folders.entry(folder.to_string()).or_default();
        files.push(file);
    }

    /// A file no album keeps the checksum of: read, and sent at once.
    fn loose_file(&mut self, folder: &str, name: &str) -> Result<()> {
        if self.stopped() {
            return Ok(());
        }
        let path = self.root.join(folder).join(name);
        let place = place_of(folder, name);
        let metadata = fs::metadata(&path).map_err(Error::io(&path))?;
        let modified = modified_at(metadata.modified().map_err(Error::io(&path))?);
        let known = self.before.as_ref().and_then(|list| {
            list.folders.get(folder)?.iter().find(|file| {
                (file.name.as_str(), file.size, file.modified) == (name, metadata.len(), modified)
            })
        });
        if let Some(known) = known
            && self.held.contains(&self.backup.object_of(&known.sha256))
        {
            let known = known.clone();
            self.keep(folder, known);
            return Ok(());
        }
        let mut file = Listed {
            name: name.to_string(),
            size: metadata.len(),
            modified,
            sha256: String::new(),
        };
        if !name.ends_with(".db") {
            match hash_file(&path) {
                Ok(sha256) => file.sha256 = sha256,
                Err(error) => return self.failed(&place, CopyError::Source(error).to_string()),
            }
            if self.send_file(&place, &file)? {
                self.keep(folder, file);
            }
            return Ok(());
        }
        let bytes = match database_bytes(&path) {
            Ok(bytes) => bytes,
            Err(error) => return self.failed(&place, error.to_string()),
        };
        file.sha256 = to_hex(&Sha256::digest(&bytes));
        file.size = bytes.len() as u64;
        let key = self.backup.object_of(&file.sha256);
        if !self.held.contains(&key) {
            let sent = self.backup.send(
                &key,
                // It is replaced at each change: what is kept for less is
                // paid for months.
                StorageClass::Standard,
                &mut bytes.as_slice(),
                file.size,
                &file.sha256,
                self.cancel,
                &mut |_| {},
            )?;
            match sent {
                One::Sent => {}
                One::Failed(why) => return self.failed(&place, why),
                One::Stopped => {
                    self.report.stopped = true;
                    return Ok(());
                }
            }
            self.sent(&place, key);
        }
        self.keep(folder, file);
        Ok(())
    }
}

/// What SQLite writes beside a database while it changes it.
fn is_journal(name: &str) -> bool {
    ["-journal", "-wal", "-shm"]
        .iter()
        .any(|end| name.ends_with(end))
}

/// The files and folders in `dir`, by name, and whether each is a folder.
fn entries(dir: &Path) -> Result<Vec<(String, bool)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).map_err(Error::io(dir))? {
        let entry = entry.map_err(Error::io(dir))?;
        let path = entry.path();
        let kind = entry.file_type().map_err(Error::io(&path))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| Error::NonUnicodeName(path))?;
        if kind.is_dir() || kind.is_file() {
            found.push((name, kind.is_dir()));
        }
    }
    found.sort();
    Ok(found)
}

/// A small object, `None` when there is none of that key.
fn whole(store: &dyn Store, key: &str) -> Result<Option<Vec<u8>>> {
    let Some(mut reading) = store.read(key)? else {
        return Ok(None);
    };
    let mut bytes = Vec::new();
    if let Err(error) = reading.read_to_end(&mut bytes) {
        return Err(reading
            .failure()
            .unwrap_or(Error::Backup(error.to_string())));
    }
    Ok(Some(bytes))
}

/// The key of a backup, as only this passphrase opens it.
fn locked(identity: &age::pq::Identity, passphrase: &str) -> Result<Vec<u8>> {
    let mut lock = age::scrypt::Recipient::new(SecretString::from(passphrase.to_string()));
    lock.set_work_factor(PASSPHRASE_WORK);
    let text = format!("{}\n", identity.to_string().expose_secret());
    age::encrypt(&lock, text.as_bytes()).map_err(|error| Error::Backup(error.to_string()))
}

/// The words a passphrase is made of: the English list of BIP 39, short and
/// told apart by their first four letters.
const WORDS: &str = include_str!("../words/passphrase.txt");
/// Each word is one among 2048: together, more than can be tried.
const WORDS_IN_A_PASSPHRASE: usize = 6;

/// A passphrase of a few words drawn at random, to be written on paper.
pub fn random_passphrase() -> Result<String> {
    let words: Vec<&str> = WORDS.lines().collect();
    let mut drawn = [0; 2 * WORDS_IN_A_PASSPHRASE];
    getrandom::fill(&mut drawn).map_err(|error| Error::Backup(error.to_string()))?;
    let words: Vec<&str> = drawn
        .chunks(2)
        // The number of words divides that of the draws: all are as likely.
        .map(|two| words[usize::from(u16::from_le_bytes([two[0], two[1]])) % words.len()])
        .collect();
    Ok(words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_reads_back_as_it_was_written() {
        let file = Listed {
            name: "raw/DSCF0001.RAF".to_string(),
            size: 7,
            modified: -1_500_000_000,
            sha256: "ab".to_string(),
        };
        let from = SentFrom {
            copy: "two".to_string(),
            said: "2026-12-26T20:00:00Z".to_string(),
        };
        let list = List {
            library: "one".to_string(),
            when: "2026-12-27T20:00:00Z".to_string(),
            drive: Some("Photos".to_string()),
            folders: BTreeMap::from([("2026/2026-08 Été".to_string(), vec![file])]),
            from: BTreeMap::from([("2026/2026-08 Été".to_string(), from)]),
        };
        assert_eq!(List::parse(&list.write()), Some(list));
        assert_eq!(List::parse(b"{\"version\":2}"), None);
    }

    #[test]
    fn no_place_leads_out_of_the_drive() {
        assert!(stays_inside("2026/2026-08 Shoot/raw/a.RAF"));
        assert!(stays_inside(".rangee/KEYWORDS"));
        for place in ["../a", "2026/../../a", "/etc/a"] {
            assert!(!stays_inside(place), "{place}");
        }
    }
}
