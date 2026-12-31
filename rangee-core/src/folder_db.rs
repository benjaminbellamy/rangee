//! The database each album carries in its hidden `.rangee` folder, with the
//! two plain-text files derived from it: `SHA256SUMS` and `STATE`.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};

use crate::commons_fields::Proposed;
use crate::describe::Described;
use crate::faces::{
    ClearFace, FaceMeasures, FacePart, SIGNATURE_LENGTH, Signature, parts_from_text, parts_to_text,
};
use crate::hash::to_hex;
use crate::lens_check::Look;
use crate::lock;
use crate::metadata::{HowTaken, read_how_taken};
use crate::names::{RAW_DIR, in_raw_dir};
use crate::publish::Published;
use crate::quality::{self, Measures};
use crate::scan::Kind;
use crate::thumbs::ThumbStore;
use crate::xmp::{Annotations, Label, SaidLens, read_sidecar, sidecar_name, write_sidecar};
use crate::{Error, Result, now_utc, written};

pub const RANGEE_DIR: &str = ".rangee";
const DB_NAME: &str = "folder.db";
const MANIFEST_NAME: &str = "SHA256SUMS";
const STATE_NAME: &str = "STATE";

/// Where the photos of an album moved to the trash are kept, under its
/// `.rangee` folder.
pub const TRASH_DIR: &str = "trash";

const SCHEMA_VERSION: i64 = 26;
// NOCASE makes names differing only by ASCII case collide, as they would on
// Windows and macOS.
const SCHEMA: &str = "
CREATE TABLE photos (
    id       INTEGER PRIMARY KEY,
    stem     TEXT NOT NULL UNIQUE COLLATE NOCASE,
    taken_at TEXT NOT NULL,
    dated    INTEGER NOT NULL,
    latitude  REAL,
    longitude REAL,
    position_origin TEXT NOT NULL DEFAULT 'photo',
    marked   INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE files (
    id          INTEGER PRIMARY KEY,
    photo_id    INTEGER NOT NULL REFERENCES photos(id),
    name        TEXT NOT NULL UNIQUE COLLATE NOCASE,
    size        INTEGER NOT NULL,
    mtime       INTEGER NOT NULL,
    sha256      TEXT NOT NULL,
    kind        TEXT NOT NULL,
    imported_at TEXT NOT NULL,
    verified_at TEXT,
    placed_at   TEXT NOT NULL DEFAULT ''
);
";
// A copy of what the XMP file of a photo says of it, for the photos that
// have one, with the size and the time of that file when it was read: a
// file that differs was changed by other software and is read again.
const ANNOTATIONS: &str = "
CREATE TABLE IF NOT EXISTS annotations (
    photo_id      INTEGER PRIMARY KEY REFERENCES photos(id),
    stars         INTEGER NOT NULL,
    label         TEXT NOT NULL,
    title         TEXT NOT NULL,
    caption       TEXT NOT NULL,
    sidecar_size  INTEGER NOT NULL,
    sidecar_mtime INTEGER NOT NULL,
    lens          TEXT NOT NULL DEFAULT '',
    focal_tenths  INTEGER
);
CREATE TABLE IF NOT EXISTS keywords (
    photo_id INTEGER NOT NULL REFERENCES photos(id),
    rank     INTEGER NOT NULL,
    word     TEXT NOT NULL,
    PRIMARY KEY (photo_id, rank)
);
";
// What was measured of each photo looked at, by which way of measuring; a
// photo with nothing to measure (a film) has a line without measures.
const MEASURES: &str = "
CREATE TABLE IF NOT EXISTS measures (
    photo_id       INTEGER PRIMARY KEY REFERENCES photos(id),
    version        INTEGER NOT NULL,
    sharpness      REAL,
    sharpest_areas REAL,
    blown          REAL,
    crushed        REAL,
    brightness     REAL,
    contrast       REAL,
    fingerprint    BLOB,
    eyes_sharpness REAL,
    eyes_open      REAL,
    smile          REAL,
    grain          REAL,
    leans          REAL,
    -- Where the eyes and the mouth measured are; NULL when that was not
    -- kept.
    face_parts     TEXT
);
";
// The text read on each photo looked at, one line of it a line, by which way
// of reading; empty when nothing is written on it.
const WRITTEN: &str = "
CREATE TABLE IF NOT EXISTS written (
    photo_id INTEGER PRIMARY KEY REFERENCES photos(id),
    version  INTEGER NOT NULL,
    lines    TEXT NOT NULL
);
";
// What a model wrote in the title, the caption and the keywords of each photo
// it was asked about, the keywords one a line; empty where it wrote nothing.
const DESCRIBED: &str = "
CREATE TABLE IF NOT EXISTS described (
    photo_id INTEGER PRIMARY KEY REFERENCES photos(id),
    model    TEXT NOT NULL,
    caption  TEXT NOT NULL,
    keywords TEXT NOT NULL,
    -- NULL when it was not asked for one.
    title    TEXT
);
";
// Where each photo was published: when, and the address that shows it there.
// A photo sent several times to a service keeps each address.
const PUBLISHED: &str = "
CREATE TABLE IF NOT EXISTS published (
    photo_id INTEGER NOT NULL REFERENCES photos(id),
    service  TEXT NOT NULL,
    at       TEXT NOT NULL,
    link     TEXT NOT NULL,
    -- The code written on the copy; NULL when it bears none.
    code     TEXT,
    PRIMARY KEY (photo_id, service, link)
);
";
// When what the user says of a photo last changed, for each kind of thing
// said: two copies of a drive that were both worked on are brought together
// kind by kind, the latest of each winning. A photo without a line for a
// kind was not changed since that was kept.
const CHANGED: &str = "
CREATE TABLE IF NOT EXISTS changed (
    photo_id INTEGER NOT NULL REFERENCES photos(id),
    kind     TEXT NOT NULL,
    at       TEXT NOT NULL,
    PRIMARY KEY (photo_id, kind)
);
";
// The files that left the album, for its trash or for another album, and
// when: without it, bringing two copies of a drive together would take a
// file one of them no longer holds for one it never had, and put it back.
// A file that comes back is no longer gone.
// What took each photo and how it was set, as its files say: names to look
// for and numbers to compare. A photo whose files say nothing has no line.
const HOW_TAKEN: &str = "
CREATE TABLE IF NOT EXISTS how_taken (
    photo_id      INTEGER PRIMARY KEY REFERENCES photos(id),
    camera        TEXT,
    lens          TEXT,
    focal_length  REAL,
    aperture      REAL,
    exposure_time REAL,
    iso           INTEGER,
    flash         INTEGER
);
";
const GONE: &str = "
CREATE TABLE IF NOT EXISTS gone (
    sha256 TEXT NOT NULL,
    name   TEXT NOT NULL COLLATE NOCASE,
    at     TEXT NOT NULL,
    PRIMARY KEY (sha256, name)
);
";
// The faces of each photo that are clear enough to tell whose they are,
// the largest first: where the tip of the nose is in the upright picture
// and how wide the face is, as parts of the picture, and the numbers that
// tell it from the faces of other people, 4 bytes each.
const FACES: &str = "
CREATE TABLE IF NOT EXISTS faces (
    photo_id  INTEGER NOT NULL REFERENCES photos(id),
    rank      INTEGER NOT NULL,
    x         REAL NOT NULL,
    y         REAL NOT NULL,
    width     REAL NOT NULL,
    signature BLOB NOT NULL,
    picture   BLOB NOT NULL DEFAULT x'',
    person    TEXT NOT NULL DEFAULT '',
    refused   TEXT NOT NULL DEFAULT '',
    ignored   INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (photo_id, rank)
);
";
// The photos whose faces were looked for, whether some were found or not:
// looking for faces and measuring a photo can each be asked for alone.
const FACES_LOOKED: &str = "
CREATE TABLE IF NOT EXISTS faces_looked (
    photo_id INTEGER PRIMARY KEY REFERENCES photos(id)
);
";
// What the faces of a photo tell of the lens that took it, for the photos
// whose camera knew nothing of the lens: see `lens_check::Look`. Nothing is
// told of a photo without a face.
const LENS_LOOKED: &str = "
CREATE TABLE IF NOT EXISTS lens_looked (
    photo_id     INTEGER PRIMARY KEY REFERENCES photos(id),
    squeezed     REAL,
    face_on_film REAL
);
";
// What was done once for the whole album and is not to be done again, by
// name.
const DONE_ONCE: &str = "
CREATE TABLE IF NOT EXISTS done_once (
    what TEXT PRIMARY KEY
);
";
// What a model proposed for the page of each photo on Commons (see
// `commons_fields::Proposed`), and what the user said of the album as a whole:
// two copies of a drive are brought together by the latest.
const FOR_COMMONS: &str = "
CREATE TABLE IF NOT EXISTS commons_fields (
    photo_id INTEGER PRIMARY KEY REFERENCES photos(id),
    model    TEXT NOT NULL,
    fields   TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS album_said (
    what TEXT PRIMARY KEY,
    said INTEGER NOT NULL,
    at   TEXT NOT NULL
);
";
/// Told in `album_said`: the album is for Commons.
const IS_FOR_COMMONS: &str = "commons";
/// Told in `done_once`: every photo of the album was asked what took it.
const HOW_TAKEN_READ: &str = "how_taken";
// What version 10 lacked of faces: a small picture of each, as a JPEG, the
// person the user named it, the people they said it is not, one a line,
// and whether they set it aside.
const FACE_PEOPLE: &str = "
ALTER TABLE faces ADD COLUMN picture BLOB NOT NULL DEFAULT x'';
ALTER TABLE faces ADD COLUMN person TEXT NOT NULL DEFAULT '';
ALTER TABLE faces ADD COLUMN refused TEXT NOT NULL DEFAULT '';
ALTER TABLE faces ADD COLUMN ignored INTEGER NOT NULL DEFAULT 0;
";
// What version 7 lacked of what is measured: the main face of each photo.
const FACE_MEASURES: &str = "
ALTER TABLE measures ADD COLUMN eyes_sharpness REAL;
ALTER TABLE measures ADD COLUMN eyes_open REAL;
ALTER TABLE measures ADD COLUMN smile REAL;
";
// The files moved to the trash of the album, each with all that was known
// of it and of its photo, so that it can be put back as it was.
const TRASHED: &str = "
CREATE TABLE trashed (
    name        TEXT NOT NULL UNIQUE COLLATE NOCASE,
    stem        TEXT NOT NULL COLLATE NOCASE,
    size        INTEGER NOT NULL,
    mtime       INTEGER NOT NULL,
    sha256      TEXT NOT NULL,
    kind        TEXT NOT NULL,
    taken_at    TEXT NOT NULL,
    dated       INTEGER NOT NULL,
    imported_at TEXT NOT NULL,
    verified_at TEXT,
    latitude    REAL,
    longitude   REAL,
    position_origin TEXT NOT NULL,
    trashed_at  TEXT NOT NULL
);
";

pub(crate) const TAKEN_AT_FORMAT: &str = "%Y-%m-%dT%H:%M:%S";

/// Where the position of a photo comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionOrigin {
    /// What the photo says itself, which may be nothing.
    Photo,
    /// Taken from a photo shot shortly before or after.
    Borrowed,
    /// Given by the user.
    ByHand,
    /// Nowhere: the user refused the position it could borrow, and it has
    /// none.
    Refused,
}

impl PositionOrigin {
    pub fn as_str(self) -> &'static str {
        match self {
            PositionOrigin::Photo => "photo",
            PositionOrigin::Borrowed => "borrowed",
            PositionOrigin::ByHand => "by-hand",
            PositionOrigin::Refused => "refused",
        }
    }

    pub fn parse(text: &str) -> Option<PositionOrigin> {
        match text {
            "photo" => Some(PositionOrigin::Photo),
            "borrowed" => Some(PositionOrigin::Borrowed),
            "by-hand" => Some(PositionOrigin::ByHand),
            "refused" => Some(PositionOrigin::Refused),
            _ => None,
        }
    }
}

/// One file of an album. Files sharing a `stem` are one photo.
#[derive(Debug, Clone, PartialEq)]
pub struct FileRecord {
    pub name: String,
    pub stem: String,
    pub size: u64,
    /// Modification time, in seconds since the Unix epoch.
    pub mtime: i64,
    pub sha256: String,
    pub kind: Kind,
    pub taken_at: String,
    pub dated: bool,
    pub imported_at: String,
    pub verified_at: Option<String>,
    /// Where its photo was taken, as latitude and longitude in degrees.
    pub position: Option<(f64, f64)>,
    pub position_origin: PositionOrigin,
    /// Whether its photo is marked to be moved to the trash.
    pub marked: bool,
}

/// What is said of a photo of an album, as its XMP file had it when read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annotated {
    pub stem: String,
    pub annotations: Annotations,
    /// Size and modification time of the XMP file when it was read.
    pub sidecar: (i64, i64),
}

/// The focal length kept beside an empty name for a photo said to have no
/// lens. Without it nothing was said.
const NO_LENS: u32 = 0;

/// The name and the focal length kept for the lens said of a photo, as
/// `said_lens` reads them.
pub(crate) fn lens_columns(said: &Annotations) -> (&str, Option<u32>) {
    match &said.lens {
        Some(lens) if lens.is_no_lens() => ("", Some(NO_LENS)),
        Some(lens) => (&lens.name, lens.focal_tenths),
        None => ("", None),
    }
}

/// The lens said of a photo, kept in two columns from `first` on.
pub(crate) fn said_lens(row: &rusqlite::Row, first: usize) -> rusqlite::Result<Option<SaidLens>> {
    let name: String = row.get(first)?;
    let focal_tenths = row.get(first + 1)?;
    Ok(match (name.is_empty(), focal_tenths) {
        (true, Some(NO_LENS)) => Some(SaidLens::no_lens()),
        (true, _) => None,
        (false, focal_tenths) => Some(SaidLens { name, focal_tenths }),
    })
}

/// Size of a file and its modification time in seconds since the Unix
/// epoch: enough to tell that it was changed.
pub(crate) fn file_stamp(path: &Path) -> Result<(i64, i64)> {
    let metadata = fs::metadata(path).map_err(Error::io(path))?;
    let modified = metadata.modified().map_err(Error::io(path))?;
    Ok((
        metadata.len() as i64,
        crate::library_db::unix_seconds(modified),
    ))
}

/// A file in the trash of an album.
#[derive(Debug, Clone, PartialEq)]
pub struct TrashedFile {
    pub record: FileRecord,
    /// When it was moved there, as a UTC timestamp.
    pub trashed_at: String,
}

/// The photos two folders hold, as `p` here and `o` there, for what is told
/// of them there as `t`: see [`FolderDb::beside`].
const BOTH: &str = "JOIN other.photos o ON o.id = t.photo_id
                    JOIN temp.same s ON s.there = o.stem
                    JOIN photos p ON p.stem = s.here";

/// Takes what the other folder worked out of the photos both hold, and where
/// it shared them, for those this one knows nothing of.
fn take_worked_out(tx: &rusqlite::Transaction, db_path: &Path) -> Result<()> {
    tx.execute_batch(&format!(
        "INSERT INTO measures
                 SELECT p.id, t.version, t.sharpness, t.sharpest_areas, t.blown, t.crushed,
                        t.brightness, t.contrast, t.fingerprint, t.eyes_sharpness, t.eyes_open,
                        t.smile, t.grain, t.leans, t.face_parts
                 FROM other.measures t {BOTH}
                 WHERE p.id NOT IN (SELECT photo_id FROM measures);
                 INSERT INTO described
                 SELECT p.id, t.model, t.caption, t.keywords, t.title
                 FROM other.described t {BOTH}
                 WHERE p.id NOT IN (SELECT photo_id FROM described);
                 INSERT INTO written
                 SELECT p.id, t.version, t.lines FROM other.written t {BOTH}
                 WHERE p.id NOT IN (SELECT photo_id FROM written);
                 INSERT OR IGNORE INTO commons_fields
                 SELECT p.id, t.model, t.fields FROM other.commons_fields t {BOTH};
                 INSERT INTO how_taken
                 SELECT p.id, t.camera, t.lens, t.focal_length, t.aperture, t.exposure_time,
                        t.iso, t.flash
                 FROM other.how_taken t {BOTH}
                 WHERE p.id NOT IN (SELECT photo_id FROM how_taken);
                 INSERT OR IGNORE INTO lens_looked
                 SELECT p.id, t.squeezed, t.face_on_film FROM other.lens_looked t {BOTH};
                 INSERT OR IGNORE INTO published
                 SELECT p.id, t.service, t.at, t.link, t.code FROM other.published t {BOTH};
                 INSERT INTO faces
                 SELECT p.id, t.rank, t.x, t.y, t.width, t.signature, t.picture, t.person,
                        t.refused, t.ignored
                 FROM other.faces t {BOTH}
                 WHERE p.id NOT IN (SELECT photo_id FROM faces_looked)
                   AND o.id IN (SELECT photo_id FROM other.faces_looked);
                 INSERT INTO faces_looked
                 SELECT p.id FROM other.faces_looked t {BOTH}
                 WHERE p.id NOT IN (SELECT photo_id FROM faces_looked);"
    ))
    .map_err(Error::db(db_path))
}

/// A photo two folders hold, by its name in each.
pub(crate) struct SamePhoto {
    pub there: String,
    pub here: String,
}

/// What `STATE` holds: enough to tell whether the master database is stale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumState {
    pub checksum: String,
    pub updated: String,
}

pub struct FolderDb {
    conn: Connection,
    album_dir: PathBuf,
    db_path: PathBuf,
}

/// A clear face of a photo as the album keeps it, with what the user said
/// of it.
#[derive(Debug, Clone, PartialEq)]
pub struct KeptFace {
    /// Where the tip of its nose is, from 0 to 1 across and down the
    /// upright picture.
    pub x: f64,
    pub y: f64,
    /// How wide it is, as a part of the longer side of the picture.
    pub width: f64,
    pub signature: Signature,
    /// The person the user named it; empty when they did not.
    pub person: String,
    /// The people the user said it is not.
    pub refused: Vec<String>,
    /// Whether the user set it aside: not a face, or nobody to name.
    pub ignored: bool,
}

/// What was said of a face until now.
struct SaidBefore {
    person: String,
    refused: Vec<String>,
    ignored: bool,
}

/// What the user says of a face.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaidOfFace {
    /// It is this person; nobody named when empty.
    Is(String),
    /// It is not this person: not to be proposed again.
    IsNot(String),
    /// Set aside, or taken back among faces.
    SetAside(bool),
}

/// The numbers of a signature as they are kept: 4 bytes each, the lowest
/// first.
pub(crate) fn signature_bytes(signature: &Signature) -> Vec<u8> {
    signature
        .iter()
        .flat_map(|number| number.to_le_bytes())
        .collect()
}

pub(crate) fn signature_from(bytes: &[u8]) -> Option<Signature> {
    let (numbers, rest) = bytes.as_chunks::<4>();
    if numbers.len() != SIGNATURE_LENGTH || !rest.is_empty() {
        return None;
    }
    let mut signature = [0.0; SIGNATURE_LENGTH];
    for (kept, number) in signature.iter_mut().zip(numbers) {
        *kept = f32::from_le_bytes(*number);
    }
    Some(signature)
}

/// The columns [`measures_of`] reads, of a table of measures called `m`.
pub(crate) const MEASURED: &str = "m.sharpness, m.sharpest_areas, m.blown, m.crushed,
    m.brightness, m.contrast, m.fingerprint, m.eyes_sharpness, m.eyes_open, m.smile, m.grain,
    m.leans, m.face_parts";

/// The measures of a photo, kept in the columns of [`MEASURED`] from `first`
/// on.
pub(crate) fn measures_of(row: &rusqlite::Row, first: usize) -> rusqlite::Result<Measures> {
    Ok(Measures {
        sharpness: row.get(first)?,
        sharpest_areas: row.get(first + 1)?,
        blown: row.get(first + 2)?,
        crushed: row.get(first + 3)?,
        brightness: row.get(first + 4)?,
        contrast: row.get(first + 5)?,
        fingerprint: row.get(first + 6)?,
        face: face_of(row, first + 7)?,
        grain: row.get(first + 10)?,
        leans: row.get(first + 11)?,
        face_parts: row
            .get::<_, Option<String>>(first + 12)?
            .and_then(|text| parts_from_text(&text))
            .unwrap_or_default(),
    })
}

/// The measures of a face kept in three columns from `first` on, all set
/// or none.
fn face_of(row: &rusqlite::Row, first: usize) -> rusqlite::Result<Option<FaceMeasures>> {
    let eyes_sharpness: Option<f64> = row.get(first)?;
    let eyes_open: Option<f64> = row.get(first + 1)?;
    let smile: Option<f64> = row.get(first + 2)?;
    Ok(match (eyes_sharpness, eyes_open, smile) {
        (Some(eyes_sharpness), Some(eyes_open), Some(smile)) => Some(FaceMeasures {
            eyes_sharpness,
            eyes_open,
            smile,
        }),
        _ => None,
    })
}

/// A file that left an album, for its trash or for another album.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gone {
    pub name: String,
    pub sha256: String,
    /// When, as [`now_utc`] writes it.
    pub at: String,
}

/// A kind of thing the user says of a photo, each with its own time of
/// last change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    /// Stars, label, title, caption and keywords.
    Annotations,
    /// Whether its faces are named, refused a name, or set aside.
    Faces,
    /// Whether it is marked for the trash.
    Mark,
    /// Where it was taken.
    Position,
}

impl Said {
    pub fn as_str(self) -> &'static str {
        match self {
            Said::Annotations => "annotations",
            Said::Faces => "faces",
            Said::Mark => "mark",
            Said::Position => "position",
        }
    }

    pub fn parse(text: &str) -> Option<Said> {
        [Said::Annotations, Said::Faces, Said::Mark, Said::Position]
            .into_iter()
            .find(|kind| kind.as_str() == text)
    }
}

/// Records that a kind of thing said of a photo changed now.
fn touch(conn: &Connection, stem: &str, kind: Said) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO changed (photo_id, kind, at)
         SELECT id, ?2, ?3 FROM photos WHERE stem = ?1
         ON CONFLICT (photo_id, kind) DO UPDATE SET at = excluded.at",
        params![stem, kind.as_str(), now_utc()],
    )
    .map(|_| ())
}

pub fn has_folder_db(album_dir: &Path) -> bool {
    album_dir.join(RANGEE_DIR).join(DB_NAME).is_file()
}

/// What a file of the album in `album_dir` says of what took its photo;
/// nothing for a file that is not a photo.
pub(crate) fn how_taken_in(album_dir: &Path, file: &FileRecord) -> Result<HowTaken> {
    if file.kind == Kind::Other {
        return Ok(HowTaken::default());
    }
    let path = album_dir.join(&file.name);
    read_how_taken(&path).map_err(Error::io(&path))
}

/// Opens the database of an album to read it only, with the address another
/// connection can attach it by. One an earlier rangée wrote is read from a
/// copy in memory that is brought up to date: nothing is written beside the
/// photos.
fn open_to_read(db_path: &Path) -> Result<(Connection, String)> {
    // Opened to be read only, whatever its path holds.
    let address = format!("file:{}?mode=ro", in_address(db_path));
    let conn = Connection::open_with_flags(
        &address,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )
    .map_err(Error::db(db_path))?;
    hold_in_memory(&conn).map_err(Error::db(db_path))?;
    let found: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(Error::db(db_path))?;
    match found {
        SCHEMA_VERSION => Ok((conn, address)),
        1..SCHEMA_VERSION => {
            // A name of its own: copies of one name would be one database.
            static COPIES: AtomicU64 = AtomicU64::new(0);
            let copy = COPIES.fetch_add(1, Ordering::Relaxed);
            let address = format!("file:earlier-{copy}?mode=memory&cache=shared");
            let held = Connection::open(&address).map_err(Error::db(db_path))?;
            conn.execute("VACUUM INTO ?1", [&address])
                .map_err(Error::db(db_path))?;
            bring_up_to_date(&held, db_path, found)?;
            Ok((held, address))
        }
        found => Err(Error::SchemaVersion {
            path: db_path.to_path_buf(),
            found,
            expected: SCHEMA_VERSION,
        }),
    }
}

/// Lets SQLite hold up to 64 MiB of the database of an album in memory.
/// By default it holds 2, less than the database of a large album: what it
/// lets go is read again from the drive, several times over.
fn hold_in_memory(conn: &Connection) -> rusqlite::Result<()> {
    conn.pragma_update(None, "cache_size", -64 * 1024)
}

/// A path as the address of a file: SQLite reads some signs in another way.
fn in_address(path: &Path) -> String {
    path.to_string_lossy()
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'-' | b'.' | b'_' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// Brings a database that is of `version` to the present one.
fn bring_up_to_date(conn: &Connection, db_path: &Path, version: i64) -> Result<()> {
    // An older database is brought up to date one step after the other.
    // Version 1 did not keep where photos were taken: its photos have
    // no position. Version 2 did not borrow positions. Version 3 only
    // told borrowed positions from the others.
    if (1..=3).contains(&version) {
        let earlier = match version {
            1 => {
                "ALTER TABLE photos ADD COLUMN latitude REAL;
                         ALTER TABLE photos ADD COLUMN longitude REAL;"
            }
            2 => "",
            _ => {
                "UPDATE photos SET position_origin = 'borrowed'
                             WHERE position_borrowed = 1;
                         ALTER TABLE photos DROP COLUMN position_borrowed;"
            }
        };
        conn.execute_batch(&format!(
            "BEGIN;
                     ALTER TABLE photos ADD COLUMN position_origin TEXT NOT NULL DEFAULT 'photo';
                     {earlier}
                     PRAGMA user_version = 4; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // Up to version 4, photos could not be marked nor moved to the trash.
    if (1..=4).contains(&version) {
        conn.execute_batch(&format!(
            "BEGIN;
                 ALTER TABLE photos ADD COLUMN marked INTEGER NOT NULL DEFAULT 0;
                 {TRASHED}
                 PRAGMA user_version = 5; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // Up to version 5, nothing was kept of what XMP files say.
    if (1..=5).contains(&version) {
        conn.execute_batch(&format!(
            "BEGIN; {ANNOTATIONS} PRAGMA user_version = 6; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // Up to version 6, photos were not measured; in version 7, not
    // their faces.
    if (1..=6).contains(&version) {
        conn.execute_batch(&format!(
            "BEGIN; {MEASURES} {DESCRIBED} {FACES} PRAGMA user_version = 11; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    if version == 7 {
        conn.execute_batch(&format!(
            "BEGIN; {FACE_MEASURES} {DESCRIBED} {FACES} PRAGMA user_version = 11; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // In version 8, no model was asked what photos show.
    if version == 8 {
        conn.execute_batch(&format!(
            "BEGIN; {DESCRIBED} {FACES} PRAGMA user_version = 11; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // In version 9, only the main face of a photo was looked at.
    if version == 9 {
        conn.execute_batch(&format!("BEGIN; {FACES} PRAGMA user_version = 11; COMMIT;"))
            .map_err(Error::db(db_path))?
    }
    // In version 10, faces had no picture and nobody named them.
    if version == 10 {
        conn.execute_batch(&format!(
            "BEGIN; {FACE_PEOPLE} PRAGMA user_version = 11; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // Up to version 11, nothing was kept of where photos were
    // published.
    if (1..=11).contains(&version) {
        conn.execute_batch(&format!(
            "BEGIN; {PUBLISHED} PRAGMA user_version = 12; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // Up to version 12, nothing was kept of when things were said.
    if (1..=12).contains(&version) {
        conn.execute_batch(&format!(
            "BEGIN; {CHANGED} PRAGMA user_version = 13; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // Up to version 14, files did not say since when they are where
    // they are: those it held say nothing.
    if (1..=14).contains(&version) {
        // Added only where it is missing: the tests make older
        // databases out of new ones, which keep the column.
        let held: i64 = conn
            .query_row(
                "SELECT count(*) FROM pragma_table_info('files') WHERE name = 'placed_at'",
                [],
                |row| row.get(0),
            )
            .map_err(Error::db(db_path))?;
        let column = if held == 0 {
            "ALTER TABLE files ADD COLUMN placed_at TEXT NOT NULL DEFAULT '';"
        } else {
            ""
        };
        conn.execute_batch(&format!(
            "BEGIN; {column} PRAGMA user_version = 15; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // In version 13, nothing was kept of the files that left.
    if (1..=13).contains(&version) {
        conn.execute_batch(&format!("BEGIN; {GONE} PRAGMA user_version = 14; COMMIT;"))
            .map_err(Error::db(db_path))?
    }
    // Up to version 15, nothing was kept of what took the photos:
    // those it held say nothing until they are imported again.
    if (1..=15).contains(&version) {
        conn.execute_batch(&format!(
            "BEGIN; {HOW_TAKEN} PRAGMA user_version = 16; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // Up to version 16, faces were looked for whenever a photo was
    // measured: a photo measured as photos are today had its faces
    // looked for. What the table held is dropped first: the tests make
    // older databases out of new ones, which keep it.
    if (1..=16).contains(&version) {
        conn.execute_batch(&format!(
            "BEGIN; {FACES_LOOKED}
                 DELETE FROM faces_looked;
                 INSERT OR IGNORE INTO faces_looked
                     SELECT photo_id FROM measures WHERE version = {};
                 PRAGMA user_version = 17; COMMIT;",
            quality::VERSION
        ))
        .map_err(Error::db(db_path))?
    }
    // Up to version 17, an album did not tell whether all its photos
    // were asked what took them: those of before version 16 were not.
    if (1..=17).contains(&version) {
        conn.execute_batch(&format!(
            "BEGIN; {DONE_ONCE} PRAGMA user_version = 18; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // Up to version 18, nothing was said of the lens beside the photos.
    if (1..=18).contains(&version) {
        // Added only where it is missing: a table made just above, or by
        // the tests, has the columns.
        let held: i64 = conn
            .query_row(
                "SELECT count(*) FROM pragma_table_info('annotations') WHERE name = 'lens'",
                [],
                |row| row.get(0),
            )
            .map_err(Error::db(db_path))?;
        let columns = if held == 0 {
            "ALTER TABLE annotations ADD COLUMN lens TEXT NOT NULL DEFAULT '';
                 ALTER TABLE annotations ADD COLUMN focal_tenths INTEGER;"
        } else {
            ""
        };
        conn.execute_batch(&format!(
            "BEGIN; {columns} {LENS_LOOKED} PRAGMA user_version = 19; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // Up to version 19, neither grain nor lean was measured.
    if (1..=19).contains(&version) {
        // Added only where they are missing, as above.
        let held: i64 = conn
            .query_row(
                "SELECT count(*) FROM pragma_table_info('measures') WHERE name = 'grain'",
                [],
                |row| row.get(0),
            )
            .map_err(Error::db(db_path))?;
        let columns = if held == 0 {
            "ALTER TABLE measures ADD COLUMN grain REAL;
                 ALTER TABLE measures ADD COLUMN leans REAL;"
        } else {
            ""
        };
        conn.execute_batch(&format!(
            "BEGIN; {columns} PRAGMA user_version = 20; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // Up to version 20, nothing was proposed for Commons.
    if (1..=20).contains(&version) {
        conn.execute_batch(&format!(
            "BEGIN; {FOR_COMMONS} PRAGMA user_version = 21; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // Up to version 21, a photo kept its last address only on each service.
    if (1..=21).contains(&version) {
        conn.execute_batch(&format!(
            "BEGIN; ALTER TABLE published RENAME TO published_once; {PUBLISHED}
             INSERT INTO published (photo_id, service, at, link)
             SELECT photo_id, service, at, link FROM published_once;
             DROP TABLE published_once;
             PRAGMA user_version = 22; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // Up to version 22, where the eyes and the mouths are was not kept.
    if (1..=22).contains(&version) {
        // Added only where it is missing, as above.
        let held: i64 = conn
            .query_row(
                "SELECT count(*) FROM pragma_table_info('measures') WHERE name = 'face_parts'",
                [],
                |row| row.get(0),
            )
            .map_err(Error::db(db_path))?;
        let column = match held {
            0 => "ALTER TABLE measures ADD COLUMN face_parts TEXT;",
            _ => "",
        };
        conn.execute_batch(&format!(
            "BEGIN; {column} PRAGMA user_version = 23; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // Up to version 23, no model was asked for a title.
    if (1..=23).contains(&version) {
        // Added only where it is missing, as above.
        let held: i64 = conn
            .query_row(
                "SELECT count(*) FROM pragma_table_info('described') WHERE name = 'title'",
                [],
                |row| row.get(0),
            )
            .map_err(Error::db(db_path))?;
        let column = match held {
            0 => "ALTER TABLE described ADD COLUMN title TEXT;",
            _ => "",
        };
        conn.execute_batch(&format!(
            "BEGIN; {column} PRAGMA user_version = 24; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // Up to version 24, the text on photos was not read.
    if (1..=24).contains(&version) {
        conn.execute_batch(&format!(
            "BEGIN; {WRITTEN} PRAGMA user_version = 25; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    // Up to version 25, shared copies bore no code.
    if (1..=25).contains(&version) {
        conn.execute_batch(&format!(
            "BEGIN; ALTER TABLE published RENAME TO published_once; {PUBLISHED}
             INSERT INTO published (photo_id, service, at, link)
             SELECT photo_id, service, at, link FROM published_once;
             DROP TABLE published_once;
             PRAGMA user_version = 26; COMMIT;"
        ))
        .map_err(Error::db(db_path))?
    }
    Ok(())
}

impl FolderDb {
    /// Opens the album's database to read it only: nothing is created and
    /// nothing is written, even when an earlier rangée wrote it.
    pub fn open_read_only(album_dir: &Path) -> Result<FolderDb> {
        let db_path = album_dir.join(RANGEE_DIR).join(DB_NAME);
        let (conn, _) = open_to_read(&db_path)?;
        Ok(FolderDb {
            conn,
            album_dir: album_dir.to_path_buf(),
            db_path,
        })
    }

    /// Opens the album's database, creating the album folder and an empty
    /// database when they do not exist yet. On a locked drive it is opened to
    /// be read, and writing to it fails.
    pub fn open_or_create(album_dir: &Path) -> Result<FolderDb> {
        let Some(locked) = lock::drive_of(album_dir) else {
            return FolderDb::open_whatever_the_lock(album_dir);
        };
        if !has_folder_db(album_dir) {
            return Err(Error::DriveLocked(locked.to_path_buf()));
        }
        let folder = FolderDb::open_read_only(album_dir)?;
        // One brought up to date in memory would take what is written, and
        // lose it.
        (folder.conn.pragma_update(None, "query_only", true))
            .map_err(Error::db(&folder.db_path))?;
        Ok(folder)
    }

    /// Opens the album's database to write in it where its photos are
    /// shared, which a lock does not prevent.
    pub(crate) fn open_whatever_the_lock(album_dir: &Path) -> Result<FolderDb> {
        let rangee_dir = album_dir.join(RANGEE_DIR);
        fs::create_dir_all(&rangee_dir).map_err(Error::io(&rangee_dir))?;
        let db_path = rangee_dir.join(DB_NAME);
        let conn = Connection::open(&db_path).map_err(Error::db(&db_path))?;
        hold_in_memory(&conn).map_err(Error::db(&db_path))?;
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(Error::db(&db_path))?;
        match version {
            0 => conn
                .execute_batch(&format!(
                    "BEGIN; {SCHEMA} {TRASHED} {ANNOTATIONS} {MEASURES} {DESCRIBED} {FACES} {PUBLISHED}
                     {CHANGED} {GONE} {HOW_TAKEN} {FACES_LOOKED} {DONE_ONCE} {LENS_LOOKED}
                     {FOR_COMMONS} {WRITTEN}
                     INSERT INTO done_once VALUES ('{HOW_TAKEN_READ}');
                     PRAGMA user_version = {SCHEMA_VERSION}; COMMIT;"
                ))
                .map_err(Error::db(&db_path))?,
            1..=SCHEMA_VERSION => {}
            found => {
                return Err(Error::SchemaVersion {
                    path: db_path,
                    found,
                    expected: SCHEMA_VERSION,
                });
            }
        }
        bring_up_to_date(&conn, &db_path, version)?;
        Ok(FolderDb {
            conn,
            album_dir: album_dir.to_path_buf(),
            db_path,
        })
    }

    /// What took each photo that says so, sorted by name.
    pub fn how_taken(&self) -> Result<Vec<(String, HowTaken)>> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT stem, camera, lens, focal_length, aperture, exposure_time, iso, flash
                 FROM how_taken JOIN photos ON photos.id = photo_id ORDER BY stem",
            )
            .map_err(Error::db(&self.db_path))?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    HowTaken {
                        camera: row.get(1)?,
                        lens: row.get(2)?,
                        focal_length: row.get(3)?,
                        aperture: row.get(4)?,
                        exposure_time: row.get(5)?,
                        iso: row.get(6)?,
                        flash_fired: row.get(7)?,
                    },
                ))
            })
            .map_err(Error::db(&self.db_path))?;
        rows.collect::<rusqlite::Result<_>>()
            .map_err(Error::db(&self.db_path))
    }

    /// The photos still to look at for the lens that took them: those whose
    /// file names one and no aperture, as a lens without contacts leaves it.
    pub(crate) fn lens_unlooked(&self) -> Result<Vec<String>> {
        self.conn
            .prepare(
                "SELECT stem FROM photos JOIN how_taken h ON h.photo_id = id
                 WHERE h.lens IS NOT NULL AND h.aperture IS NULL
                   AND id NOT IN (SELECT photo_id FROM lens_looked)
                 ORDER BY stem",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| row.get(0))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// Whether the faces of the album were all looked for before they could
    /// tell of the lenses, so that nothing else would have them looked at.
    pub fn only_lens_unlooked(&self) -> Result<bool> {
        Ok(self.faces_unlooked()?.is_empty() && !self.lens_unlooked()?.is_empty())
    }

    /// What the faces of the photos looked at for their lens tell of it, by
    /// the name of the photo.
    pub(crate) fn lens_looks(&self) -> Result<HashMap<String, Look>> {
        self.conn
            .prepare(
                "SELECT stem, squeezed, face_on_film FROM lens_looked
                 JOIN photos ON photos.id = photo_id",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| {
                        let look = Look {
                            squeezed: row.get(1)?,
                            face_on_film: row.get(2)?,
                        };
                        Ok((row.get(0)?, look))
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    pub(crate) fn set_lens_look(&self, stem: &str, look: &Look) -> Result<()> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO lens_looked (photo_id, squeezed, face_on_film)
                 SELECT id, ?2, ?3 FROM photos WHERE stem = ?1",
                params![stem, look.squeezed, look.face_on_film],
            )
            .map(|_| ())
            .map_err(Error::db(&self.db_path))
    }

    /// Keeps what took a photo, unless that is already kept or there is
    /// nothing to keep: the files of one photo say the same.
    pub(crate) fn keep_how_taken(&mut self, stem: &str, taken: &HowTaken) -> Result<()> {
        if *taken == HowTaken::default() {
            return Ok(());
        }
        self.conn
            .execute(
                "INSERT OR IGNORE INTO how_taken
                     (photo_id, camera, lens, focal_length, aperture, exposure_time, iso, flash)
                 SELECT id, ?2, ?3, ?4, ?5, ?6, ?7, ?8 FROM photos WHERE stem = ?1",
                params![
                    stem,
                    taken.camera,
                    taken.lens,
                    taken.focal_length,
                    taken.aperture,
                    taken.exposure_time,
                    taken.iso,
                    taken.flash_fired,
                ],
            )
            .map_err(Error::db(&self.db_path))?;
        Ok(())
    }

    /// Whether every photo of the album was asked what took it.
    pub fn how_taken_was_read(&self) -> Result<bool> {
        self.conn
            .query_row(
                "SELECT count(*) FROM done_once WHERE what = ?1",
                [HOW_TAKEN_READ],
                |row| row.get(0),
            )
            .map_err(Error::db(&self.db_path))
    }

    /// Reads what took them in the files of the photos that do not say it
    /// yet, once for the album: those imported before this was kept. A
    /// photo imported since was asked then. Returns how many photos now
    /// say what took them, for the master to read the album again; nothing
    /// is read once `cancel` is set, and the album is then read again the
    /// next time.
    pub fn catch_up_how_taken(&mut self, cancel: &AtomicBool) -> Result<usize> {
        if self.how_taken_was_read()? {
            return Ok(0);
        }
        let known: Vec<String> = self
            .how_taken()?
            .into_iter()
            .map(|(stem, _)| stem)
            .collect();
        let mut found = 0;
        for photo in self.files_by_photo()? {
            if cancel.load(Ordering::Relaxed) {
                return Ok(found);
            }
            if known.contains(&photo[0].stem) {
                continue;
            }
            for file in &photo {
                if self.note_how_taken(file)?.is_some() {
                    found += 1;
                    break;
                }
            }
        }
        self.conn
            .execute("INSERT INTO done_once VALUES (?1)", [HOW_TAKEN_READ])
            .map_err(Error::db(&self.db_path))?;
        Ok(found)
    }

    /// Reads in a file of the album what took its photo, keeps it, and
    /// returns it when the file says something.
    pub(crate) fn note_how_taken(&mut self, file: &FileRecord) -> Result<Option<HowTaken>> {
        let taken = how_taken_in(&self.album_dir, file)?;
        self.keep_how_taken(&file.stem, &taken)?;
        Ok((taken != HowTaken::default()).then_some(taken))
    }

    /// Since when each file is where it is, sorted by name: since it was
    /// imported, moved or put back there, or since its album was last
    /// renamed or reshaped. Empty for a file that was there before this
    /// was kept. Of the same photo found at two places on two copies of a
    /// drive, the one placed last is where it belongs.
    pub fn placed(&self) -> Result<Vec<(String, String)>> {
        self.conn
            .prepare("SELECT name, placed_at FROM files ORDER BY name")
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// Says of every file of the folder that it is where it is since now:
    /// the folder was renamed or moved, with all it holds.
    pub(crate) fn placed_now(&self) -> Result<()> {
        self.conn
            .execute("UPDATE files SET placed_at = ?1", [now_utc()])
            .map(|_| ())
            .map_err(Error::db(&self.db_path))
    }

    /// The files that left the album and did not come back, sorted by
    /// name: the name each had, its checksum, and when it left.
    pub fn gone(&self) -> Result<Vec<Gone>> {
        self.conn
            .prepare("SELECT name, sha256, at FROM gone ORDER BY name, sha256")
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| {
                        Ok(Gone {
                            name: row.get(0)?,
                            sha256: row.get(1)?,
                            at: row.get(2)?,
                        })
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// When each kind of thing said of a photo last changed, for the
    /// photos and the kinds that did, sorted by photo then by kind.
    pub fn changed(&self) -> Result<Vec<(String, Said, String)>> {
        self.said_since(
            "SELECT p.stem, c.kind, c.at FROM changed c JOIN photos p ON p.id = c.photo_id
             ORDER BY p.stem, c.kind",
        )
    }

    /// The same, with what was said before its time was kept: since an empty
    /// time, which comes before any other.
    pub(crate) fn said(&self) -> Result<Vec<(String, Said, String)>> {
        self.said_since(
            "WITH said (photo_id, kind) AS (
                 SELECT photo_id, 'annotations' FROM annotations
                 WHERE stars <> 0 OR label <> '' OR title <> '' OR caption <> ''
                    OR lens <> '' OR focal_tenths IS NOT NULL
                 UNION SELECT photo_id, 'annotations' FROM keywords
                 UNION SELECT photo_id, 'faces' FROM faces
                 WHERE person <> '' OR refused <> '' OR ignored
                 UNION SELECT id, 'mark' FROM photos WHERE marked
                 UNION SELECT id, 'position' FROM photos WHERE position_origin <> 'photo'
                 UNION SELECT photo_id, kind FROM changed)
             SELECT p.stem, s.kind, coalesce(c.at, '')
             FROM said s JOIN photos p ON p.id = s.photo_id
             LEFT JOIN changed c ON c.photo_id = s.photo_id AND c.kind = s.kind
             ORDER BY p.stem, s.kind",
        )
    }

    /// When the last thing said of the album or of its photos changed; `None`
    /// when nothing was.
    pub(crate) fn last_said(&self) -> Result<Option<String>> {
        self.conn
            .query_row(
                "SELECT max(at) FROM (SELECT at FROM changed UNION ALL SELECT at FROM album_said)",
                [],
                |row| row.get(0),
            )
            .map_err(Error::db(&self.db_path))
    }

    fn said_since(&self, sql: &str) -> Result<Vec<(String, Said, String)>> {
        self.conn
            .prepare(sql)
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| {
                        Ok((row.get(0)?, row.get::<_, String>(1)?, row.get(2)?))
                    })
                    .and_then(|rows| {
                        rows.collect::<rusqlite::Result<Vec<(String, String, String)>>>()
                    })
            })
            .map_err(Error::db(&self.db_path))?
            .into_iter()
            .map(|(stem, kind, at)| match Said::parse(&kind) {
                Some(kind) => Ok((stem, kind, at)),
                None => Err(Error::Changed {
                    path: self.db_path.clone(),
                    kind,
                }),
            })
            .collect()
    }

    /// What is said of each photo that has an XMP file, sorted by name.
    pub fn annotations(&self) -> Result<Vec<Annotated>> {
        self.annotations_among(None)
    }

    /// What is said of the photo `only`, or of all.
    fn annotations_among(&self, only: Option<&str>) -> Result<Vec<Annotated>> {
        let db_path = &self.db_path;
        let among = match only {
            Some(_) => "WHERE p.stem = ?1",
            None => "",
        };
        let mut statement = self
            .conn
            .prepare(&format!(
                "SELECT p.id, p.stem, a.stars, a.label, a.title, a.caption,
                        a.sidecar_size, a.sidecar_mtime, a.lens, a.focal_tenths
                 FROM annotations a JOIN photos p ON p.id = a.photo_id {among} ORDER BY p.stem"
            ))
            .map_err(Error::db(db_path))?;
        let rows: Vec<(i64, Annotated, String)> = statement
            .query_map(rusqlite::params_from_iter(only), |row| {
                Ok((
                    row.get(0)?,
                    Annotated {
                        stem: row.get(1)?,
                        annotations: Annotations {
                            stars: row.get(2)?,
                            title: row.get(4)?,
                            caption: row.get(5)?,
                            lens: said_lens(row, 8)?,
                            ..Annotations::default()
                        },
                        sidecar: (row.get(6)?, row.get(7)?),
                    },
                    row.get(3)?,
                ))
            })
            .and_then(|rows| rows.collect())
            .map_err(Error::db(db_path))?;
        let mut words = self
            .conn
            .prepare("SELECT word FROM keywords WHERE photo_id = ?1 ORDER BY rank")
            .map_err(Error::db(db_path))?;
        let mut all = Vec::new();
        for (id, mut annotated, label) in rows {
            // No label is kept as an empty text.
            annotated.annotations.label = match label.as_str() {
                "" => None,
                name => Some(Label::parse(name).ok_or_else(|| Error::BadValue {
                    path: db_path.clone(),
                    value: label.clone(),
                })?),
            };
            annotated.annotations.keywords = words
                .query_map([id], |row| row.get(0))
                .and_then(|rows| rows.collect())
                .map_err(Error::db(db_path))?;
            annotated.annotations.people = self.people_of(&annotated.stem)?;
            all.push(annotated);
        }
        Ok(all)
    }

    /// The photos still to measure, or measured in an earlier way.
    pub fn unmeasured(&self) -> Result<Vec<String>> {
        self.conn
            .prepare(
                "SELECT stem FROM photos WHERE id NOT IN
                     (SELECT photo_id FROM measures WHERE version = ?1) ORDER BY stem",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([quality::VERSION], |row| row.get(0))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// The photos whose eyes were measured before where they are was kept,
    /// sorted by name.
    pub fn faces_not_placed(&self) -> Result<Vec<String>> {
        self.conn
            .prepare(
                "SELECT stem FROM photos WHERE id IN
                     (SELECT photo_id FROM measures
                      WHERE eyes_sharpness IS NOT NULL AND face_parts IS NULL)
                 ORDER BY stem",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| row.get(0))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// Keeps that where the eyes of a photo are cannot be told: its picture
    /// can no longer be read. What was measured of them stays.
    pub fn leave_faces_not_placed(&self, stem: &str) -> Result<()> {
        self.conn
            .execute(
                "UPDATE measures SET face_parts = ''
                 WHERE photo_id = (SELECT id FROM photos WHERE stem = ?1)",
                [stem],
            )
            .map(|_| ())
            .map_err(Error::db(&self.db_path))
    }

    /// The photos whose faces were not looked for yet, or were before where
    /// their eyes are was kept, sorted by name.
    pub fn faces_unlooked(&self) -> Result<Vec<String>> {
        self.conn
            .prepare(
                "SELECT stem FROM photos WHERE id NOT IN (SELECT photo_id FROM faces_looked)
                     OR id IN (SELECT photo_id FROM measures
                               WHERE eyes_sharpness IS NOT NULL AND face_parts IS NULL)
                 ORDER BY stem",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| row.get(0))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// Keeps what was measured of the main face of a photo that has
    /// measures, in place of what they said of it: its faces were looked
    /// for after it was measured.
    pub fn set_main_face(
        &self,
        stem: &str,
        face: Option<&FaceMeasures>,
        parts: &[FacePart],
    ) -> Result<()> {
        self.conn
            .execute(
                "UPDATE measures SET eyes_sharpness = ?2, eyes_open = ?3, smile = ?4,
                                     face_parts = ?5
                 WHERE sharpness IS NOT NULL
                   AND photo_id = (SELECT id FROM photos WHERE stem = ?1)",
                params![
                    stem,
                    face.map(|face| face.eyes_sharpness),
                    face.map(|face| face.eyes_open),
                    face.map(|face| face.smile),
                    parts_to_text(parts),
                ],
            )
            .map(|_| ())
            .map_err(Error::db(&self.db_path))
    }

    /// Keeps what was measured of a photo; `None` for a photo looked at
    /// that has nothing to measure.
    pub fn set_measures(&self, stem: &str, measures: Option<&Measures>) -> Result<()> {
        let face = measures.and_then(|measures| measures.face);
        let changed = self
            .conn
            .execute(
                "INSERT OR REPLACE INTO measures
                     (photo_id, version, sharpness, sharpest_areas, blown, crushed,
                      brightness, contrast, fingerprint, eyes_sharpness, eyes_open, smile,
                      grain, leans, face_parts)
                 SELECT id, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15
                 FROM photos WHERE stem = ?1",
                params![
                    stem,
                    quality::VERSION,
                    measures.map(|m| m.sharpness),
                    measures.map(|m| m.sharpest_areas),
                    measures.map(|m| m.blown),
                    measures.map(|m| m.crushed),
                    measures.map(|m| m.brightness),
                    measures.map(|m| m.contrast),
                    measures.map(|m| m.fingerprint.as_slice()),
                    face.map(|face| face.eyes_sharpness),
                    face.map(|face| face.eyes_open),
                    face.map(|face| face.smile),
                    measures.and_then(|m| m.grain),
                    measures.and_then(|m| m.leans),
                    measures.map(|m| parts_to_text(&m.face_parts)),
                ],
            )
            .map_err(Error::db(&self.db_path))?;
        if changed == 0 {
            return Err(Error::NoSuchPhoto {
                album: self.album_dir.clone(),
                stem: stem.to_string(),
            });
        }
        Ok(())
    }

    /// The files of each photo together, the one to look at first: its
    /// JPEG, then its HEIF, then its raw file.
    pub fn files_by_photo(&self) -> Result<Vec<Vec<FileRecord>>> {
        let mut files = self.files()?;
        files.sort_by_key(|file| (file.stem.to_lowercase(), file.kind.rank()));
        Ok(files
            .chunk_by(|a, b| a.stem.to_lowercase() == b.stem.to_lowercase())
            .map(<[FileRecord]>::to_vec)
            .collect())
    }

    /// The names of the photos of the album, sorted.
    pub fn photo_stems(&self) -> Result<Vec<String>> {
        self.conn
            .prepare("SELECT stem FROM photos ORDER BY stem")
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| row.get(0))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// What a model wrote of each photo one was asked about, sorted by
    /// name.
    pub fn described(&self) -> Result<Vec<(String, Described)>> {
        self.conn
            .prepare(
                "SELECT p.stem, d.model, d.caption, d.keywords, d.title
                 FROM described d JOIN photos p ON p.id = d.photo_id ORDER BY p.stem",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| {
                        let keywords: String = row.get(3)?;
                        Ok((
                            row.get(0)?,
                            Described {
                                model: row.get(1)?,
                                caption: row.get(2)?,
                                keywords: keywords.lines().map(str::to_string).collect(),
                                title: row.get(4)?,
                            },
                        ))
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    pub fn described_of(&self, stem: &str) -> Result<Option<Described>> {
        Ok(self
            .described()?
            .into_iter()
            .find(|(described, _)| described.eq_ignore_ascii_case(stem))
            .map(|(_, described)| described))
    }

    /// Records what a model wrote of a photo, in place of what one had.
    pub fn set_described(&self, stem: &str, wrote: &Described) -> Result<()> {
        let changed = self
            .conn
            .execute(
                "INSERT OR REPLACE INTO described (photo_id, model, caption, keywords, title)
                 SELECT id, ?2, ?3, ?4, ?5 FROM photos WHERE stem = ?1",
                params![
                    stem,
                    wrote.model,
                    wrote.caption,
                    wrote.keywords.join("\n"),
                    wrote.title
                ],
            )
            .map_err(Error::db(&self.db_path))?;
        if changed == 0 {
            return Err(Error::NoSuchPhoto {
                album: self.album_dir.clone(),
                stem: stem.to_string(),
            });
        }
        Ok(())
    }

    /// The photos whose text was not read yet, or was in an earlier way,
    /// sorted by name.
    pub fn text_unread(&self) -> Result<Vec<String>> {
        self.conn
            .prepare(
                "SELECT stem FROM photos WHERE id NOT IN
                     (SELECT photo_id FROM written WHERE version = ?1) ORDER BY stem",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([written::VERSION], |row| row.get(0))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// The lines of text read on each photo on which something is written,
    /// sorted by name.
    pub fn text(&self) -> Result<Vec<(String, Vec<String>)>> {
        self.conn
            .prepare(
                "SELECT p.stem, w.lines FROM written w JOIN photos p ON p.id = w.photo_id
                 WHERE w.lines <> '' ORDER BY p.stem",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| {
                        let lines: String = row.get(1)?;
                        Ok((row.get(0)?, lines.lines().map(str::to_string).collect()))
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// Keeps the lines of text read on a photo, none when nothing is written
    /// on it.
    pub fn set_text(&self, stem: &str, lines: &[String]) -> Result<()> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO written (photo_id, version, lines)
                 SELECT id, ?2, ?3 FROM photos WHERE stem = ?1",
                params![stem, written::VERSION, lines.join("\n")],
            )
            .map(|_| ())
            .map_err(Error::db(&self.db_path))
    }

    /// Forgets the text read on a photo.
    pub fn forget_text(&self, stem: &str) -> Result<()> {
        self.forget("written", stem)
    }

    /// Forgets that a model was asked about a photo.
    pub fn forget_described(&self, stem: &str) -> Result<()> {
        self.forget("described", stem)
    }

    /// Forgets what was measured of a photo.
    pub fn forget_measures(&self, stem: &str) -> Result<()> {
        self.forget("measures", stem)
    }

    /// Forgets what was proposed for the page of a photo on Commons.
    pub fn forget_commons_fields(&self, stem: &str) -> Result<()> {
        self.forget("commons_fields", stem)
    }

    fn forget(&self, table: &str, stem: &str) -> Result<()> {
        self.conn
            .execute(
                &format!(
                    "DELETE FROM {table} WHERE photo_id = (SELECT id FROM photos WHERE stem = ?1)"
                ),
                [stem],
            )
            .map(|_| ())
            .map_err(Error::db(&self.db_path))
    }

    /// Forgets that the faces of a photo were looked for, and those the
    /// user said nothing of: a face they named, refused a name to or set
    /// aside is theirs, and stays, to be found again where it is.
    pub fn forget_faces(&mut self, stem: &str) -> Result<()> {
        let db_path = &self.db_path;
        let tx = self.conn.savepoint().map_err(Error::db(db_path))?;
        let id: Option<i64> = tx
            .query_row("SELECT id FROM photos WHERE stem = ?1", [stem], |row| {
                row.get(0)
            })
            .optional()
            .map_err(Error::db(db_path))?;
        let Some(id) = id else {
            return Err(Error::NoSuchPhoto {
                album: self.album_dir.clone(),
                stem: stem.to_string(),
            });
        };
        tx.execute_batch(&format!(
            "DELETE FROM faces
                 WHERE photo_id = {id} AND person = '' AND refused = '' AND NOT ignored;
             DELETE FROM faces_looked WHERE photo_id = {id};
             UPDATE measures SET eyes_sharpness = NULL, eyes_open = NULL, smile = NULL,
                                 face_parts = NULL
                 WHERE photo_id = {id};"
        ))
        .map_err(Error::db(db_path))?;
        // The faces left are told by their place among them: they close
        // ranks, the first one first, so that none takes a place in use.
        let ranks: Vec<i64> = tx
            .prepare("SELECT rank FROM faces WHERE photo_id = ?1 ORDER BY rank")
            .and_then(|mut statement| {
                statement
                    .query_map([id], |row| row.get(0))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(db_path))?;
        for (place, rank) in ranks.into_iter().enumerate() {
            tx.execute(
                "UPDATE faces SET rank = ?3 WHERE photo_id = ?1 AND rank = ?2",
                params![id, rank, place as i64],
            )
            .map_err(Error::db(db_path))?;
        }
        tx.commit().map_err(Error::db(db_path))
    }

    /// Where the photos of the album were published, sorted by name then
    /// by service, the latest address of each service first.
    pub fn published(&self) -> Result<Vec<(String, Published)>> {
        self.conn
            .prepare(
                "SELECT p.stem, d.service, d.at, d.link, d.code
                 FROM published d JOIN photos p ON p.id = d.photo_id
                 ORDER BY p.stem, d.service, d.at DESC, d.rowid DESC",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| {
                        Ok((
                            row.get(0)?,
                            Published {
                                service: row.get(1)?,
                                at: row.get(2)?,
                                link: row.get(3)?,
                                code: row.get(4)?,
                            },
                        ))
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// Records where a photo was published, beside the other addresses it
    /// has; one already known takes the new date.
    pub fn set_published(&self, stem: &str, published: &Published) -> Result<()> {
        let changed = self
            .conn
            .execute(
                "INSERT OR REPLACE INTO published (photo_id, service, at, link, code)
                 SELECT id, ?2, ?3, ?4, ?5 FROM photos WHERE stem = ?1",
                params![
                    stem,
                    published.service,
                    published.at,
                    published.link,
                    published.code
                ],
            )
            .map_err(Error::db(&self.db_path))?;
        if changed == 0 {
            return Err(Error::NoSuchPhoto {
                album: self.album_dir.clone(),
                stem: stem.to_string(),
            });
        }
        Ok(())
    }

    /// What was proposed for the pages of the photos on Commons, sorted by
    /// name.
    pub fn commons_fields(&self) -> Result<Vec<(String, Proposed)>> {
        let kept: Vec<(String, String, String)> = self
            .conn
            .prepare(
                "SELECT p.stem, c.model, c.fields
                 FROM commons_fields c JOIN photos p ON p.id = c.photo_id ORDER BY p.stem",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))?;
        kept.into_iter()
            .map(
                |(stem, model, text)| match Proposed::from_text(model, &text) {
                    Some(fields) => Ok((stem, fields)),
                    None => Err(Error::BadValue {
                        path: self.db_path.clone(),
                        value: text,
                    }),
                },
            )
            .collect()
    }

    pub fn set_commons_fields(&self, stem: &str, fields: &Proposed) -> Result<()> {
        let changed = self
            .conn
            .execute(
                "INSERT OR REPLACE INTO commons_fields (photo_id, model, fields)
                 SELECT id, ?2, ?3 FROM photos WHERE stem = ?1",
                params![stem, fields.model, fields.to_text()],
            )
            .map_err(Error::db(&self.db_path))?;
        if changed == 0 {
            return Err(Error::NoSuchPhoto {
                album: self.album_dir.clone(),
                stem: stem.to_string(),
            });
        }
        Ok(())
    }

    /// Whether a model is to propose the fields of Commons for the photos of
    /// this album.
    pub fn is_for_commons(&self) -> Result<bool> {
        self.conn
            .query_row(
                "SELECT count(*) FROM album_said WHERE what = ?1 AND said",
                [IS_FOR_COMMONS],
                |row| row.get(0),
            )
            .map_err(Error::db(&self.db_path))
    }

    pub fn set_for_commons(&self, said: bool) -> Result<()> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO album_said (what, said, at) VALUES (?1, ?2, ?3)",
                params![IS_FOR_COMMONS, said, now_utc()],
            )
            .map(|_| ())
            .map_err(Error::db(&self.db_path))
    }

    /// The photos whose caption or keywords are still as a model wrote
    /// them, with the name of the model, sorted by name.
    pub fn described_by(&self) -> Result<Vec<(String, String)>> {
        let annotated = self.annotations()?;
        Ok(self
            .described()?
            .into_iter()
            .filter(|(stem, described)| {
                annotated
                    .iter()
                    .any(|photo| photo.stem == *stem && described.shows_in(&photo.annotations))
            })
            .map(|(stem, described)| (stem, described.model))
            .collect())
    }

    /// Records the clear faces of a photo, in place of those it had, and
    /// that its faces were looked for. A face found where one was keeps
    /// what the user said of it: a photo looked at again finds its faces
    /// again, not always in the same order.
    pub fn set_faces(&mut self, stem: &str, faces: &[ClearFace]) -> Result<()> {
        let before = self
            .faces()?
            .into_iter()
            .find(|(known, _)| known == stem)
            .map(|(_, faces)| faces)
            .unwrap_or_default();
        let db_path = &self.db_path;
        let tx = self.conn.savepoint().map_err(Error::db(db_path))?;
        let id: Option<i64> = tx
            .query_row("SELECT id FROM photos WHERE stem = ?1", [stem], |row| {
                row.get(0)
            })
            .optional()
            .map_err(Error::db(db_path))?;
        let Some(id) = id else {
            return Err(Error::NoSuchPhoto {
                album: self.album_dir.clone(),
                stem: stem.to_string(),
            });
        };
        tx.execute("DELETE FROM faces WHERE photo_id = ?1", [id])
            .map_err(Error::db(db_path))?;
        tx.execute("INSERT OR IGNORE INTO faces_looked VALUES (?1)", [id])
            .map_err(Error::db(db_path))?;
        for (rank, face) in faces.iter().enumerate() {
            // The same face: its nose is within half a face of where it was.
            let said = before.iter().find(|before| {
                (before.x - face.x).hypot(before.y - face.y) < face.width.max(before.width) / 2.0
            });
            tx.execute(
                "INSERT INTO faces
                     (photo_id, rank, x, y, width, signature, picture, person, refused, ignored)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    id,
                    rank as i64,
                    face.x,
                    face.y,
                    face.width,
                    signature_bytes(&face.signature),
                    face.picture,
                    said.map_or("", |said| said.person.as_str()),
                    said.map(|said| said.refused.join("\n")).unwrap_or_default(),
                    said.is_some_and(|said| said.ignored),
                ],
            )
            .map_err(Error::db(db_path))?;
        }
        tx.commit().map_err(Error::db(db_path))
    }

    /// The clear faces of each photo that has some, sorted by name, the
    /// largest face first.
    pub fn faces(&self) -> Result<Vec<(String, Vec<KeptFace>)>> {
        type Read = (String, f64, f64, f64, Vec<u8>, String, String, bool);
        let read: Vec<Read> = self
            .conn
            .prepare(
                "SELECT p.stem, f.x, f.y, f.width, f.signature, f.person, f.refused, f.ignored
                 FROM faces f JOIN photos p ON p.id = f.photo_id ORDER BY p.stem, f.rank",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                            row.get(5)?,
                            row.get(6)?,
                            row.get(7)?,
                        ))
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))?;
        let mut by_photo: Vec<(String, Vec<KeptFace>)> = Vec::new();
        for (stem, x, y, width, bytes, person, refused, ignored) in read {
            let signature = signature_from(&bytes).ok_or_else(|| Error::BadValue {
                path: self.db_path.clone(),
                value: format!("a face signature of {} bytes", bytes.len()),
            })?;
            let face = KeptFace {
                x,
                y,
                width,
                signature,
                person,
                refused: refused.lines().map(str::to_string).collect(),
                ignored,
            };
            match by_photo.last_mut() {
                Some((known, faces)) if *known == stem => faces.push(face),
                _ => by_photo.push((stem, vec![face])),
            }
        }
        Ok(by_photo)
    }

    /// The small picture of a face of a photo, as a JPEG; `None` when
    /// the photo has no such face.
    pub fn face_picture(&self, stem: &str, rank: usize) -> Result<Option<Vec<u8>>> {
        self.conn
            .query_row(
                "SELECT f.picture FROM faces f JOIN photos p ON p.id = f.photo_id
                 WHERE p.stem = ?1 AND f.rank = ?2",
                params![stem, rank as i64],
                |row| row.get(0),
            )
            .optional()
            .map_err(Error::db(&self.db_path))
    }

    /// Changes what the user said of a face of a photo.
    pub fn say_of_face(&self, stem: &str, rank: usize, said: &SaidOfFace) -> Result<()> {
        // That face alone: an album may hold thousands, and many are told
        // of one after the other.
        let face = self
            .conn
            .query_row(
                "SELECT f.person, f.refused, f.ignored
                 FROM faces f JOIN photos p ON p.id = f.photo_id
                 WHERE p.stem = ?1 AND f.rank = ?2",
                params![stem, rank as i64],
                |row| {
                    Ok(SaidBefore {
                        person: row.get(0)?,
                        refused: row
                            .get::<_, String>(1)?
                            .lines()
                            .map(str::to_string)
                            .collect(),
                        ignored: row.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(Error::db(&self.db_path))?;
        let Some(mut face) = face else {
            return Err(Error::NoSuchPhoto {
                album: self.album_dir.clone(),
                stem: format!("{stem}, face {rank}"),
            });
        };
        let before = (face.person.clone(), face.refused.clone(), face.ignored);
        match said {
            SaidOfFace::Is(person) => {
                face.person = person.trim().to_string();
                face.refused.retain(|refused| *refused != face.person);
                face.ignored = false;
            }
            SaidOfFace::IsNot(person) => {
                if face.person == *person {
                    face.person.clear();
                }
                if !face.refused.contains(person) {
                    face.refused.push(person.clone());
                }
            }
            SaidOfFace::SetAside(aside) => face.ignored = *aside,
        }
        self.conn
            .execute(
                "UPDATE faces SET person = ?3, refused = ?4, ignored = ?5
                 WHERE rank = ?2 AND photo_id = (SELECT id FROM photos WHERE stem = ?1)",
                params![
                    stem,
                    rank as i64,
                    face.person,
                    face.refused.join("\n"),
                    face.ignored
                ],
            )
            .map_err(Error::db(&self.db_path))?;
        // Saying again what was said is no change.
        if before != (face.person, face.refused, face.ignored) {
            touch(&self.conn, stem, Said::Faces).map_err(Error::db(&self.db_path))?;
        }
        Ok(())
    }

    /// Has the faces that were said not to be of a person say it of that
    /// person under another name.
    pub fn rename_refused(&self, person: &str, new_name: &str) -> Result<()> {
        for (stem, faces) in self.faces()? {
            for (rank, face) in faces.iter().enumerate() {
                if !face.refused.iter().any(|refused| refused == person) {
                    continue;
                }
                let mut refused: Vec<&str> = Vec::new();
                for name in &face.refused {
                    let name = if name == person { new_name } else { name };
                    if !refused.contains(&name) {
                        refused.push(name);
                    }
                }
                self.conn
                    .execute(
                        "UPDATE faces SET refused = ?3
                         WHERE rank = ?2 AND photo_id = (SELECT id FROM photos WHERE stem = ?1)",
                        params![stem, rank as i64, refused.join("\n")],
                    )
                    .map_err(Error::db(&self.db_path))?;
                touch(&self.conn, &stem, Said::Faces).map_err(Error::db(&self.db_path))?;
            }
        }
        Ok(())
    }

    /// What was measured of each photo that has measures, sorted by name.
    pub fn measures(&self) -> Result<Vec<(String, Measures)>> {
        self.conn
            .prepare(&format!(
                "SELECT p.stem, {MEASURED}
                 FROM measures m JOIN photos p ON p.id = m.photo_id
                 WHERE m.version = ?1 AND m.fingerprint IS NOT NULL ORDER BY p.stem"
            ))
            .and_then(|mut statement| {
                statement
                    .query_map([quality::VERSION], |row| {
                        Ok((row.get(0)?, measures_of(row, 1)?))
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// What is said of one photo: nothing when it has no XMP file.
    pub fn annotations_of(&self, stem: &str) -> Result<Annotations> {
        Ok(self
            .annotations_among(Some(stem))?
            .pop()
            .map(|annotated| annotated.annotations)
            .unwrap_or_default())
    }

    /// The people a photo shows: the names given to its faces, those set
    /// aside left out, each once, the largest face first.
    pub fn people_of(&self, stem: &str) -> Result<Vec<String>> {
        let mut people: Vec<String> = self
            .conn
            .prepare(
                "SELECT f.person FROM faces f JOIN photos p ON p.id = f.photo_id
                 WHERE p.stem = ?1 AND f.person <> '' AND NOT f.ignored
                 ORDER BY f.rank",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([stem], |row| row.get(0))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))?;
        let mut seen = Vec::new();
        people.retain(|person| {
            let new = !seen.contains(person);
            seen.push(person.clone());
            new
        });
        Ok(people)
    }

    /// Makes the XMP file of a photo name the people its faces were given
    /// the names of, and nobody else. The rest of the file is taken as it
    /// is on the drive, were it changed since it was last read.
    pub fn name_people_in_sidecar(&mut self, stem: &str) -> Result<()> {
        let people = self.people_of(stem)?;
        let path = self.album_dir.join(sidecar_name(stem));
        let mut said = read_sidecar(&path)?.unwrap_or_default();
        if said.people == people {
            return Ok(());
        }
        said.people = people;
        write_sidecar(&path, &said)?;
        self.take_sidecar(stem)
    }

    /// Reads the XMP file of a photo again and keeps a copy of what it
    /// says, or forgets what was kept when the file is gone.
    pub fn take_sidecar(&mut self, stem: &str) -> Result<()> {
        let path = self.album_dir.join(sidecar_name(stem));
        let read = read_sidecar(&path)?;
        let db_path = &self.db_path;
        let tx = self.conn.savepoint().map_err(Error::db(db_path))?;
        let id: Option<i64> = tx
            .query_row("SELECT id FROM photos WHERE stem = ?1", [stem], |row| {
                row.get(0)
            })
            .optional()
            .map_err(Error::db(db_path))?;
        let Some(id) = id else {
            return Err(Error::NoSuchPhoto {
                album: self.album_dir.clone(),
                stem: stem.to_string(),
            });
        };
        // What was kept, to tell whether the file says something else: a
        // file written again with the same things is no change.
        let kept: (u8, String, String, String, Option<SaidLens>) = tx
            .query_row(
                "SELECT stars, label, title, caption, lens, focal_tenths
                 FROM annotations WHERE photo_id = ?1",
                [id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        said_lens(row, 4)?,
                    ))
                },
            )
            .optional()
            .map_err(Error::db(db_path))?
            .unwrap_or_default();
        let kept_words: Vec<String> = tx
            .prepare("SELECT word FROM keywords WHERE photo_id = ?1 ORDER BY rank")
            .and_then(|mut statement| {
                statement
                    .query_map([id], |row| row.get(0))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(db_path))?;
        let says = read.as_ref().map_or_else(Default::default, |said| {
            (
                (
                    said.stars,
                    said.label.map_or("", Label::as_str).to_string(),
                    said.title.clone(),
                    said.caption.clone(),
                    said.lens.clone(),
                ),
                said.keywords.clone(),
            )
        });
        // The lens may be one that squeezes: the small picture of the photo is
        // to be made again.
        if says.0.4 != kept.4 {
            ThumbStore::open_or_create(&self.album_dir)?.remove(stem)?;
        }
        if says != (kept, kept_words) {
            touch(&tx, stem, Said::Annotations).map_err(Error::db(db_path))?;
        }
        tx.execute("DELETE FROM keywords WHERE photo_id = ?1", [id])
            .map_err(Error::db(db_path))?;
        tx.execute("DELETE FROM annotations WHERE photo_id = ?1", [id])
            .map_err(Error::db(db_path))?;
        if let Some(said) = read {
            let (size, mtime) = file_stamp(&path)?;
            tx.execute(
                "INSERT INTO annotations
                     (photo_id, stars, label, title, caption, sidecar_size, sidecar_mtime,
                      lens, focal_tenths)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    id,
                    said.stars,
                    said.label.map_or("", Label::as_str),
                    said.title,
                    said.caption,
                    size,
                    mtime,
                    lens_columns(&said).0,
                    lens_columns(&said).1,
                ],
            )
            .map_err(Error::db(db_path))?;
            for (rank, word) in said.keywords.iter().enumerate() {
                tx.execute(
                    "INSERT INTO keywords (photo_id, rank, word) VALUES (?1, ?2, ?3)",
                    params![id, rank as i64, word],
                )
                .map_err(Error::db(db_path))?;
            }
        }
        tx.commit().map_err(Error::db(db_path))
    }

    pub fn has_name(&self, name: &str) -> Result<bool> {
        self.conn
            .query_row("SELECT 1 FROM files WHERE name = ?1", [name], |_| Ok(()))
            .optional()
            .map(|found| found.is_some())
            .map_err(Error::db(&self.db_path))
    }

    pub fn insert_file(&mut self, record: &FileRecord) -> Result<()> {
        let db_path = &self.db_path;
        // A savepoint, not a transaction: it also works inside `begin`.
        let tx = self.conn.savepoint().map_err(Error::db(db_path))?;
        // Back from the trash, moved back or imported again: not gone.
        tx.execute("DELETE FROM gone WHERE sha256 = ?1", [&record.sha256])
            .map_err(Error::db(db_path))?;
        tx.execute(
            "INSERT INTO photos
                 (stem, taken_at, dated, latitude, longitude, position_origin, marked)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (stem) DO UPDATE
                 SET taken_at = excluded.taken_at, dated = excluded.dated
                 WHERE photos.dated = 0 AND excluded.dated = 1",
            params![
                record.stem,
                record.taken_at,
                record.dated,
                record.position.map(|(latitude, _)| latitude),
                record.position.map(|(_, longitude)| longitude),
                record.position_origin.as_str(),
                record.marked,
            ],
        )
        .map_err(Error::db(db_path))?;
        // One file of a photo may say where and the other not; what a file
        // says itself replaces what was borrowed, and a refusal to borrow
        // stands against borrowing only.
        tx.execute(
            "UPDATE photos SET latitude = ?2, longitude = ?3, position_origin = ?4
             WHERE stem = ?1 AND ?2 IS NOT NULL
               AND ((latitude IS NULL AND (position_origin = 'photo' OR ?4 = 'photo'))
                    OR (position_origin = 'borrowed' AND ?4 = 'photo'))",
            params![
                record.stem,
                record.position.map(|(latitude, _)| latitude),
                record.position.map(|(_, longitude)| longitude),
                record.position_origin.as_str(),
            ],
        )
        .map_err(Error::db(db_path))?;
        tx.execute(
            "INSERT INTO files
                 (photo_id, name, size, mtime, sha256, kind, imported_at, verified_at, placed_at)
             VALUES ((SELECT id FROM photos WHERE stem = ?1), ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                record.stem,
                record.name,
                record.size as i64,
                record.mtime,
                record.sha256,
                record.kind.as_str(),
                record.imported_at,
                record.verified_at,
                now_utc(),
            ],
        )
        .map_err(Error::db(db_path))?;
        tx.commit().map_err(Error::db(db_path))
    }

    /// Starts a group of changes written to the drive in one go by
    /// `commit`: many small writes are slow on a hard disk.
    pub(crate) fn begin(&self) -> Result<()> {
        self.conn
            .execute_batch("BEGIN")
            .map_err(Error::db(&self.db_path))
    }

    pub(crate) fn commit(&self) -> Result<()> {
        self.conn
            .execute_batch("COMMIT")
            .map_err(Error::db(&self.db_path))
    }

    /// Reads several things as one, unless a group of changes is open: each
    /// read alone first looks at the drive for what another computer may be
    /// writing, which on a network takes longer than the read.
    pub(crate) fn at_once<T>(&self, read: impl FnOnce() -> Result<T>) -> Result<T> {
        if !self.conn.is_autocommit() {
            return read();
        }
        self.begin()?;
        let done = read();
        self.commit()?;
        done
    }

    /// Takes a photo and its files out of the database. The files themselves
    /// are not touched.
    pub fn remove_photo(&mut self, stem: &str) -> Result<()> {
        self.take_out(stem, true)
    }

    /// [`Self::remove_photo`] for a copy that is to hold the photo no
    /// longer: it is not told as gone, and stays on the other copies.
    pub(crate) fn forget_photo(&mut self, stem: &str) -> Result<()> {
        self.take_out(stem, false)
    }

    fn take_out(&mut self, stem: &str, gone: bool) -> Result<()> {
        let db_path = &self.db_path;
        let tx = self.conn.savepoint().map_err(Error::db(db_path))?;
        tx.execute(
            "INSERT OR REPLACE INTO gone (sha256, name, at)
             SELECT sha256, name, ?2 FROM files
             WHERE ?3 AND photo_id = (SELECT id FROM photos WHERE stem = ?1)",
            params![stem, now_utc(), gone],
        )
        .map_err(Error::db(db_path))?;
        tx.execute(
            "DELETE FROM files WHERE photo_id = (SELECT id FROM photos WHERE stem = ?1)",
            [stem],
        )
        .map_err(Error::db(db_path))?;
        for table in [
            "keywords",
            "annotations",
            "measures",
            "described",
            "faces",
            "faces_looked",
            "published",
            "changed",
            "how_taken",
            "lens_looked",
            "commons_fields",
            "written",
        ] {
            tx.execute(
                &format!(
                    "DELETE FROM {table} WHERE photo_id = (SELECT id FROM photos WHERE stem = ?1)"
                ),
                [stem],
            )
            .map_err(Error::db(db_path))?;
        }
        tx.execute("DELETE FROM photos WHERE stem = ?1", [stem])
            .map_err(Error::db(db_path))?;
        tx.commit().map_err(Error::db(db_path))
    }

    /// Marks photos to be moved to the trash, or takes their mark away.
    pub fn set_marked(&mut self, stems: &[String], marked: bool) -> Result<()> {
        let db_path = &self.db_path;
        let tx = self.conn.savepoint().map_err(Error::db(db_path))?;
        for stem in stems {
            let changed = tx
                .execute(
                    "UPDATE photos SET marked = ?2 WHERE stem = ?1 AND marked <> ?2",
                    params![stem, marked],
                )
                .map_err(Error::db(db_path))?;
            if changed > 0 {
                touch(&tx, stem, Said::Mark).map_err(Error::db(db_path))?;
            }
        }
        tx.commit().map_err(Error::db(db_path))
    }

    /// Records files as being in the trash of the album since `when`.
    pub(crate) fn put_in_trash(&mut self, files: &[FileRecord], when: &str) -> Result<()> {
        let db_path = &self.db_path;
        let tx = self.conn.savepoint().map_err(Error::db(db_path))?;
        for file in files {
            tx.execute(
                "INSERT INTO trashed
                     (name, stem, size, mtime, sha256, kind, taken_at, dated, imported_at,
                      verified_at, latitude, longitude, position_origin, trashed_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    file.name,
                    file.stem,
                    file.size as i64,
                    file.mtime,
                    file.sha256,
                    file.kind.as_str(),
                    file.taken_at,
                    file.dated,
                    file.imported_at,
                    file.verified_at,
                    file.position.map(|(latitude, _)| latitude),
                    file.position.map(|(_, longitude)| longitude),
                    file.position_origin.as_str(),
                    when,
                ],
            )
            .map_err(Error::db(db_path))?;
        }
        tx.commit().map_err(Error::db(db_path))
    }

    /// Forgets the files of a photo that were in the trash of the album.
    pub(crate) fn take_from_trash(&mut self, stem: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM trashed WHERE stem = ?1", [stem])
            .map(|_| ())
            .map_err(Error::db(&self.db_path))
    }

    /// Whether the trash of the album holds a file of that name, or a photo
    /// of that name, whatever the case.
    pub(crate) fn trash_has(&self, stem: &str, name: &str) -> Result<bool> {
        self.conn
            .query_row(
                "SELECT 1 FROM trashed WHERE stem = ?1 OR name = ?2 LIMIT 1",
                [stem, name],
                |_| Ok(()),
            )
            .optional()
            .map(|found| found.is_some())
            .map_err(Error::db(&self.db_path))
    }

    /// The files in the trash of the album, sorted by name.
    pub fn trashed(&self) -> Result<Vec<TrashedFile>> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT name, stem, size, mtime, sha256, kind, taken_at, dated, imported_at,
                        verified_at, latitude, longitude, position_origin, trashed_at
                 FROM trashed ORDER BY name",
            )
            .map_err(Error::db(&self.db_path))?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    FileRecord {
                        name: row.get(0)?,
                        stem: row.get(1)?,
                        size: row.get::<_, i64>(2)? as u64,
                        mtime: row.get(3)?,
                        sha256: row.get(4)?,
                        kind: Kind::Other,
                        taken_at: row.get(6)?,
                        dated: row.get(7)?,
                        imported_at: row.get(8)?,
                        verified_at: row.get(9)?,
                        position: row
                            .get::<_, Option<f64>>(10)?
                            .zip(row.get::<_, Option<f64>>(11)?),
                        position_origin: PositionOrigin::Photo,
                        // A photo that comes back from the trash is no
                        // longer on its way there.
                        marked: false,
                    },
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(12)?,
                    row.get::<_, String>(13)?,
                ))
            })
            .map_err(Error::db(&self.db_path))?;
        let mut files = Vec::new();
        for row in rows {
            let (record, kind, origin, trashed_at) = row.map_err(Error::db(&self.db_path))?;
            files.push(TrashedFile {
                record: self.with_kind_and_origin(record, kind, origin)?,
                trashed_at,
            });
        }
        Ok(files)
    }

    /// Fills in what a record read from the database holds as text.
    fn with_kind_and_origin(
        &self,
        mut record: FileRecord,
        kind: String,
        origin: String,
    ) -> Result<FileRecord> {
        record.kind = Kind::parse(&kind).ok_or_else(|| Error::BadValue {
            path: self.db_path.clone(),
            value: kind,
        })?;
        record.position_origin = PositionOrigin::parse(&origin).ok_or_else(|| Error::BadValue {
            path: self.db_path.clone(),
            value: origin,
        })?;
        Ok(record)
    }

    /// Whether the album holds a photo of that name, whatever the case.
    pub fn has_photo(&self, stem: &str) -> Result<bool> {
        self.conn
            .query_row("SELECT 1 FROM photos WHERE stem = ?1", [stem], |_| Ok(()))
            .optional()
            .map(|found| found.is_some())
            .map_err(Error::db(&self.db_path))
    }

    /// Says where a photo of the album was taken, and where that comes from;
    /// `None` leaves it without a position.
    pub fn set_position(
        &mut self,
        stem: &str,
        position: Option<(f64, f64)>,
        origin: PositionOrigin,
    ) -> Result<()> {
        if !self.has_photo(stem)? {
            return Err(Error::NoSuchPhoto {
                album: self.album_dir.clone(),
                stem: stem.to_string(),
            });
        }
        let db_path = &self.db_path;
        let tx = self.conn.savepoint().map_err(Error::db(db_path))?;
        // Deciding again what was decided is no change.
        let changed = tx
            .execute(
                "UPDATE photos SET latitude = ?2, longitude = ?3, position_origin = ?4
                 WHERE stem = ?1
                   AND (latitude IS NOT ?2 OR longitude IS NOT ?3 OR position_origin <> ?4)",
                params![
                    stem,
                    position.map(|(latitude, _)| latitude),
                    position.map(|(_, longitude)| longitude),
                    origin.as_str(),
                ],
            )
            .map_err(Error::db(db_path))?;
        if changed > 0 {
            touch(&tx, stem, Said::Position).map_err(Error::db(db_path))?;
        }
        tx.commit().map_err(Error::db(db_path))
    }

    /// The days on which the album's photos were taken, as `2026-06-22`.
    pub fn days(&self) -> Result<Vec<String>> {
        let mut statement = self
            .conn
            .prepare("SELECT DISTINCT substr(taken_at, 1, 10) FROM photos ORDER BY 1")
            .map_err(Error::db(&self.db_path))?;
        statement
            .query_map([], |row| row.get(0))
            .and_then(|rows| rows.collect())
            .map_err(Error::db(&self.db_path))
    }

    /// Every file of the album, sorted by name.
    pub fn files(&self) -> Result<Vec<FileRecord>> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT f.name, p.stem, f.size, f.mtime, f.sha256, f.kind, p.taken_at, p.dated,
                        f.imported_at, f.verified_at, p.latitude, p.longitude,
                        p.position_origin, p.marked
                 FROM files f JOIN photos p ON p.id = f.photo_id
                 ORDER BY f.name",
            )
            .map_err(Error::db(&self.db_path))?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    FileRecord {
                        name: row.get(0)?,
                        stem: row.get(1)?,
                        size: row.get::<_, i64>(2)? as u64,
                        mtime: row.get(3)?,
                        sha256: row.get(4)?,
                        kind: Kind::Other,
                        taken_at: row.get(6)?,
                        dated: row.get(7)?,
                        imported_at: row.get(8)?,
                        verified_at: row.get(9)?,
                        position: row
                            .get::<_, Option<f64>>(10)?
                            .zip(row.get::<_, Option<f64>>(11)?),
                        position_origin: PositionOrigin::Photo,
                        marked: row.get(13)?,
                    },
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(12)?,
                ))
            })
            .map_err(Error::db(&self.db_path))?;
        let mut files = Vec::new();
        for row in rows {
            let (record, kind, origin) = row.map_err(Error::db(&self.db_path))?;
            files.push(self.with_kind_and_origin(record, kind, origin)?);
        }
        Ok(files)
    }

    /// Records that the named files were found intact at `when`.
    pub fn set_verified(&mut self, names: &[String], when: &str) -> Result<()> {
        let db_path = &self.db_path;
        let tx = self.conn.transaction().map_err(Error::db(db_path))?;
        for name in names {
            tx.execute(
                "UPDATE files SET verified_at = ?1 WHERE name = ?2",
                params![when, name],
            )
            .map_err(Error::db(db_path))?;
        }
        tx.commit().map_err(Error::db(db_path))
    }

    /// Checksum of what the album holds. Verification dates are left out: they
    /// change without the album changing. Positions, marks and what XMP files
    /// say are in: the master copies them.
    pub fn checksum(&self) -> Result<String> {
        let mut hasher = Sha256::new();
        for file in self.files()? {
            hasher.update(
                format!(
                    "{}\0{}\0{}\0{}\0{}\0{}\0{:?}\0{}{}\n",
                    file.name,
                    file.size,
                    file.mtime,
                    file.sha256,
                    file.taken_at,
                    file.dated,
                    file.position,
                    file.position_origin.as_str(),
                    // Only said of marked photos, so that an album without
                    // any keeps the checksum it had before marks existed.
                    if file.marked { "\0marked" } else { "" }
                )
                .as_bytes(),
            );
        }
        // Only said of photos that have an XMP file, so that an album
        // without any keeps the checksum it had before.
        for annotated in self.annotations()? {
            let said = &annotated.annotations;
            hasher.update(
                format!(
                    "annotations\0{}\0{}\0{}\0{}\0{}\0{}\0{:?}\n",
                    annotated.stem,
                    said.stars,
                    said.label.map_or("", Label::as_str),
                    said.title,
                    said.caption,
                    said.keywords.join("\0"),
                    annotated.sidecar,
                )
                .as_bytes(),
            );
            // The same for a photo of which no lens is said.
            if let Some(lens) = &said.lens {
                hasher.update(format!("lens\0{}\0{:?}\n", lens.name, lens.focal_tenths).as_bytes());
            }
        }
        let mut looks: Vec<_> = self.lens_looks()?.into_iter().collect();
        looks.sort_by(|a, b| a.0.cmp(&b.0));
        for (stem, look) in looks {
            hasher.update(format!("lens looked\0{stem}\0{look:?}\n").as_bytes());
        }
        for (stem, faces) in self.faces()? {
            hasher.update(format!("faces\0{stem}\0{}\n", faces.len()).as_bytes());
            for face in faces {
                hasher.update(signature_bytes(&face.signature));
                hasher.update(
                    format!(
                        "\0{}\0{}\0{}\n",
                        face.person,
                        face.refused.join("\0"),
                        face.ignored
                    )
                    .as_bytes(),
                );
            }
        }
        for (stem, model) in self.described_by()? {
            hasher.update(format!("described\0{stem}\0{model}\n").as_bytes());
        }
        for (stem, fields) in self.commons_fields()? {
            let (model, text) = (&fields.model, fields.to_text());
            hasher.update(format!("commons\0{stem}\0{model}\0{text}\n").as_bytes());
        }
        for (stem, lines) in self.text()? {
            hasher.update(format!("written\0{stem}\0{}\n", lines.join("\0")).as_bytes());
        }
        if self.is_for_commons()? {
            hasher.update(b"for commons\n");
        }
        for (stem, published) in self.published()? {
            hasher.update(
                format!(
                    "published\0{stem}\0{}\0{}\0{}\n",
                    published.service, published.at, published.link
                )
                .as_bytes(),
            );
            if let Some(code) = &published.code {
                hasher.update(format!("code\0{code}\n").as_bytes());
            }
        }
        // Only said of measured photos, for the same reason.
        for (stem, measures) in self.measures()? {
            hasher.update(format!("measures\0{stem}\0{measures:?}\n").as_bytes());
        }
        Ok(to_hex(&hasher.finalize()))
    }

    /// [`Self::take_from`] the same folder on another copy of the drive: a
    /// photo has the same name on both.
    pub(crate) fn take_from_copy(&mut self, from: &Path, said: &[(String, Said)]) -> Result<bool> {
        let theirs: HashSet<String> = FolderDb::open_read_only(from)?
            .photo_stems()?
            .into_iter()
            .collect();
        let both: Vec<SamePhoto> = self
            .photo_stems()?
            .into_iter()
            .filter(|stem| theirs.contains(stem))
            .map(|stem| SamePhoto {
                there: stem.clone(),
                here: stem,
            })
            .collect();
        self.take_from(from, &both, said)
    }

    /// Takes from the folder at `from`, of another drive, what it knows of
    /// the photos `both` hold and this one lacks: what was measured,
    /// described and published, and the faces found. Takes also each kind of
    /// thing listed in `said`, by the name the photo has here, as it is said
    /// there, with the time it is said since. Nothing is written at `from`.
    /// Tells whether anything changed here.
    pub(crate) fn take_from(
        &mut self,
        from: &Path,
        both: &[SamePhoto],
        said: &[(String, Said)],
    ) -> Result<bool> {
        let there: HashMap<&str, &str> = both
            .iter()
            .map(|photo| (photo.here.as_str(), photo.there.as_str()))
            .collect();
        // An XMP file says the annotations: it is brought, then read.
        for (stem, _) in said.iter().filter(|(_, kind)| *kind == Said::Annotations) {
            let Some(named) = there.get(stem.as_str()) else {
                continue;
            };
            let theirs = from.join(sidecar_name(named));
            let ours = self.album_dir.join(sidecar_name(stem));
            match fs::read(&theirs) {
                Ok(content) => {
                    let temporary = ours.with_extension("tmp");
                    fs::write(&temporary, content).map_err(Error::io(&temporary))?;
                    fs::rename(&temporary, &ours).map_err(Error::io(&ours))?;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    match fs::remove_file(&ours) {
                        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                            return Err(Error::io(&ours)(error));
                        }
                        _ => {}
                    }
                }
                Err(error) => return Err(Error::io(&theirs)(error)),
            }
            self.take_sidecar(stem)?;
        }
        let db_path = self.db_path.clone();
        let taken = self.beside(from, both, |tx| {
            take_worked_out(tx, &db_path)?;
            tx.execute(
                "INSERT OR REPLACE INTO album_said
                 SELECT what, said, at FROM other.album_said theirs
                 WHERE NOT EXISTS (SELECT 1 FROM main.album_said ours
                                   WHERE ours.what = theirs.what AND ours.at >= theirs.at)",
                [],
            )
            .map_err(Error::db(&db_path))?;
            for (stem, kind) in said {
                let taking = match kind {
                    // Read from its XMP file, above.
                    Said::Annotations => "",
                    Said::Mark => {
                        "UPDATE photos SET marked =
                             (SELECT o.marked FROM other.photos o
                              JOIN temp.same s ON s.there = o.stem WHERE s.here = ?1)
                         WHERE stem = ?1"
                    }
                    Said::Position => {
                        "UPDATE photos SET (latitude, longitude, position_origin) =
                             (SELECT o.latitude, o.longitude, o.position_origin
                              FROM other.photos o
                              JOIN temp.same s ON s.there = o.stem WHERE s.here = ?1)
                         WHERE stem = ?1"
                    }
                    // The faces themselves with what is said of them: found
                    // again, they do not always come in the same order.
                    Said::Faces => {
                        "DELETE FROM faces
                         WHERE photo_id = (SELECT id FROM photos WHERE stem = ?1)"
                    }
                };
                if !taking.is_empty() {
                    tx.execute(taking, [stem]).map_err(Error::db(&db_path))?;
                }
                if *kind == Said::Faces {
                    tx.execute(
                        &format!(
                            "INSERT INTO faces
                             SELECT p.id, t.rank, t.x, t.y, t.width, t.signature, t.picture,
                                    t.person, t.refused, t.ignored
                             FROM other.faces t {BOTH} WHERE s.here = ?1"
                        ),
                        [stem],
                    )
                    .map_err(Error::db(&db_path))?;
                }
                // Said since when the other copy says it, not since now.
                tx.execute(
                    "DELETE FROM changed
                     WHERE kind = ?2 AND photo_id = (SELECT id FROM photos WHERE stem = ?1)",
                    params![stem, kind.as_str()],
                )
                .map_err(Error::db(&db_path))?;
                tx.execute(
                    &format!(
                        "INSERT INTO changed
                         SELECT p.id, t.kind, t.at FROM other.changed t {BOTH}
                         WHERE s.here = ?1 AND t.kind = ?2"
                    ),
                    params![stem, kind.as_str()],
                )
                .map_err(Error::db(&db_path))?;
            }
            Ok(())
        })?;
        let changed = taken || !said.is_empty();
        if changed {
            self.write_manifest_and_state()?;
        }
        Ok(changed)
    }

    /// Takes from the folder at `from` all it knows of these photos, which
    /// were just moved here with the same names and are still told of there.
    pub(crate) fn take_known(&mut self, from: &Path, stems: &[String]) -> Result<()> {
        let both: Vec<SamePhoto> = stems
            .iter()
            .map(|stem| SamePhoto {
                there: stem.clone(),
                here: stem.clone(),
            })
            .collect();
        let db_path = self.db_path.clone();
        self.beside(from, &both, |tx| {
            take_worked_out(tx, &db_path)?;
            // Moving is not saying: it was said when it was said there.
            tx.execute_batch(&format!(
                "DELETE FROM changed WHERE photo_id IN
                     (SELECT p.id FROM photos p JOIN temp.same s ON s.here = p.stem);
                 INSERT INTO changed
                 SELECT p.id, t.kind, t.at FROM other.changed t {BOTH};"
            ))
            .map_err(Error::db(&db_path))
        })?;
        Ok(())
    }

    /// Keeps here all that the folder at `from` knows of these photos, each
    /// told by its files, in place of what was kept of them before.
    pub(crate) fn keep_known(&mut self, from: &Path, photos: &[&Vec<FileRecord>]) -> Result<()> {
        self.begin()?;
        let mut stems = Vec::new();
        for files in photos {
            self.remove_photo(&files[0].stem)?;
            for file in files.iter() {
                self.insert_file(file)?;
            }
            stems.push(files[0].stem.clone());
        }
        self.commit()?;
        self.take_known(from, &stems)
    }

    /// Records that photos which were marked are not since now.
    pub(crate) fn unmarked_now(&mut self, stems: &[String]) -> Result<()> {
        for stem in stems {
            self.conn
                .execute(
                    "UPDATE changed SET at = ?3 WHERE kind = ?2
                     AND photo_id = (SELECT id FROM photos WHERE stem = ?1)",
                    params![stem, Said::Mark.as_str(), now_utc()],
                )
                .map_err(Error::db(&self.db_path))?;
        }
        Ok(())
    }

    /// Does something with the database of the folder at `from` open beside
    /// this one, as `other`, and the photos `both` hold paired in
    /// `temp.same`. That one is only read. Tells whether anything changed
    /// here.
    fn beside(
        &mut self,
        from: &Path,
        both: &[SamePhoto],
        take: impl FnOnce(&rusqlite::Transaction) -> Result<()>,
    ) -> Result<bool> {
        let other = from.join(RANGEE_DIR).join(DB_NAME);
        let db_path = self.db_path.clone();
        // Which photo here is which there, for the statements below.
        self.conn
            .execute_batch(
                "DROP TABLE IF EXISTS temp.same;
                 CREATE TEMP TABLE same (there TEXT NOT NULL, here TEXT NOT NULL)",
            )
            .map_err(Error::db(&db_path))?;
        let pairing = self.conn.transaction().map_err(Error::db(&db_path))?;
        for photo in both {
            pairing
                .execute(
                    "INSERT INTO temp.same (there, here) VALUES (?1, ?2)",
                    [&photo.there, &photo.here],
                )
                .map_err(Error::db(&db_path))?;
        }
        pairing.commit().map_err(Error::db(&db_path))?;
        let before = self.conn.total_changes();
        // Held until the end: a copy in memory goes with it.
        let (held, address) = open_to_read(&other)?;
        self.conn
            .execute("ATTACH DATABASE ?1 AS other", [address])
            .map_err(Error::db(&other))?;
        let taken = (|| {
            let tx = self.conn.transaction().map_err(Error::db(&db_path))?;
            take(&tx)?;
            tx.commit().map_err(Error::db(&db_path))
        })();
        self.conn
            .execute_batch("DETACH DATABASE other")
            .map_err(Error::db(&other))?;
        drop(held);
        taken?;
        Ok(self.conn.total_changes() != before)
    }

    /// Rewrites `SHA256SUMS` and `STATE` from the database.
    pub fn write_manifest_and_state(&self) -> Result<AlbumState> {
        let rangee_dir = self.album_dir.join(RANGEE_DIR);
        // Paths are relative to `.rangee`, so `sha256sum -c SHA256SUMS` works
        // when run from there.
        let (files, checksum) = self.at_once(|| Ok((self.files()?, self.checksum()?)))?;
        let manifest: String = files
            .iter()
            .map(|file| format!("{}  ../{}\n", file.sha256, file.name))
            .collect();
        write_atomically(&rangee_dir.join(MANIFEST_NAME), &manifest)?;

        let state = AlbumState {
            checksum,
            updated: now_utc(),
        };
        write_atomically(
            &rangee_dir.join(STATE_NAME),
            &format!("checksum={}\nupdated={}\n", state.checksum, state.updated),
        )?;
        Ok(state)
    }
}

/// The album's `STATE`, or `None` when it has none or it cannot be understood.
pub fn read_state(album_dir: &Path) -> Result<Option<AlbumState>> {
    let path = album_dir.join(RANGEE_DIR).join(STATE_NAME);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Error::io(&path)(error)),
    };
    let value = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .map(str::to_string)
    };
    Ok(match (value("checksum"), value("updated")) {
        (Some(checksum), Some(updated)) => Some(AlbumState { checksum, updated }),
        _ => None,
    })
}

/// A file of a folder, as its listing tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderFile {
    pub name: OsString,
    pub size: u64,
    /// When it was last changed, in seconds since 1970.
    pub modified: i64,
}

/// Lists the files of a folder, folders and links left out; `None` leaves it
/// to the ordinary way.
pub type ListFolder = fn(&Path) -> Option<Vec<FolderFile>>;

static LIST_FOLDER: OnceLock<ListFolder> = OnceLock::new();

/// Gives a faster way to list some folders. The files of a network folder
/// can only be asked their size and their time one by one through its path,
/// at some milliseconds each, when the server tells them all in one answer.
pub fn list_folders_with(list: ListFolder) {
    // Said once, when the program starts.
    LIST_FOLDER.get_or_init(|| list);
}

/// A file of an album, as listed.
pub(crate) struct ListedFile {
    pub path: PathBuf,
    /// As the album records it; `None` when it is not Unicode.
    pub name: Option<String>,
    stamp: Option<(i64, i64)>,
}

impl ListedFile {
    /// Its size, and its time in seconds since 1970.
    pub fn stamp(&self) -> Result<(i64, i64)> {
        self.stamp.map_or_else(|| file_stamp(&self.path), Ok)
    }
}

/// The visible files of a photo folder, those of its raw subfolder included,
/// each with the name it is recorded under (`None` when it is not Unicode).
pub(crate) fn listed_files(album_dir: &Path) -> Result<Vec<ListedFile>> {
    listed_by(album_dir, LIST_FOLDER.get().copied())
}

fn listed_by(album_dir: &Path, list: Option<ListFolder>) -> Result<Vec<ListedFile>> {
    let mut listed = Vec::new();
    let raw_dir = album_dir.join(RAW_DIR);
    for (dir, in_raw) in [(album_dir, false), (raw_dir.as_path(), true)] {
        if in_raw && !dir.is_dir() {
            continue;
        }
        let files: Vec<(OsString, Option<(i64, i64)>)> = match list.and_then(|list| list(dir)) {
            Some(files) => files
                .into_iter()
                .map(|file| (file.name, Some((file.size as i64, file.modified))))
                .collect(),
            None => names_of_files(dir)?
                .into_iter()
                .map(|name| (name, None))
                .collect(),
        };
        for (file, stamp) in files {
            let name = file.to_str();
            if name.is_some_and(|name| name.starts_with('.')) {
                continue;
            }
            let name = name.map(|name| {
                if in_raw {
                    in_raw_dir(name)
                } else {
                    name.to_string()
                }
            });
            listed.push(ListedFile {
                path: dir.join(file),
                name,
                stamp,
            });
        }
    }
    Ok(listed)
}

fn names_of_files(dir: &Path) -> Result<Vec<OsString>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir).map_err(Error::io(dir))? {
        let entry = entry.map_err(Error::io(dir))?;
        let kind = entry.file_type().map_err(Error::io(&entry.path()))?;
        if kind.is_file() {
            names.push(entry.file_name());
        }
    }
    Ok(names)
}

/// The visible files of the export folders of a photo folder, by their
/// place in it (`darktable_exported/DSCF1234.jpg`). XMP files are left out,
/// and so are names that are not Unicode, which match no photo.
pub(crate) fn listed_exports(album_dir: &Path) -> Result<Vec<String>> {
    let mut listed = Vec::new();
    for folder in crate::names::EXPORT_DIRS {
        let dir = album_dir.join(folder);
        if !dir.is_dir() {
            continue;
        }
        for entry in fs::read_dir(&dir).map_err(Error::io(&dir))? {
            let entry = entry.map_err(Error::io(&dir))?;
            let path = entry.path();
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if name.starts_with('.')
                || name.to_lowercase().ends_with(".xmp")
                || !entry.file_type().map_err(Error::io(&path))?.is_file()
            {
                continue;
            }
            listed.push(format!("{folder}/{name}"));
        }
    }
    listed.sort();
    Ok(listed)
}

pub(crate) fn write_atomically(path: &Path, content: &str) -> Result<()> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, content).map_err(Error::io(&temporary))?;
    fs::rename(&temporary, path).map_err(Error::io(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_listed_in_one_go_tells_the_same_as_its_files_asked_one_by_one() {
        fn in_one_go(dir: &Path) -> Option<Vec<FolderFile>> {
            let file = |name: &str, size, modified| FolderFile {
                name: name.into(),
                size,
                modified,
            };
            Some(match dir.file_name().unwrap().to_str().unwrap() {
                "raw" => vec![file("A.RAF", 3, 20)],
                _ => vec![file("A.JPG", 5, 10), file(".hidden", 1, 10)],
            })
        }
        let dir = tempfile::tempdir().unwrap();
        let album = dir.path().join("album");
        fs::create_dir_all(album.join("raw/deeper")).unwrap();
        for (name, content, modified) in [
            ("A.JPG", "photo", 10),
            (".hidden", "x", 10),
            ("raw/A.RAF", "raw", 20),
        ] {
            let path = album.join(name);
            fs::write(&path, content).unwrap();
            let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(modified);
            fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(when)
                .unwrap();
        }
        let told = |list| {
            listed_by(&album, list)
                .unwrap()
                .into_iter()
                .map(|file| (file.stamp().unwrap(), file.path, file.name.unwrap()))
                .collect::<Vec<_>>()
        };
        let one_by_one = told(None);
        assert_eq!(one_by_one, told(Some(in_one_go)));
        assert_eq!(one_by_one.len(), 2);
        assert_eq!(one_by_one[1].2, "raw/A.RAF");
    }

    #[test]
    fn an_album_of_the_previous_version_opens_with_all_it_held() {
        let dir = tempfile::tempdir().unwrap();
        let rangee_dir = dir.path().join(RANGEE_DIR);
        fs::create_dir_all(&rangee_dir).unwrap();
        // The database as version 4 made it, before marks and the trash.
        let conn = Connection::open(rangee_dir.join(DB_NAME)).unwrap();
        conn.execute_batch(
            "CREATE TABLE photos (
                 id INTEGER PRIMARY KEY, stem TEXT NOT NULL UNIQUE COLLATE NOCASE,
                 taken_at TEXT NOT NULL, dated INTEGER NOT NULL, latitude REAL, longitude REAL,
                 position_origin TEXT NOT NULL DEFAULT 'photo');
             CREATE TABLE files (
                 id INTEGER PRIMARY KEY, photo_id INTEGER NOT NULL REFERENCES photos(id),
                 name TEXT NOT NULL UNIQUE COLLATE NOCASE, size INTEGER NOT NULL,
                 mtime INTEGER NOT NULL, sha256 TEXT NOT NULL, kind TEXT NOT NULL,
                 imported_at TEXT NOT NULL, verified_at TEXT);
             INSERT INTO photos VALUES
                 (1, 'DSCF0001', '2026-08-12T20:22:40', 1, 48.5, 2.25, 'borrowed');
             INSERT INTO files VALUES
                 (1, 1, 'DSCF0001.JPG', 5, 1786566160, 'abc', 'jpeg',
                  '2026-08-13T00:00:00Z', '2026-08-14T00:00:00Z');
             PRAGMA user_version = 4;",
        )
        .unwrap();
        drop(conn);

        let mut folder = FolderDb::open_or_create(dir.path()).unwrap();

        let expected = FileRecord {
            name: "DSCF0001.JPG".to_string(),
            stem: "DSCF0001".to_string(),
            size: 5,
            mtime: 1786566160,
            sha256: "abc".to_string(),
            kind: Kind::Jpeg,
            taken_at: "2026-08-12T20:22:40".to_string(),
            dated: true,
            imported_at: "2026-08-13T00:00:00Z".to_string(),
            verified_at: Some("2026-08-14T00:00:00Z".to_string()),
            position: Some((48.5, 2.25)),
            position_origin: PositionOrigin::Borrowed,
            marked: false,
        };
        assert_eq!(folder.files().unwrap(), [expected]);
        assert!(folder.trashed().unwrap().is_empty());
        // Its checksum is the one version 4 gave it, so the master does not
        // take every album of the drive for a changed one.
        let line = "DSCF0001.JPG\x005\x001786566160\0abc\x002026-08-12T20:22:40\0true\0Some((48.5, 2.25))\0borrowed\n";
        assert_eq!(
            folder.checksum().unwrap(),
            to_hex(&Sha256::digest(line.as_bytes()))
        );
        // Nothing it held is taken for a change, and nothing left it.
        assert!(folder.changed().unwrap().is_empty());
        assert!(folder.gone().unwrap().is_empty());
        // Its file does not say since when it is there.
        assert_eq!(
            folder.placed().unwrap(),
            [("DSCF0001.JPG".to_string(), String::new())]
        );
        // And what is new works on it.
        folder.set_marked(&["DSCF0001".to_string()], true).unwrap();
        assert!(folder.files().unwrap()[0].marked);
        assert_eq!(kinds_changed(&folder), [Said::Mark]);
    }

    fn kinds_changed(folder: &FolderDb) -> Vec<Said> {
        let changed = folder.changed().unwrap();
        changed.into_iter().map(|(_, kind, _)| kind).collect()
    }

    const LONG_AGO: &str = "2000-01-01T00:00:00Z";

    /// Has every change of the album date from long ago, and tells which
    /// kinds changed again since, once `again` was done.
    fn changed_again(folder: &mut FolderDb, again: impl FnOnce(&mut FolderDb)) -> Vec<Said> {
        folder
            .conn
            .execute("UPDATE changed SET at = ?1", [LONG_AGO])
            .unwrap();
        again(folder);
        let changed = folder.changed().unwrap();
        changed
            .into_iter()
            .filter(|(_, _, at)| at != LONG_AGO)
            .map(|(_, kind, _)| kind)
            .collect()
    }

    #[test]
    fn each_kind_of_thing_said_of_a_photo_keeps_when_it_last_changed() {
        let dir = tempfile::tempdir().unwrap();
        let mut folder = FolderDb::open_or_create(dir.path()).unwrap();
        folder
            .insert_file(&FileRecord {
                name: "DSCF0001.JPG".to_string(),
                stem: "DSCF0001".to_string(),
                size: 5,
                mtime: 1786566160,
                sha256: "abc".to_string(),
                kind: Kind::Jpeg,
                taken_at: "2026-08-12T20:22:40".to_string(),
                dated: true,
                imported_at: "2026-08-13T00:00:00Z".to_string(),
                verified_at: None,
                position: None,
                position_origin: PositionOrigin::Photo,
                marked: false,
            })
            .unwrap();
        // A photo nothing was said of has no change.
        assert!(folder.changed().unwrap().is_empty());
        // Its file is there since now, and since later once the folder moved.
        let since = |folder: &FolderDb| folder.placed().unwrap()[0].1.clone();
        assert!(since(&folder).ends_with('Z'), "{}", since(&folder));
        folder
            .conn
            .execute("UPDATE files SET placed_at = ?1", [LONG_AGO])
            .unwrap();
        assert_eq!(since(&folder), LONG_AGO);
        folder.placed_now().unwrap();
        assert_ne!(since(&folder), LONG_AGO);
        let photo = ["DSCF0001".to_string()];
        let sidecar = dir.path().join(sidecar_name("DSCF0001"));
        let stars = |stars| Annotations {
            stars,
            ..Annotations::default()
        };

        // Saying nothing new is no change: no mark to take away, no XMP file.
        folder.set_marked(&photo, false).unwrap();
        folder.take_sidecar("DSCF0001").unwrap();
        assert!(folder.changed().unwrap().is_empty());

        folder.set_marked(&photo, true).unwrap();
        assert_eq!(kinds_changed(&folder), [Said::Mark]);
        let again = changed_again(&mut folder, |folder| {
            folder.set_marked(&photo, true).unwrap()
        });
        assert!(again.is_empty(), "{again:?}");
        let again = changed_again(&mut folder, |folder| {
            folder.set_marked(&photo, false).unwrap()
        });
        assert_eq!(again, [Said::Mark]);

        let paris = Some((48.85, 2.35));
        folder
            .set_position("DSCF0001", paris, PositionOrigin::ByHand)
            .unwrap();
        assert_eq!(kinds_changed(&folder), [Said::Mark, Said::Position]);
        let again = changed_again(&mut folder, |folder| {
            folder
                .set_position("DSCF0001", paris, PositionOrigin::ByHand)
                .unwrap()
        });
        assert!(again.is_empty(), "{again:?}");
        let again = changed_again(&mut folder, |folder| {
            folder
                .set_position("DSCF0001", None, PositionOrigin::Refused)
                .unwrap()
        });
        assert_eq!(again, [Said::Position]);

        write_sidecar(&sidecar, &stars(4)).unwrap();
        folder.take_sidecar("DSCF0001").unwrap();
        assert_eq!(
            kinds_changed(&folder),
            [Said::Annotations, Said::Mark, Said::Position]
        );
        // The file read again, and written again saying the same: no change.
        let again = changed_again(&mut folder, |folder| {
            folder.take_sidecar("DSCF0001").unwrap();
            write_sidecar(&sidecar, &stars(4)).unwrap();
            folder.take_sidecar("DSCF0001").unwrap();
        });
        assert!(again.is_empty(), "{again:?}");
        let again = changed_again(&mut folder, |folder| {
            write_sidecar(&sidecar, &stars(2)).unwrap();
            folder.take_sidecar("DSCF0001").unwrap();
        });
        assert_eq!(again, [Said::Annotations]);
        // The file gone says nothing any more, which is a change.
        let again = changed_again(&mut folder, |folder| {
            fs::remove_file(&sidecar).unwrap();
            folder.take_sidecar("DSCF0001").unwrap();
        });
        assert_eq!(again, [Said::Annotations]);

        // A photo that is gone leaves nothing of what changed, and is
        // known to have left.
        assert!(folder.gone().unwrap().is_empty());
        folder.remove_photo("DSCF0001").unwrap();
        assert!(folder.changed().unwrap().is_empty());
        let gone = folder.gone().unwrap();
        assert_eq!(gone.len(), 1);
        assert_eq!(
            (gone[0].name.as_str(), gone[0].sha256.as_str()),
            ("DSCF0001.JPG", "abc")
        );
        assert!(gone[0].at.ends_with('Z'), "{}", gone[0].at);
        let orphans: i64 = folder
            .conn
            .query_row("SELECT count(*) FROM changed", [], |row| row.get(0))
            .unwrap();
        assert_eq!(orphans, 0);
    }
}
