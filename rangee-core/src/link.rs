//! Albums shared by a link: a page and copies of photos, in a container of an
//! S3 storage kept for that or on the web space of the user, which anyone who
//! has the link can open.
//!
//! Each album has a folder of its own there, whose name cannot be guessed.
//! Its photos are named after what they hold, so that an album sent again
//! only sends what changed. The drive keeps the list of its albums in a small
//! file at its root, and each photo keeps the links it was shared by.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::folder_db::{FileRecord, FolderDb, RANGEE_DIR, listed_exports, write_atomically};
use crate::hash::to_hex;
use crate::image_copy::{TwoSizes, two_sizes_of};
use crate::library_db::Library;
use crate::link_page::{OnPage, Said, page};
use crate::marks::{Codes, Marks};
use crate::publish::{Files, NotPublished, Published, files_to_send};
use crate::rights::{Licence, Rights};
use crate::s3::{Bucket, Object};
use crate::web_space::{PART, Refusal};
use crate::written::plain;
use crate::{Error, Result, now_utc};

/// The name the photos keep of this way of sharing.
pub const NAME: &str = "link";
const FILE_NAME: &str = "LINKS";
const PAGE: &str = "index.html";
/// The names of the photos never change what they hold.
const FOR_GOOD: &str = "public, max-age=31536000, immutable";
/// The page does: a browser asks whether it did.
const ASK_AGAIN: &str = "no-cache";

/// The letters drawn for a link, without those taken for one another.
const LETTERS: &[u8] = b"23456789abcdefghjkmnpqrstuvwxyz";
/// How many: a website would be asked for thousands of years before one is
/// found.
const DRAWN: usize = 10;
/// How many photos are made ready to tell what all of them weigh.
const WEIGHED: usize = 4;
/// The most letters of the title a link takes.
const TITLED: usize = 40;

/// A place shared albums can be put in. A key is the name of the folder of an
/// album, a `/`, and the name of a file.
pub trait Host {
    /// The address that shows a file to anyone.
    fn address_of(&self, key: &str) -> String;
    /// The names of the files of a folder; none when it is not there.
    fn names_in(&self, folder: &str) -> Result<Vec<String>>;
    /// Puts a file there for all to read, of this kind and to be kept by
    /// browsers so, where that can be told.
    fn put(&self, key: &str, body: &[u8], kind: &str, kept: &str) -> Result<()>;
    /// Deletes a file; one that is not there is no error.
    fn delete(&self, key: &str) -> Result<()>;
    /// Whether anyone can read a file.
    fn is_open(&self, key: &str) -> Result<bool>;

    /// Takes away a folder left empty, where folders are more than names.
    fn drop_folder(&self, _folder: &str) -> Result<()> {
        Ok(())
    }

    /// Sees to it that a folder is not listed for those without its link.
    fn keep_unlisted(&self, _folder: &str) -> Result<()> {
        Ok(())
    }
}

impl Host for Bucket {
    fn address_of(&self, key: &str) -> String {
        Bucket::address_of(self, key)
    }

    fn names_in(&self, folder: &str) -> Result<Vec<String>> {
        let folder = format!("{folder}/");
        let objects = self.list(&folder)?;
        let named = |object: Object| Some(object.key.strip_prefix(&folder)?.to_string());
        Ok(objects.into_iter().filter_map(named).collect())
    }

    fn put(&self, key: &str, body: &[u8], kind: &str, kept: &str) -> Result<()> {
        self.put_open(key, body, kind, kept)
    }

    fn delete(&self, key: &str) -> Result<()> {
        Bucket::delete(self, key)
    }

    fn is_open(&self, key: &str) -> Result<bool> {
        Bucket::is_open(self, key)
    }
}

/// An album shared by a link, as the drive remembers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedAlbum {
    /// The name of its folder.
    pub id: String,
    pub link: String,
    pub title: String,
    pub text: String,
    /// The album of the library it shows whole; `None` for photos chosen
    /// one by one.
    pub whole: Option<String>,
    pub rights: Option<Rights>,
    /// How the marks were set, as the settings write it.
    pub marks: String,
    /// The most pixels of the longer side of the copies.
    pub largest: Option<u32>,
    pub download: bool,
    /// What the page says of each photo: when it was taken, its title and
    /// caption, and where. The files themselves say nothing.
    pub dates: bool,
    pub texts: bool,
    pub places: bool,
    /// The language places are named in.
    pub language: String,
    /// When it was first shared, and when that last changed.
    pub made: String,
    pub changed: String,
    pub photos: usize,
    /// Whether all of it is there: not when the line failed on the way.
    pub complete: bool,
    /// Whether it was taken away. It stays listed, for the other drives to
    /// know.
    pub stopped: bool,
}

/// A photo to share: its folder, by its place on the drive, and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    pub folder: String,
    pub stem: String,
}

/// What became of an album to share.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Photos sent, and photos that were there already.
    pub sent: usize,
    pub kept: usize,
    pub left_out: Vec<NotPublished>,
    /// Whether it was stopped before the end: what was sent is taken away.
    pub stopped: bool,
}

fn refused(reason: impl Into<String>) -> Error {
    Error::Publishing(reason.into())
}

/// The name of the folder of an album: its title as an address takes it, and
/// letters drawn at random, for the link not to be guessed.
fn folder_name(title: &str) -> Result<String> {
    let mut name = String::new();
    for letter in plain(title).chars() {
        if name.len() == TITLED {
            break;
        }
        if letter.is_ascii_alphanumeric() {
            name.push(letter);
        } else if !name.is_empty() && !name.ends_with('-') {
            name.push('-');
        }
    }
    if !name.is_empty() && !name.ends_with('-') {
        name.push('-');
    }
    let mut bytes = [0; DRAWN];
    getrandom::fill(&mut bytes).map_err(|error| refused(error.to_string()))?;
    name.extend(bytes.map(|byte| LETTERS[usize::from(byte) % LETTERS.len()] as char));
    Ok(name)
}

/// Whether a file of the folder of an album is one rangée puts there: no
/// other is ever deleted.
fn is_ours(name: &str) -> bool {
    let name = name.strip_suffix(PART).unwrap_or(name);
    let photo = |name: &str| {
        let name = name.strip_suffix(".jpg")?;
        let sum = name.strip_suffix("-small").unwrap_or(name);
        Some(sum.len() == 32 && sum.bytes().all(|byte| byte.is_ascii_hexdigit()))
    };
    name == PAGE || photo(name) == Some(true)
}

impl SharedAlbum {
    /// An album to be shared there.
    pub fn new(host: &dyn Host, title: &str) -> Result<SharedAlbum> {
        let id = folder_name(title)?;
        let now = now_utc();
        Ok(SharedAlbum {
            link: host.address_of(&format!("{id}/{PAGE}")),
            id,
            title: title.to_string(),
            text: String::new(),
            whole: None,
            rights: None,
            marks: String::new(),
            largest: None,
            download: false,
            dates: true,
            texts: true,
            places: true,
            language: "en".to_string(),
            made: now.clone(),
            changed: now,
            photos: 0,
            complete: false,
            stopped: false,
        })
    }

    /// Whether this is where it was shared.
    pub fn is_at(&self, host: &dyn Host) -> bool {
        host.address_of(&self.key(PAGE)) == self.link
    }

    fn key(&self, name: &str) -> String {
        format!("{}/{name}", self.id)
    }

    /// Nothing is sent nor deleted anywhere but in the folder of the album,
    /// where it was first shared.
    fn check_place(&self, host: &dyn Host) -> Result<()> {
        let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
        let named = self.id.len() >= DRAWN && self.id.bytes().all(plain);
        if !named || !self.is_at(host) {
            return Err(refused(format!(
                "{} is not in the place the settings give",
                self.link
            )));
        }
        Ok(())
    }

    fn written(&self) -> Value {
        json!({
            "id": self.id,
            "link": self.link,
            "title": self.title,
            "text": self.text,
            "whole": self.whole,
            "licence": self.rights.as_ref().map(|rights| rights.licence.code()),
            "author": self.rights.as_ref().map(|rights| &rights.author),
            "marks": self.marks,
            "largest": self.largest,
            "download": self.download,
            "dates": self.dates,
            "texts": self.texts,
            "places": self.places,
            "language": self.language,
            "made": self.made,
            "changed": self.changed,
            "photos": self.photos,
            "complete": self.complete,
            "stopped": self.stopped,
        })
    }

    fn of(written: &Value) -> Option<SharedAlbum> {
        let text = |name: &str| written[name].as_str().map(str::to_string);
        let rights = match text("licence") {
            Some(code) => Some(Rights {
                licence: Licence::parse(&code)?,
                author: text("author")?,
            }),
            None => None,
        };
        Some(SharedAlbum {
            id: text("id")?,
            link: text("link")?,
            title: text("title")?,
            text: text("text")?,
            whole: text("whole"),
            rights,
            marks: text("marks")?,
            largest: written["largest"]
                .as_u64()
                .and_then(|side| u32::try_from(side).ok()),
            download: written["download"].as_bool()?,
            dates: written["dates"].as_bool()?,
            texts: written["texts"].as_bool()?,
            places: written["places"].as_bool()?,
            language: text("language")?,
            made: text("made")?,
            changed: text("changed")?,
            photos: usize::try_from(written["photos"].as_u64()?).ok()?,
            complete: written["complete"].as_bool()?,
            stopped: written["stopped"].as_bool()?,
        })
    }
}

fn file(root: &Path) -> PathBuf {
    root.join(RANGEE_DIR).join(FILE_NAME)
}

/// The albums shared from a drive, the latest first, with those that are
/// shared no longer.
pub fn read(root: &Path) -> Result<Vec<SharedAlbum>> {
    let path = file(root);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::io(&path)(error)),
    };
    let mut albums = text
        .lines()
        .map(|line| {
            serde_json::from_str(line)
                .ok()
                .and_then(|written| SharedAlbum::of(&written))
                .ok_or_else(|| Error::BadValue {
                    path: path.clone(),
                    value: line.to_string(),
                })
        })
        .collect::<Result<Vec<_>>>()?;
    albums.sort_by(|a, b| b.made.cmp(&a.made).then_with(|| a.id.cmp(&b.id)));
    Ok(albums)
}

fn write(root: &Path, albums: &[SharedAlbum]) -> Result<()> {
    let lines: String = albums
        .iter()
        .map(|album| format!("{}\n", album.written()))
        .collect();
    write_atomically(&file(root), &lines)
}

/// Whether what a photo was shared as is still there to be seen: the photo
/// keeps the link of an album that was taken away.
pub fn still_shown(place: &Published, albums: &[SharedAlbum]) -> bool {
    let shown = |album: &SharedAlbum| album.link == place.link && album.complete && !album.stopped;
    place.service != NAME || albums.iter().any(shown)
}

/// Follows an album of the library that was given another name.
pub(crate) fn follow_rename(root: &Path, from: &str, to: &str) -> Result<()> {
    let mut albums = read(root)?;
    let mut renamed = false;
    for album in &mut albums {
        if album.whole.as_deref() == Some(from) {
            album.whole = Some(to.to_string());
            renamed = true;
        }
    }
    if renamed {
        write(root, &albums)?;
    }
    Ok(())
}

/// Remembers an album in place of what was known of it.
fn remember(root: &Path, album: &SharedAlbum) -> Result<()> {
    let mut albums = read(root)?;
    albums.retain(|known| known.id != album.id);
    albums.push(album.clone());
    write(root, &albums)
}

/// Has two drives know the same albums. One that was stopped stays so; else
/// what changed last is right.
pub(crate) fn merge(here: &Path, there: &Path) -> Result<()> {
    let (mine, theirs) = (read(here)?, read(there)?);
    let mut both: BTreeMap<String, SharedAlbum> = BTreeMap::new();
    for album in mine.iter().chain(&theirs) {
        let newer = both
            .get(&album.id)
            .is_none_or(|known| (album.stopped, &album.changed) > (known.stopped, &known.changed));
        if newer {
            both.insert(album.id.clone(), album.clone());
        }
    }
    let both: Vec<SharedAlbum> = both.into_values().collect();
    for (root, known) in [(here, mine), (there, theirs)] {
        if both.len() != known.len() || both.iter().any(|album| !known.contains(album)) {
            write(root, &both)?;
        }
    }
    Ok(())
}

/// The files of a photo to send, by their names, and how the page shows it.
fn named(copy: TwoSizes, rights: Option<&Rights>, said: Said) -> ([(String, Vec<u8>); 2], OnPage) {
    let signed = |jpeg: Vec<u8>| {
        rights
            .and_then(|rights| rights.written_in(&jpeg))
            .unwrap_or(jpeg)
    };
    let (large, small) = (signed(copy.large), signed(copy.small));
    // Half of the checksum is enough to tell them apart, and says nothing.
    let base = to_hex(&Sha256::digest(&large)[..16]);
    let shown = OnPage {
        name: format!("{base}.jpg"),
        small: format!("{base}-small.jpg"),
        size: copy.size,
        small_size: copy.small_size,
        said,
    };
    (
        [(shown.name.clone(), large), (shown.small.clone(), small)],
        shown,
    )
}

/// Makes the copies of the photos and sends those the storage lacks.
struct Sending<'a> {
    root: &'a Path,
    library: Library,
    host: &'a dyn Host,
    album: &'a SharedAlbum,
    marks: Option<&'a Marks>,
    codes: Option<Codes>,
    /// What the folder of the album held before.
    held: &'a BTreeSet<String>,
    sent: Vec<String>,
    shown: Vec<OnPage>,
    /// The photos that went, with the codes they bear.
    went: Vec<(Chosen, Option<String>)>,
    report: Report,
}

impl Sending<'_> {
    /// What the page says of a photo, by what is asked for.
    fn said(&self, chosen: &Chosen, folder: &FolderDb, file: &FileRecord) -> Result<Said> {
        let mut said = Said::default();
        if self.album.dates && file.dated {
            said.taken = file.taken_at.clone();
        }
        if self.album.texts {
            let texts = folder.annotations_of(&chosen.stem)?;
            (said.title, said.caption) = (texts.title, texts.caption);
        }
        if let (true, Some(position)) = (self.album.places, file.position) {
            let library = &self.library;
            let name = library.place_of(&chosen.folder, &chosen.stem, &self.album.language)?;
            let name = name.filter(|name| !name.is_unknown());
            said.place = Some((position, name.map(|name| name.label()).unwrap_or_default()));
        }
        Ok(said)
    }

    /// Sends a photo; the inner `Err` says why it is left out.
    fn photo(&mut self, chosen: &Chosen) -> Result<std::result::Result<(), String>> {
        let dir = self.root.join(&chosen.folder);
        let folder = FolderDb::open_read_only(&dir)?;
        let photos = folder.files_by_photo()?;
        let Some(photo) = photos.iter().find(|files| files[0].stem == chosen.stem) else {
            return Ok(Err("it is no longer in its album".to_string()));
        };
        if photo[0].marked {
            return Ok(Err("it is marked for the trash".to_string()));
        }
        let files = files_to_send(&dir, photo, &listed_exports(&dir)?, Files::BestOnly)?;
        // A photo keeps its code in an album: the same copy is there already.
        let before = folder
            .published()?
            .into_iter()
            .find(|(stem, one)| *stem == chosen.stem && one.link == self.album.link)
            .and_then(|(_, one)| one.code);
        let code = match (&mut self.codes, before) {
            (None, _) => None,
            (Some(_), Some(code)) => Some(code),
            (Some(codes), None) => Some(codes.another()?),
        };
        let marked = self.marks.map(|marks| (marks, code.as_deref()));
        let copy = match files.first() {
            Some(file) => match two_sizes_of(&file.path, self.album.largest, marked) {
                Err(Error::Picture { reason, .. }) => return Ok(Err(reason)),
                copy => copy?,
            },
            None => None,
        };
        let Some(copy) = copy else {
            return Ok(Err("it holds no picture".to_string()));
        };
        let said = self.said(chosen, &folder, &photo[0])?;
        let (files, shown) = named(copy, self.album.rights.as_ref(), said);
        let mut new = false;
        for (name, body) in files {
            let key = self.album.key(&name);
            if !self.held.contains(&key) && !self.sent.contains(&key) {
                // Named first: one whose answer is lost may be there.
                self.sent.push(key.clone());
                self.host.put(&key, &body, "image/jpeg", FOR_GOOD)?;
                new = true;
            }
        }
        match new {
            true => self.report.sent += 1,
            false => self.report.kept += 1,
        }
        self.shown.push(shown);
        self.went.push((chosen.clone(), code));
        Ok(Ok(()))
    }

    /// Has the photos that went keep the link.
    fn record(&self) -> Result<()> {
        let at = now_utc();
        let mut by_folder: BTreeMap<&str, Vec<(&str, &Option<String>)>> = BTreeMap::new();
        for (chosen, code) in &self.went {
            let photos = by_folder.entry(&chosen.folder).or_default();
            photos.push((&chosen.stem, code));
        }
        for (place, photos) in by_folder {
            let folder = FolderDb::open_or_create(&self.root.join(place))?;
            for (stem, code) in photos {
                folder.set_published(
                    stem,
                    &Published {
                        service: NAME.to_string(),
                        at: at.clone(),
                        link: self.album.link.clone(),
                        code: code.clone(),
                    },
                )?;
            }
            folder.write_manifest_and_state()?;
        }
        Ok(())
    }
}

/// About how many bytes the copies of these photos take, from a few of them.
pub fn weight(root: &Path, photos: &[Chosen], largest: Option<u32>) -> Result<u64> {
    let (mut weighed, mut bytes) = (0, 0);
    let step = photos.len().div_ceil(WEIGHED).max(1);
    for chosen in photos.iter().step_by(step) {
        let dir = root.join(&chosen.folder);
        let files = FolderDb::open_read_only(&dir)?.files_by_photo()?;
        let Some(photo) = files.iter().find(|files| files[0].stem == chosen.stem) else {
            continue;
        };
        let files = files_to_send(&dir, photo, &listed_exports(&dir)?, Files::BestOnly)?;
        let Some(file) = files.first() else { continue };
        if let Some(copy) = two_sizes_of(&file.path, largest, None)? {
            weighed += 1;
            bytes += copy.large.len() as u64 + copy.small.len() as u64;
        }
    }
    Ok((bytes * photos.len() as u64)
        .checked_div(weighed)
        .unwrap_or(0))
}

/// Puts a small file in a container, looks at it as anyone does, and takes it
/// away: tells whether albums can be shared from there.
pub fn check(bucket: &Bucket) -> Result<()> {
    let key = format!("{}/{PAGE}", folder_name("rangee")?);
    bucket.put_open(&key, b"rangee", "text/plain", ASK_AGAIN)?;
    let open = bucket.is_open(&key);
    bucket.delete(&key)?;
    match open? {
        true => Ok(()),
        false => Err(Error::WebSpace(Refusal::Closed)),
    }
}

/// The files rangée put in the folder of an album.
fn held(host: &dyn Host, album: &SharedAlbum) -> Result<BTreeSet<String>> {
    let names = host.names_in(&album.id)?;
    let ours = names.iter().filter(|name| is_ours(name));
    Ok(ours.map(|name| album.key(name)).collect())
}

/// Shares an album, or brings one already shared up to date: the photos are
/// those given, in that order, and no other stays there. The page comes
/// last: the link never shows half an album. `on_photo` is told, after each
/// photo, how many were dealt with. When the line fails, the album is
/// remembered as incomplete, and sharing it again goes on.
pub fn share(
    root: &Path,
    host: &dyn Host,
    album: &SharedAlbum,
    photos: &[Chosen],
    marks: Option<&Marks>,
    cancel: &AtomicBool,
    on_photo: &mut dyn FnMut(usize),
) -> Result<Report> {
    album.check_place(host)?;
    let known = read(root)?.into_iter().find(|known| known.id == album.id);
    if known.as_ref().is_some_and(|known| known.stopped) {
        return Err(refused("this album is shared no longer"));
    }
    let complete = known.as_ref().is_some_and(|known| known.complete);
    // A folder of that name could be anything on the website.
    if known.is_none() && !host.names_in(&album.id)?.is_empty() {
        return Err(refused(format!("something is at {} already", album.link)));
    }
    let before = held(host, album)?;
    // Known before anything goes: what is there can always be taken away.
    if !complete {
        remember(root, album)?;
    }

    let mut sending = Sending {
        root,
        library: Library::open_to_look(root)?,
        host,
        album,
        marks,
        codes: match marks {
            Some(marks) if marks.coded() => Some(Codes::of(root)?),
            _ => None,
        },
        held: &before,
        sent: Vec::new(),
        shown: Vec::new(),
        went: Vec::new(),
        report: Report::default(),
    };
    let outcome = (|| {
        for (at, chosen) in photos.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            if let Err(reason) = sending.photo(chosen)? {
                sending.report.left_out.push(NotPublished {
                    name: chosen.stem.clone(),
                    reason,
                });
            }
            on_photo(at + 1);
        }
        Ok(())
    })();
    if let Err(error) = outcome {
        // What went keeps its code: it is not sent a second time.
        sending.record()?;
        return Err(error);
    }
    if cancel.load(Ordering::Relaxed) || sending.shown.is_empty() {
        for key in &sending.sent {
            host.delete(key)?;
        }
        if !complete {
            stop(root, host, album)?;
        }
        if !cancel.load(Ordering::Relaxed) {
            return Err(refused("no photo to share"));
        }
        sending.report.stopped = true;
        return Ok(sending.report);
    }

    sending.record()?;
    let page_key = album.key(PAGE);
    let html = page(album, &sending.shown);
    host.put(
        &page_key,
        html.as_bytes(),
        "text/html; charset=utf-8",
        ASK_AGAIN,
    )?;
    if !host.is_open(&page_key)? {
        return Err(Error::WebSpace(Refusal::Closed));
    }
    host.keep_unlisted(&album.id)?;
    let wanted: BTreeSet<String> = sending
        .shown
        .iter()
        .flat_map(|photo| [album.key(&photo.name), album.key(&photo.small)])
        .chain([page_key])
        .collect();
    for key in before.difference(&wanted) {
        host.delete(key)?;
    }
    remember(
        root,
        &SharedAlbum {
            made: known.map_or_else(|| album.made.clone(), |known| known.made),
            changed: now_utc(),
            photos: sending.shown.len(),
            complete: true,
            ..album.clone()
        },
    )?;
    Ok(sending.report)
}

/// Takes an album away: its page first, then its photos. The photos of the
/// drive keep the link, which tells where a copy found later comes from.
pub fn stop(root: &Path, host: &dyn Host, album: &SharedAlbum) -> Result<()> {
    album.check_place(host)?;
    host.delete(&album.key(PAGE))?;
    for key in held(host, album)? {
        host.delete(&key)?;
    }
    if let Some(left) = held(host, album)?.first() {
        return Err(refused(format!("{left} is still there")));
    }
    host.drop_folder(&album.id)?;
    remember(
        root,
        &SharedAlbum {
            changed: now_utc(),
            stopped: true,
            ..album.clone()
        },
    )
}
