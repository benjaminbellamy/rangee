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
use std::sync::{Mutex, PoisonError};

use chrono::{NaiveDateTime, TimeDelta};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::backup::{FILES, LISTS};
use crate::folder_db::{FileRecord, FolderDb, RANGEE_DIR, listed_exports, write_atomically};
use crate::hash::to_hex;
use crate::identity::Identity;
use crate::image_copy::{TwoSizes, two_sizes_of};
use crate::library_db::Library;
use crate::link_change::settle;
pub use crate::link_map::{Map, MapOnPage, Town, towns_of, towns_on};
use crate::link_page::page;
pub use crate::link_page::{OnPage, Said};
use crate::marks::{Borne, Codes, Marks};
use crate::publish::{Files, NotPublished, Published, files_to_send};
use crate::rights::{Licence, Rights, author_of};
use crate::s3::{Bucket, Object};
use crate::search::plain;
use crate::towns;
use crate::web_space::{PART, Refusal};
use crate::{Error, Result, TIMESTAMP_FORMAT, now_utc};

/// The name the photos keep of this way of sharing.
pub const NAME: &str = "link";
/// The quality of the copies, from 1 to 100, unless another one is chosen.
pub const QUALITY: u8 = 88;
const FILE_NAME: &str = "LINKS";
pub(crate) const PAGE: &str = "index.html";
pub(crate) const HTML: &str = "text/html; charset=utf-8";
/// The names of the photos never change what they hold.
const FOR_GOOD: &str = "public, max-age=31536000, immutable";
/// The page does: a browser asks whether it did.
pub(crate) const ASK_AGAIN: &str = "no-cache";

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
    /// Has these files of a folder be in another one, which is not there
    /// yet. They may stay in the first one too.
    fn bring(&self, from: &str, to: &str, names: &[String]) -> Result<()>;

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

    fn bring(&self, from: &str, to: &str, names: &[String]) -> Result<()> {
        for name in names {
            self.copy_open(&format!("{from}/{name}"), &format!("{to}/{name}"))?;
        }
        match Bucket::is_open(self, &format!("{to}/{PAGE}"))? {
            true => Ok(()),
            false => Err(Error::WebSpace(Refusal::Closed)),
        }
    }
}

/// An address an album had before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Former {
    pub id: String,
    pub link: String,
    /// Whether it leads to the album; else it shows nothing.
    pub leads: bool,
    /// Whether what is there is as it should be: not when the line failed.
    pub settled: bool,
}

/// An album shared by a link, as the drive remembers it.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(test, derive(Default))]
pub struct SharedAlbum {
    /// What tells it from the others, whatever its address becomes.
    pub uid: String,
    /// The name of its folder.
    pub id: String,
    pub link: String,
    /// Whether its address ends with letters drawn at random.
    pub letters: bool,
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
    /// The quality of their JPEG, from 1 to 100.
    pub quality: u8,
    pub download: bool,
    /// What the page says of each photo: when it was taken, its title and
    /// caption, and where. The files themselves say nothing.
    pub dates: bool,
    pub texts: bool,
    pub places: bool,
    pub map: Option<MapOnPage>,
    /// The language places are named in.
    pub language: String,
    /// When it was first shared, and when that last changed.
    pub made: String,
    pub changed: String,
    pub photos: usize,
    /// What the page shows, to write it again without the drive.
    pub on_page: Vec<OnPage>,
    /// The photos taken out of the page, by what `OnPage::of` tells.
    pub taken_out: Vec<String>,
    pub former: Vec<Former>,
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

/// What is added to the photos of an album.
#[derive(Debug, Clone, Copy, Default)]
pub struct With<'a> {
    /// Drawn on each of them.
    pub marks: Option<&'a Marks>,
    pub map: Option<&'a Map>,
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

pub(crate) fn refused(reason: impl Into<String>) -> Error {
    Error::Publishing(reason.into())
}

/// The name of the folder of an album: words as an address takes them, and
/// letters drawn at random for the link not to be guessed, unless the user
/// wants none.
pub(crate) fn folder_name(words: &str, letters: bool) -> Result<String> {
    let mut name = String::new();
    for letter in plain(words).chars() {
        if name.len() == TITLED {
            break;
        }
        if letter.is_ascii_alphanumeric() {
            name.push(letter);
        } else if !name.is_empty() && !name.ends_with('-') {
            name.push('-');
        }
    }
    let name = name.trim_end_matches('-');
    if !letters {
        return match name {
            "" => Err(refused("an address needs a letter or a digit")),
            name => Ok(name.to_string()),
        };
    }
    let mut name = match name {
        "" => String::new(),
        name => format!("{name}-"),
    };
    let mut bytes = [0; DRAWN];
    getrandom::fill(&mut bytes).map_err(|error| refused(error.to_string()))?;
    name.extend(bytes.map(|byte| LETTERS[usize::from(byte) % LETTERS.len()] as char));
    Ok(name)
}

/// Whether a folder may be that of an album: the backup, which may be in the
/// same container, has some of its own.
pub fn is_free_for_albums(folder: &str) -> bool {
    ![FILES, LISTS].contains(&format!("{folder}/").as_str())
}

pub(crate) fn album_folder(words: &str, letters: bool) -> Result<String> {
    let folder = folder_name(words, letters)?;
    if is_free_for_albums(&folder) {
        return Ok(folder);
    }
    Err(refused(format!(
        "{folder:?} is a name the backup uses: choose another one"
    )))
}

/// Whether a file of the folder of an album is one rangée puts there: no
/// other is ever deleted.
pub(crate) fn is_ours(name: &str) -> bool {
    let name = name.strip_suffix(PART).unwrap_or(name);
    let photo = |name: &str| {
        let name = name.strip_suffix(".jpg")?;
        let sum = name.strip_suffix("-small").unwrap_or(name);
        Some(sum.len() == 32 && sum.bytes().all(|byte| byte.is_ascii_hexdigit()))
    };
    name == PAGE || photo(name) == Some(true)
}

/// What `OnPage::of` tells of a photo.
pub(crate) fn of_photo(file: &FileRecord) -> String {
    file.sha256[..32].to_string()
}

impl SharedAlbum {
    /// An album to be shared there, at an address nobody can guess.
    pub fn new(host: &dyn Host, title: &str) -> Result<SharedAlbum> {
        SharedAlbum::at(host, title, title, true)
    }

    /// An album to be shared at an address made of these words, and of
    /// letters drawn at random if asked.
    pub fn at(host: &dyn Host, title: &str, words: &str, letters: bool) -> Result<SharedAlbum> {
        let id = album_folder(words, letters)?;
        let now = now_utc();
        Ok(SharedAlbum {
            uid: folder_name("", true)?,
            link: host.address_of(&format!("{id}/{PAGE}")),
            id,
            letters,
            title: title.to_string(),
            text: String::new(),
            whole: None,
            rights: None,
            marks: String::new(),
            largest: None,
            quality: QUALITY,
            download: false,
            dates: true,
            texts: true,
            places: true,
            map: None,
            language: "en".to_string(),
            made: now.clone(),
            changed: now,
            photos: 0,
            on_page: Vec::new(),
            taken_out: Vec::new(),
            former: Vec::new(),
            complete: false,
            stopped: false,
        })
    }

    /// Whether this is where it was shared.
    pub fn is_at(&self, host: &dyn Host) -> bool {
        host.address_of(&self.key(PAGE)) == self.link
    }

    /// The words its address is made of.
    pub fn words(&self) -> &str {
        let end = self.id.len().saturating_sub(DRAWN);
        match self.letters {
            true => self.id.get(..end).unwrap_or(&self.id).trim_end_matches('-'),
            false => &self.id,
        }
    }

    /// Whether this link is its own, or was.
    pub fn had(&self, link: &str) -> bool {
        self.link == link || self.former.iter().any(|former| former.link == link)
    }

    pub(crate) fn key(&self, name: &str) -> String {
        format!("{}/{name}", self.id)
    }

    /// Nothing is sent nor deleted anywhere but in the folder of the album,
    /// where it was first shared.
    pub(crate) fn check_place(&self, host: &dyn Host) -> Result<()> {
        let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
        let named = !self.id.is_empty() && self.id.bytes().all(plain);
        if !named || !self.is_at(host) {
            return Err(refused(format!(
                "{} is not in the place the settings give",
                self.link
            )));
        }
        Ok(())
    }

    fn written(&self) -> Value {
        let on_page: Vec<Value> = self.on_page.iter().map(photo_written).collect();
        let former = |former: &Former| {
            json!({
                "id": former.id,
                "link": former.link,
                "leads": former.leads,
                "settled": former.settled,
            })
        };
        json!({
            "uid": self.uid,
            "id": self.id,
            "link": self.link,
            "letters": self.letters,
            "title": self.title,
            "text": self.text,
            "whole": self.whole,
            "licence": self.rights.as_ref().map(|rights| rights.licence.code()),
            "author": self.rights.as_ref().map(|rights| &rights.author),
            "marks": self.marks,
            "largest": self.largest,
            "quality": self.quality,
            "download": self.download,
            "dates": self.dates,
            "texts": self.texts,
            "places": self.places,
            "map": self.map.as_ref().map(MapOnPage::written),
            "language": self.language,
            "made": self.made,
            "changed": self.changed,
            "photos": self.photos,
            "on_page": on_page,
            "taken_out": self.taken_out,
            "former": self.former.iter().map(former).collect::<Vec<Value>>(),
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
        // Albums shared before their addresses could change hold none of it.
        let listed = |name: &str| written[name].as_array().map_or(&[][..], Vec::as_slice);
        let taken_out = listed("taken_out").iter();
        Some(SharedAlbum {
            uid: text("uid").or_else(|| text("id"))?,
            id: text("id")?,
            link: text("link")?,
            letters: written["letters"].as_bool().unwrap_or(true),
            title: text("title")?,
            text: text("text")?,
            whole: text("whole"),
            rights,
            marks: text("marks")?,
            largest: written["largest"]
                .as_u64()
                .and_then(|side| u32::try_from(side).ok()),
            quality: written["quality"]
                .as_u64()
                .map_or(Some(QUALITY), |quality| u8::try_from(quality).ok())?,
            download: written["download"].as_bool()?,
            dates: written["dates"].as_bool()?,
            texts: written["texts"].as_bool()?,
            places: written["places"].as_bool()?,
            map: match &written["map"] {
                Value::Null => None,
                map => Some(MapOnPage::read(map)?),
            },
            language: text("language")?,
            made: text("made")?,
            changed: text("changed")?,
            photos: usize::try_from(written["photos"].as_u64()?).ok()?,
            on_page: listed("on_page")
                .iter()
                .map(photo_of)
                .collect::<Option<_>>()?,
            taken_out: taken_out
                .map(|of| Some(of.as_str()?.to_string()))
                .collect::<Option<_>>()?,
            former: listed("former")
                .iter()
                .map(former_of)
                .collect::<Option<_>>()?,
            complete: written["complete"].as_bool()?,
            stopped: written["stopped"].as_bool()?,
        })
    }
}

fn former_of(written: &Value) -> Option<Former> {
    Some(Former {
        id: written["id"].as_str()?.to_string(),
        link: written["link"].as_str()?.to_string(),
        leads: written["leads"].as_bool()?,
        settled: written["settled"].as_bool()?,
    })
}

/// A position is kept as text, for it to be the same each time it is read.
fn photo_written(photo: &OnPage) -> Value {
    let said = &photo.said;
    json!({
        "name": photo.name,
        "small": photo.small,
        "of": photo.of,
        "size": [photo.size.0, photo.size.1],
        "small_size": [photo.small_size.0, photo.small_size.1],
        "title": said.title,
        "caption": said.caption,
        "taken": said.taken,
        "at": said.place.as_ref().map(|((a, b), _)| format!("{a:.5} {b:.5}")),
        "place": said.place.as_ref().map(|(_, name)| name),
        "author": photo.author,
    })
}

fn photo_of(written: &Value) -> Option<OnPage> {
    let text = |name: &str| written[name].as_str().map(str::to_string);
    let size = |name: &str| {
        let side = |at: usize| u32::try_from(written[name][at].as_u64()?).ok();
        Some((side(0)?, side(1)?))
    };
    let place = match text("at") {
        Some(at) => {
            let (latitude, longitude) = at.split_once(' ')?;
            let position = (latitude.parse().ok()?, longitude.parse().ok()?);
            Some((position, text("place")?))
        }
        None => None,
    };
    let photo = OnPage {
        name: text("name")?,
        small: text("small")?,
        of: text("of")?,
        size: size("size")?,
        small_size: size("small_size")?,
        said: Said {
            title: text("title")?,
            caption: text("caption")?,
            taken: text("taken")?,
            place,
        },
        author: text("author"),
    };
    // What these name may be deleted online.
    (is_ours(&photo.name) && is_ours(&photo.small)).then_some(photo)
}

/// The lists of albums are changed by one at a time: two would undo each
/// other's work.
static CHANGING: Mutex<()> = Mutex::new(());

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
    let shown = |album: &SharedAlbum| album.had(&place.link) && album.complete && !album.stopped;
    place.service != NAME || albums.iter().any(shown)
}

/// The link that shows what a photo was shared as: an album may have another
/// address since.
pub fn link_now<'a>(place: &'a Published, albums: &'a [SharedAlbum]) -> &'a str {
    let same = |album: &&SharedAlbum| !album.stopped && album.had(&place.link);
    match albums.iter().find(same) {
        Some(album) if place.service == NAME => &album.link,
        _ => &place.link,
    }
}

/// Follows an album of the library that was given another name.
pub(crate) fn follow_rename(root: &Path, from: &str, to: &str) -> Result<()> {
    let _alone = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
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

/// The time of a change that follows another one: always after it, even
/// within a second or when the clock was set back, for the latest to be told.
pub(crate) fn later_than(before: &str) -> String {
    let next = NaiveDateTime::parse_from_str(before, TIMESTAMP_FORMAT)
        .map(|before| (before + TimeDelta::seconds(1)).format(TIMESTAMP_FORMAT));
    // Both are written alike: the later one is the greater one.
    next.map_or_else(|_| now_utc(), |next| next.to_string().max(now_utc()))
}

/// Remembers an album in place of what was known of it.
pub(crate) fn remember(root: &Path, album: &SharedAlbum) -> Result<()> {
    let _alone = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut albums = read(root)?;
    albums.retain(|known| known.uid != album.uid);
    albums.push(album.clone());
    write(root, &albums)
}

/// Has two drives know the same albums. One that was stopped stays so; else
/// what changed last is right, and what `here` holds of two that changed
/// together.
pub(crate) fn merge(here: &Path, there: &Path) -> Result<()> {
    let _alone = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    let (mine, theirs) = (read(here)?, read(there)?);
    let mut both: BTreeMap<String, SharedAlbum> = BTreeMap::new();
    for album in mine.iter().chain(&theirs) {
        let newer = both
            .get(&album.uid)
            .is_none_or(|known| (album.stopped, &album.changed) > (known.stopped, &known.changed));
        if newer {
            both.insert(album.uid.clone(), album.clone());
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

/// Has this computer and a drive know the same albums, so that they can be
/// seen and changed when the drive is away. `kept` holds, for each library,
/// what stands for a drive: a root with the list of the albums. Returns that
/// root.
pub fn keep_on_computer(root: &Path, kept: &Path) -> Result<PathBuf> {
    let there = kept.join(Identity::of(root)?.library);
    let folder = there.join(RANGEE_DIR);
    fs::create_dir_all(&folder).map_err(Error::io(&folder))?;
    merge(root, &there)?;
    Ok(there)
}

/// The files of a photo to send, by their names, and how the page shows it.
fn named(
    copy: TwoSizes,
    rights: Option<&Rights>,
    of: String,
    said: Said,
    author: Option<String>,
) -> ([(String, Vec<u8>); 2], OnPage) {
    let rights = rights.map(|rights| rights.naming([author.as_deref()]));
    let signed = |jpeg: Vec<u8>| {
        rights
            .as_ref()
            .and_then(|rights| rights.written_in(&jpeg))
            .unwrap_or(jpeg)
    };
    let (large, small) = (signed(copy.large), signed(copy.small));
    // Half of the checksum is enough to tell them apart, and says nothing.
    let base = to_hex(&Sha256::digest(&large)[..16]);
    let shown = OnPage {
        name: format!("{base}.jpg"),
        small: format!("{base}-small.jpg"),
        of,
        size: copy.size,
        small_size: copy.small_size,
        said,
        author,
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
    /// What can be said of a photo: the page chooses.
    fn said(&self, chosen: &Chosen, folder: &FolderDb, file: &FileRecord) -> Result<Said> {
        let texts = folder.annotations_of(&chosen.stem)?;
        let mut said = Said {
            title: texts.title,
            caption: texts.caption,
            ..Said::default()
        };
        if file.dated {
            said.taken = file.taken_at.clone();
        }
        if let Some(position) = file.position {
            let library = &self.library;
            let name = library.place_of(&chosen.folder, &chosen.stem, &self.album.language)?;
            let name = name.filter(|name| !name.is_unknown());
            let name = name.unwrap_or_else(|| towns::name(position, &self.album.language));
            said.place = Some((position, name.label()));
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
        let of = of_photo(&photo[0]);
        if self.album.taken_out.contains(&of) {
            return Ok(Err("it was taken out of the page".to_string()));
        }
        let exports = listed_exports(&dir)?;
        let files = files_to_send(&dir, photo, &exports, Files::BestOnly)?;
        let author = author_of(&dir, photo, &exports)?;
        // A photo keeps its code in an album: the same copy is there already.
        let before = folder
            .published()?
            .into_iter()
            .find(|(stem, one)| *stem == chosen.stem && self.album.had(&one.link))
            .and_then(|(_, one)| one.code);
        let code = match (&mut self.codes, before) {
            (None, _) => None,
            (Some(_), Some(code)) => Some(code),
            (Some(codes), None) => Some(codes.another()?),
        };
        let marked = self.marks.map(|marks| Borne {
            marks,
            code: code.as_deref(),
        });
        let copy = match files.first() {
            Some(file) => {
                match two_sizes_of(&file.path, self.album.largest, self.album.quality, marked) {
                    Err(Error::Picture { reason, .. }) => return Ok(Err(reason)),
                    copy => copy?,
                }
            }
            None => None,
        };
        let Some(copy) = copy else {
            return Ok(Err("it holds no picture".to_string()));
        };
        let said = self.said(chosen, &folder, &photo[0])?;
        let (files, shown) = named(copy, self.album.rights.as_ref(), of, said, author);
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
            let folder = FolderDb::open_whatever_the_lock(&self.root.join(place))?;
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
pub fn weight(root: &Path, photos: &[Chosen], largest: Option<u32>, quality: u8) -> Result<u64> {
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
        if let Some(copy) = two_sizes_of(&file.path, largest, quality, None)? {
            weighed += 1;
            bytes += copy.large.len() as u64 + copy.small.len() as u64;
        }
    }
    Ok((bytes * photos.len() as u64)
        .checked_div(weighed)
        .unwrap_or(0))
}

/// The files rangée put in the folder of an album.
pub(crate) fn held(host: &dyn Host, folder: &str) -> Result<BTreeSet<String>> {
    let names = host.names_in(folder)?;
    let ours = names.iter().filter(|name| is_ours(name));
    Ok(ours.map(|name| format!("{folder}/{name}")).collect())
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
    With { marks, map }: With,
    cancel: &AtomicBool,
    on_photo: &mut dyn FnMut(usize),
) -> Result<Report> {
    album.check_place(host)?;
    let known = read(root)?.into_iter().find(|known| known.uid == album.uid);
    if known.as_ref().is_some_and(|known| known.stopped) {
        return Err(refused("this album is shared no longer"));
    }
    if known.as_ref().is_some_and(|known| known.id != album.id) {
        return Err(refused("this album has another address now"));
    }
    // Wanted from the start: an album the line cuts goes on with its map.
    let wanted = map.map(|map| map.on_page.clone());
    let album = &match &known {
        Some(known) => SharedAlbum {
            taken_out: known.taken_out.clone(),
            former: known.former.clone(),
            changed: known.changed.clone(),
            map: wanted,
            ..album.clone()
        },
        None => SharedAlbum {
            map: wanted,
            ..album.clone()
        },
    };
    let complete = known.as_ref().is_some_and(|known| known.complete);
    // A folder of that name could be anything on the website.
    if known.is_none() && !host.names_in(&album.id)?.is_empty() {
        return Err(refused(format!("something is at {} already", album.link)));
    }
    let before = held(host, &album.id)?;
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
            Some(marks) if marks.hidden => Some(Codes::of([root])?),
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
    let map = map.filter(|map| {
        map.is_of(&sending.shown, &album.language) || {
            sending.report.left_out.push(NotPublished {
                name: "map".to_string(),
                reason: "it shows a town of a photo that was left out".to_string(),
            });
            false
        }
    });
    let album = &SharedAlbum {
        map: map.map(|map| map.on_page.clone()),
        ..album.clone()
    };
    if let Some(map) = map {
        put_map(host, album, map)?;
    }
    let page_key = album.key(PAGE);
    let html = page(album, &sending.shown);
    host.put(&page_key, html.as_bytes(), HTML, ASK_AGAIN)?;
    if !host.is_open(&page_key)? {
        return Err(Error::WebSpace(Refusal::Closed));
    }
    host.keep_unlisted(&album.id)?;
    let wanted: BTreeSet<String> = sending
        .shown
        .iter()
        .flat_map(|photo| [album.key(&photo.name), album.key(&photo.small)])
        .chain(album.map.as_ref().map(|map| album.key(&map.name)))
        .chain([page_key])
        .collect();
    for key in before.difference(&wanted) {
        host.delete(key)?;
    }
    let album = SharedAlbum {
        made: known.map_or_else(|| album.made.clone(), |known| known.made),
        changed: later_than(&album.changed),
        photos: sending.shown.len(),
        on_page: sending.shown,
        complete: true,
        ..album.clone()
    };
    remember(root, &album)?;
    settle(root, host, album)?;
    Ok(sending.report)
}

pub(crate) fn put_map(host: &dyn Host, album: &SharedAlbum, map: &Map) -> Result<()> {
    let key = album.key(&map.on_page.name);
    host.put(&key, &map.jpeg, "image/jpeg", FOR_GOOD)
}

/// Takes away all rangée put in a folder: the page first, for the link to
/// show nothing at once.
pub(crate) fn empty(host: &dyn Host, folder: &str) -> Result<()> {
    host.delete(&format!("{folder}/{PAGE}"))?;
    for key in held(host, folder)? {
        host.delete(&key)?;
    }
    if let Some(left) = held(host, folder)?.first() {
        return Err(refused(format!("{left} is still there")));
    }
    host.drop_folder(folder)
}

/// Takes an album away, with what leads to it: its page first, then its photos. The photos of the
/// drive keep the link, which tells where a copy found later comes from.
pub fn stop(root: &Path, host: &dyn Host, album: &SharedAlbum) -> Result<()> {
    album.check_place(host)?;
    empty(host, &album.id)?;
    let known = read(root)?.into_iter().find(|known| known.uid == album.uid);
    let mut album = known.unwrap_or_else(|| album.clone());
    album.lead_nowhere();
    let album = settle(root, host, album)?;
    remember(
        root,
        &SharedAlbum {
            changed: later_than(&album.changed),
            stopped: true,
            ..album
        },
    )
}
