//! The master database at the drive root: a copy of every album's database in
//! one file, so that searching does not open each album.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use chrono::{Datelike, NaiveDate, NaiveDateTime, TimeDelta};
use rusqlite::functions::FunctionFlags;
use rusqlite::types::Value;
use rusqlite::{Connection, OpenFlags, OptionalExtension, ToSql, params, params_from_iter};

use crate::albums::PHOTOS_PER_WRITE;
use crate::alike::{SAME_SERIES, Sketch, likeness, look_alike};
use crate::brought_home::BroughtFiles;
use crate::faces::parts_to_text;
use crate::folder_db::{
    AlbumState, FileRecord, FolderDb, MEASURED, PositionOrigin, RANGEE_DIR, SaidOfFace,
    TAKEN_AT_FORMAT, file_stamp, has_folder_db, lens_columns, listed_exports, listed_files,
    measures_of, read_state, said_lens, signature_bytes, signature_from,
};
use crate::identity::Identity;
use crate::lens_check::{self, Doubt, KnownLens, Look, Shot};
use crate::lens_ratio;
use crate::lock;
use crate::metadata::HowTaken;
use crate::names::{file_part, in_raw_dir, is_export_of, split_extension, validate_album_name};
use crate::people::{Known, Standing, sort_out};
use crate::places::{PlaceKey, PlaceName};
use crate::publish::Published;
use crate::quality::{LEVELS, Measures, automatic_stars, levels, ranks, scores};
use crate::scan::{Kind, SourceFile};
use crate::search::{Search, Setting, Term, plain};
use crate::tally::{Counts, seen_id};
use crate::thumbs::{ThumbStore, small_pixels};
use crate::xmp::{Annotations, Label, SaidLens, sidecar_name};
use crate::{Error, Result, written};

const DB_NAME: &str = "library.db";

// Version 2 holds the same tables as version 1; what changed is how albums are
// laid out on the drive.
const SCHEMA_VERSION: i64 = 26;
const DAY_FORMAT: &str = "%Y-%m-%d";
/// How far from what is typed a setting may be and still be that number,
/// as a part of it.
const SETTING_SLACK: f64 = 1e-6;
const ALBUMS: &str = "
CREATE TABLE albums (
    id       INTEGER PRIMARY KEY,
    path     TEXT NOT NULL UNIQUE,
    year     INTEGER NOT NULL,
    month    INTEGER NOT NULL,
    name     TEXT NOT NULL,
    checksum TEXT NOT NULL,
    updated  TEXT NOT NULL
);
";
const FILES: &str = "
CREATE TABLE files (
    id       INTEGER PRIMARY KEY,
    album_id INTEGER NOT NULL REFERENCES albums(id),
    name     TEXT NOT NULL,
    stem     TEXT NOT NULL,
    size     INTEGER NOT NULL,
    mtime    INTEGER NOT NULL,
    sha256   TEXT NOT NULL,
    kind     TEXT NOT NULL,
    taken_at TEXT NOT NULL,
    dated    INTEGER NOT NULL,
    imported_at TEXT NOT NULL,
    verified_at TEXT,
    -- Where its photo was taken, in degrees, and the place that is (see
    -- PlaceKey), which the places table names.
    latitude  REAL,
    longitude REAL,
    place_latitude  INTEGER,
    place_longitude INTEGER,
    position_origin TEXT NOT NULL,
    -- Whether its photo is marked to be moved to the trash.
    marked   INTEGER NOT NULL
);
CREATE INDEX files_by_album ON files(album_id);
CREATE INDEX files_by_size ON files(size);
";
/// Tables an older master may hold or not, by its version: all are made
/// anew when it is brought up to date.
const DROP_LATER_TABLES: &str = "DROP TABLE IF EXISTS trashed;
    DROP TABLE IF EXISTS annotations; DROP TABLE IF EXISTS keywords;
    DROP TABLE IF EXISTS sidecars; DROP TABLE IF EXISTS measures;
    DROP TABLE IF EXISTS described; DROP TABLE IF EXISTS faces;
    DROP TABLE IF EXISTS published; DROP TABLE IF EXISTS how_taken;
    DROP TABLE IF EXISTS likeness; DROP TABLE IF EXISTS written;";
/// What was measured of each photo that was, and the stars rangée gives it
/// by itself: those compare the photos of a whole album, whose folders may
/// be several, so that they are worked out here and not in the albums.
// The clear faces of the photos, as each album keeps them, and where each
// stands among people: `standing` is `named`, `maybe`, `group` or
// `ignored`, empty until it is worked out; `who` is the person for the
// first two, `grouped` the number of the group for the third.
const FACES: &str = "
CREATE TABLE faces (
    album_id  INTEGER NOT NULL REFERENCES albums(id),
    stem      TEXT NOT NULL,
    rank      INTEGER NOT NULL,
    signature BLOB NOT NULL,
    person    TEXT NOT NULL,
    refused   TEXT NOT NULL,
    ignored   INTEGER NOT NULL,
    standing  TEXT NOT NULL DEFAULT '',
    who       TEXT NOT NULL DEFAULT '',
    grouped   INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (album_id, stem, rank)
);
";
// Where photos were published, as each album keeps it.
const PUBLISHED: &str = "
CREATE TABLE published (
    album_id INTEGER NOT NULL REFERENCES albums(id),
    stem     TEXT NOT NULL,
    service  TEXT NOT NULL,
    at       TEXT NOT NULL,
    link     TEXT NOT NULL,
    code     TEXT,
    PRIMARY KEY (album_id, stem, service, link)
);
";
// What took each photo that says so, as each album keeps it, but for the lens
// and the focal length said beside a photo, which stand for those its file
// says. `file_lens` and `file_focal` are what the file says. The last two are what its faces
// tell of its lens: see `lens_check::Look`.
const HOW_TAKEN: &str = "
CREATE TABLE how_taken (
    album_id      INTEGER NOT NULL REFERENCES albums(id),
    stem          TEXT NOT NULL,
    camera        TEXT,
    lens          TEXT,
    focal_length  REAL,
    aperture      REAL,
    exposure_time REAL,
    iso           INTEGER,
    flash         INTEGER,
    file_lens     TEXT,
    file_focal    REAL,
    lens_said     INTEGER NOT NULL,
    squeezed      REAL,
    face_on_film  REAL,
    PRIMARY KEY (album_id, stem)
);
";
// How well a photo matches the one taken before it: see `alike::likeness`.
// Both are told by their fingerprints, which follow them from an album to
// another.
const LIKENESS: &str = "
CREATE TABLE likeness (
    before   BLOB NOT NULL,
    after    BLOB NOT NULL,
    likeness REAL NOT NULL,
    PRIMARY KEY (before, after)
) WITHOUT ROWID;
";
// The photos whose caption or keywords are still as a model wrote them.
const DESCRIBED: &str = "
CREATE TABLE described (
    album_id INTEGER NOT NULL REFERENCES albums(id),
    stem     TEXT NOT NULL,
    model    TEXT NOT NULL,
    PRIMARY KEY (album_id, stem)
);
";
// The text read on each photo on which something is written, a line of it a
// line.
const WRITTEN: &str = "
CREATE TABLE IF NOT EXISTS written (
    album_id INTEGER NOT NULL REFERENCES albums(id),
    stem     TEXT NOT NULL,
    lines    TEXT NOT NULL,
    PRIMARY KEY (album_id, stem)
);
";
const MEASURES: &str = "
CREATE TABLE measures (
    album_id       INTEGER NOT NULL REFERENCES albums(id),
    stem           TEXT NOT NULL,
    sharpness      REAL NOT NULL,
    sharpest_areas REAL NOT NULL,
    blown          REAL NOT NULL,
    crushed        REAL NOT NULL,
    brightness     REAL NOT NULL,
    contrast       REAL NOT NULL,
    fingerprint    BLOB NOT NULL,
    eyes_sharpness REAL,
    eyes_open      REAL,
    smile          REAL,
    grain          REAL,
    leans          REAL,
    face_parts     TEXT,
    stars          INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (album_id, stem)
);
";
const FACE_PARTS: &str = "ALTER TABLE measures ADD COLUMN face_parts TEXT;";
/// The files other software keeps for a photo: the XMP file of one of its
/// files, such as darktable's `raw/DSCF1234.RAF.xmp`, and the copies of it
/// that were exported (`darktable_exported/DSCF1234.jpg`), which are told
/// apart by their name. Albums do not record them: a sync notes those it
/// finds on the drive, each with its size and its time then, and whether
/// what it says was since taken into what rangée says of the photo.
const SIDECARS: &str = "
CREATE TABLE sidecars (
    album_id INTEGER NOT NULL REFERENCES albums(id),
    stem     TEXT NOT NULL,
    name     TEXT NOT NULL,
    size     INTEGER NOT NULL,
    mtime    INTEGER NOT NULL,
    taken    INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (album_id, name)
);
";
/// What tells a file apart, for each file in the trash of an album: a card
/// that still holds it must not offer it as new.
const TRASHED: &str = "
CREATE TABLE trashed (
    album_id    INTEGER NOT NULL REFERENCES albums(id),
    name        TEXT NOT NULL,
    size        INTEGER NOT NULL,
    taken_at    TEXT NOT NULL,
    imported_at TEXT NOT NULL
);
CREATE INDEX trashed_by_size ON trashed(size);
";
/// What the XMP file of a photo says of it, for the photos that have one,
/// with the size and the time of that file when the album read it.
const ANNOTATIONS: &str = "
CREATE TABLE annotations (
    album_id      INTEGER NOT NULL REFERENCES albums(id),
    stem          TEXT NOT NULL,
    stars         INTEGER NOT NULL,
    label         TEXT NOT NULL,
    title         TEXT NOT NULL,
    caption       TEXT NOT NULL,
    sidecar_size  INTEGER NOT NULL,
    sidecar_mtime INTEGER NOT NULL,
    lens          TEXT NOT NULL,
    focal_tenths  INTEGER,
    PRIMARY KEY (album_id, stem)
);
CREATE TABLE keywords (
    album_id INTEGER NOT NULL REFERENCES albums(id),
    stem     TEXT NOT NULL,
    rank     INTEGER NOT NULL,
    word     TEXT NOT NULL,
    PRIMARY KEY (album_id, stem, rank)
);
CREATE INDEX keywords_by_word ON keywords(word);
";
/// Place names already asked for, so that each is asked once. Unlike the
/// rest of the master, this is not a copy of anything: a rebuild keeps it.
const PLACES: &str = "
CREATE TABLE places (
    latitude  INTEGER NOT NULL,
    longitude INTEGER NOT NULL,
    language  TEXT NOT NULL,
    country   TEXT NOT NULL,
    city      TEXT NOT NULL,
    district  TEXT NOT NULL,
    PRIMARY KEY (latitude, longitude, language)
);
";

/// The row of `places` that names, in the language `?1`, the place the file
/// `f` was taken at; conditions on that row `p` may follow.
const PLACE_OF_FILE: &str = "SELECT 1 FROM places p
     WHERE p.latitude = f.place_latitude AND p.longitude = f.place_longitude
       AND p.language = ?1";

/// Where photos were taken, as far as the drive knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Whereabouts {
    Named(PlaceName),
    /// At a position whose place has no name: not asked yet, or unknown.
    Unnamed,
    /// They do not say where.
    NoPosition,
}

/// A photo that says where it was taken, for a map.
#[derive(Debug, Clone, PartialEq)]
pub struct MapPhoto {
    pub latitude: f64,
    pub longitude: f64,
    /// What its place is called; `None` when it has no name, or not yet.
    pub place: Option<PlaceName>,
    /// The file to show for it, from the root of the drive: its JPEG when
    /// it has one.
    pub picture: PathBuf,
}

/// A photo without a position that could take the one of a photo taken
/// shortly before or after.
#[derive(Debug, Clone, PartialEq)]
pub struct Borrowable<F = String> {
    pub photo: PhotoRow<F>,
    /// The position it would take, as latitude and longitude in degrees.
    pub position: (f64, f64),
    /// What the place at that position is called; `None` when it has no
    /// name, or not yet.
    pub place: Option<PlaceName>,
}

/// What the user decides about where a photo was taken.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PositionChoice {
    /// It takes this position, the one of a photo taken close in time.
    Borrow((f64, f64)),
    /// It was taken at this position, the user says.
    ByHand((f64, f64)),
    /// It keeps no position, and is not offered one to borrow again.
    Refuse,
}

/// A folder of the drive that holds photos and carries its own database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlbumTarget {
    /// Photos filed by day only: `<year>/<year>-<month>/<date>`.
    Day(NaiveDate),
    /// An album shot in a single day: `<year>/<year>-<month> <name>`.
    Album { year: i32, month: u32, name: String },
    /// One day of an album shot over several:
    /// `<year>/<year>-<month> <name>/<date>`.
    AlbumDay {
        year: i32,
        month: u32,
        name: String,
        day: NaiveDate,
    },
    /// One day of an album shot over several months of one year:
    /// `<year>/<name>/<year>-<month>/<date>`.
    AlbumMonthDay { name: String, day: NaiveDate },
    /// One day of an album shot over several years:
    /// `<name>/<year>/<year>-<month>/<date>`.
    AlbumYearDay { name: String, day: NaiveDate },
}

impl AlbumTarget {
    /// The year of the folder it is filed under.
    pub fn year(&self) -> i32 {
        match self {
            AlbumTarget::Day(day)
            | AlbumTarget::AlbumMonthDay { day, .. }
            | AlbumTarget::AlbumYearDay { day, .. } => day.year(),
            AlbumTarget::Album { year, .. } | AlbumTarget::AlbumDay { year, .. } => *year,
        }
    }

    /// The month of the folder it is filed under: for an album within one
    /// month, the month it started in.
    pub fn month(&self) -> u32 {
        match self {
            AlbumTarget::Day(day)
            | AlbumTarget::AlbumMonthDay { day, .. }
            | AlbumTarget::AlbumYearDay { day, .. } => day.month(),
            AlbumTarget::Album { month, .. } | AlbumTarget::AlbumDay { month, .. } => *month,
        }
    }

    /// The album's name, when the photos are in one.
    pub fn name(&self) -> Option<&str> {
        match self {
            AlbumTarget::Day(_) => None,
            AlbumTarget::Album { name, .. }
            | AlbumTarget::AlbumDay { name, .. }
            | AlbumTarget::AlbumMonthDay { name, .. }
            | AlbumTarget::AlbumYearDay { name, .. } => Some(name),
        }
    }

    /// What to call it in a list.
    pub fn label(&self) -> String {
        match self {
            AlbumTarget::Day(day) => day.format(DAY_FORMAT).to_string(),
            AlbumTarget::Album { name, .. } => name.clone(),
            AlbumTarget::AlbumDay { name, day, .. }
            | AlbumTarget::AlbumMonthDay { name, day }
            | AlbumTarget::AlbumYearDay { name, day } => {
                format!("{name} — {}", day.format(DAY_FORMAT))
            }
        }
    }

    /// The album's own folder, relative to the library root: the one that
    /// holds all of it, such as `2026/2026-06 Concert Paris`.
    pub fn album_root(&self) -> Option<String> {
        let (year, month) = (self.year(), self.month());
        match self {
            AlbumTarget::Day(_) => None,
            AlbumTarget::Album { name, .. } | AlbumTarget::AlbumDay { name, .. } => {
                Some(format!("{year:04}/{year:04}-{month:02} {name}"))
            }
            AlbumTarget::AlbumMonthDay { name, .. } => Some(format!("{year:04}/{name}")),
            AlbumTarget::AlbumYearDay { name, .. } => Some(name.clone()),
        }
    }

    /// The same folder of the album were it named otherwise.
    pub(crate) fn renamed(&self, new_name: &str) -> AlbumTarget {
        let mut renamed = self.clone();
        match &mut renamed {
            AlbumTarget::Day(_) => {}
            AlbumTarget::Album { name, .. }
            | AlbumTarget::AlbumDay { name, .. }
            | AlbumTarget::AlbumMonthDay { name, .. }
            | AlbumTarget::AlbumYearDay { name, .. } => *name = new_name.to_string(),
        }
        renamed
    }

    /// Path relative to the library root, with `/` separators on every system
    /// because it is stored on the drive.
    pub fn relative_path(&self) -> String {
        let (year, month) = (self.year(), self.month());
        match self {
            AlbumTarget::Day(day) => {
                format!("{year:04}/{year:04}-{month:02}/{}", day.format(DAY_FORMAT))
            }
            AlbumTarget::Album { name, .. } => format!("{year:04}/{year:04}-{month:02} {name}"),
            AlbumTarget::AlbumDay { name, day, .. } => format!(
                "{year:04}/{year:04}-{month:02} {name}/{}",
                day.format(DAY_FORMAT)
            ),
            AlbumTarget::AlbumMonthDay { name, day } => format!(
                "{year:04}/{name}/{year:04}-{month:02}/{}",
                day.format(DAY_FORMAT)
            ),
            AlbumTarget::AlbumYearDay { name, day } => format!(
                "{name}/{year:04}/{year:04}-{month:02}/{}",
                day.format(DAY_FORMAT)
            ),
        }
    }

    /// The folder a relative path designates, or `None` when the path is not
    /// shaped like one of rangée's.
    pub fn from_relative_path(path: &str) -> Option<AlbumTarget> {
        let mut parts = path.split('/');
        let (year_name, folder, day) = (parts.next()?, parts.next()?, parts.next());
        if let Some(last) = parts.next() {
            if parts.next().is_some() {
                return None;
            }
            return Self::of_wide_album(year_name, folder, day?, last);
        }
        if !is_number(year_name, 4) {
            return None;
        }
        let year: i32 = year_name.parse().ok()?;
        let (month_name, rest) = folder.split_at_checked(7)?;
        let month_digits = month_name.strip_prefix(year_name)?.strip_prefix('-')?;
        if !is_number(month_digits, 2) {
            return None;
        }
        let month = month_digits.parse().ok().filter(|m| (1..=12).contains(m))?;
        let day = match day {
            None => None,
            Some(text) => {
                let day = NaiveDate::parse_from_str(text, DAY_FORMAT).ok()?;
                // Only the exact spelling rangée writes: the path must lead
                // back to the same folder.
                if day.format(DAY_FORMAT).to_string() != text {
                    return None;
                }
                Some(day)
            }
        };
        let name = match rest.strip_prefix(' ') {
            Some(name) if !name.is_empty() => Some(name.to_string()),
            None if rest.is_empty() => None,
            _ => return None,
        };
        match (name, day) {
            (None, Some(day)) if (day.year(), day.month()) == (year, month) => {
                Some(AlbumTarget::Day(day))
            }
            (Some(name), None) => Some(AlbumTarget::Album { year, month, name }),
            (Some(name), Some(day)) => Some(AlbumTarget::AlbumDay {
                year,
                month,
                name,
                day,
            }),
            _ => None,
        }
    }
}

impl AlbumTarget {
    /// The day folder of an album over several months or years, from the
    /// four parts of its path.
    fn of_wide_album(first: &str, second: &str, month: &str, day: &str) -> Option<AlbumTarget> {
        let found = NaiveDate::parse_from_str(day, DAY_FORMAT).ok()?;
        // Only the exact spelling rangée writes, as for any other folder.
        if found.format(DAY_FORMAT).to_string() != day
            || month != format!("{:04}-{:02}", found.year(), found.month())
        {
            return None;
        }
        let year = format!("{:04}", found.year());
        // No album is named like a year, so only one of the two can be.
        let (name, over_years) = match (first == year, second == year) {
            (true, false) => (second, false),
            (false, true) => (first, true),
            _ => return None,
        };
        validate_album_name(name).ok()?;
        let (name, day) = (name.to_string(), found);
        Some(if over_years {
            AlbumTarget::AlbumYearDay { name, day }
        } else {
            AlbumTarget::AlbumMonthDay { name, day }
        })
    }
}

fn is_number(text: &str, digits: usize) -> bool {
    text.len() == digits && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// A file other software keeps for a photo: the stem of the photo, the
/// place of the file in the album, its size and its time.
type OtherFile = (String, String, (i64, i64));

/// A file of the library with the same size as one being imported.
#[derive(Debug, Clone)]
pub struct KnownFile {
    pub path: PathBuf,
    pub sha256: String,
}

/// A file of the drive, as it is known from another one.
#[derive(Debug)]
pub(crate) struct KnownThere {
    pub name: String,
    pub size: u64,
    /// In seconds since 1970; the trash does not keep it.
    pub mtime: Option<i64>,
    pub taken_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscrepancyKind {
    /// On the drive but unknown to the album's database.
    Untracked,
    /// In the album's database but no longer on the drive.
    Missing,
    /// Size or modification time differs from the album's database.
    Changed,
    /// An XMP file of a photo that nothing can be made of.
    Unreadable,
    /// An album whose folders are at several places of the drive and
    /// could not be brought together; `name` tells why.
    Scattered,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discrepancy {
    pub album: String,
    pub name: String,
    pub kind: DiscrepancyKind,
}

#[derive(Debug, Default)]
pub struct SyncReport {
    /// Albums whose rows were read again from their own database.
    pub refreshed: Vec<String>,
    pub unchanged: usize,
    /// Albums the master knew that are no longer on the drive.
    pub removed: Vec<String>,
    pub discrepancies: Vec<Discrepancy>,
}

/// What a folder of photos weighs.
pub(crate) struct AlbumSize {
    pub folder: String,
    pub bytes: u64,
    pub analysed: usize,
}

/// The stars of photos that have some, to tell their average.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stars {
    /// How many photos have some.
    pub photos: u64,
    /// The stars of all of them.
    pub sum: u64,
}

impl Stars {
    /// `None` when no photo has any.
    pub fn average(self) -> Option<f64> {
        (self.photos > 0).then(|| self.sum as f64 / self.photos as f64)
    }
}

impl std::ops::AddAssign for Stars {
    fn add_assign(&mut self, other: Stars) {
        self.photos += other.photos;
        self.sum += other.sum;
    }
}

/// An album and how many photos it holds.
#[derive(Debug, Clone)]
pub struct AlbumInfo {
    pub target: AlbumTarget,
    pub photos: u64,
    /// The days its first and its last photos were taken; `None` without
    /// any.
    pub taken: Option<(NaiveDate, NaiveDate)>,
    /// What the user gave its photos.
    pub given: Stars,
}

/// The measures of a photo, and where each stands in its album.
#[derive(Debug, Clone, PartialEq)]
pub struct Levelled {
    pub measures: Measures,
    pub levels: [Option<f64>; LEVELS],
}

/// How wide or high at least the picture is that photos are compared from.
const SKETCHED_FROM: u16 = 128;

/// A measured photo, as it is looked at to find those that look like it.
struct Shown {
    folder: String,
    stem: String,
    fingerprint: [u8; 32],
    sharpest_areas: f64,
    /// When it was taken, in seconds.
    at: i64,
}

/// Where a photo stands among those that look like it.
#[derive(Debug, Clone, PartialEq)]
pub struct Ranked<F = String> {
    /// The album holding it, as in [`PhotoRow`].
    pub album: F,
    pub stem: String,
    /// 1 for the best of the group; photos as good share a place.
    pub rank: usize,
    /// How many photos the group holds.
    pub of: usize,
    /// How good it is next to the others of the group, from 0 to 1.
    pub score: f64,
}

/// One photo as shown in a list: all its files together.
#[derive(Debug, Clone, PartialEq)]
pub struct PhotoRow<F = String> {
    /// The album holding it: its relative path, or a
    /// [`Folder`](crate::drives::Folder) that knows its drive too.
    pub album: F,
    pub stem: String,
    pub taken_at: String,
    pub dated: bool,
    /// The formats it is stored in, such as `jpg+raw`.
    pub formats: String,
    /// Total size of its files.
    pub size: u64,
    /// The file a raw developer should open: the raw one when there is one.
    pub preferred_file: String,
    /// The file a viewer or an editor should open: the JPEG when there is
    /// one, which every program reads.
    pub viewable_file: String,
    /// When all its files were last found intact by a verification, as a UTC
    /// timestamp: the oldest of their dates. `None` when one of them has not
    /// been verified since it was imported.
    pub verified_at: Option<String>,
    /// Where its position comes from, if it has one.
    pub position_origin: PositionOrigin,
    /// When it was imported, as a UTC timestamp: the earliest of its files.
    pub imported_at: String,
    /// Where it was taken, as latitude and longitude in degrees, when one of
    /// its files says so or it was given a position.
    pub position: Option<(f64, f64)>,
    /// Whether it is marked to be moved to the trash.
    pub marked: bool,
}

impl<F> PhotoRow<F> {
    /// The same photo, told another way by the folder that holds it.
    pub fn held_in<G>(self, folder: G) -> PhotoRow<G> {
        PhotoRow {
            album: folder,
            stem: self.stem,
            taken_at: self.taken_at,
            dated: self.dated,
            formats: self.formats,
            size: self.size,
            preferred_file: self.preferred_file,
            viewable_file: self.viewable_file,
            verified_at: self.verified_at,
            position_origin: self.position_origin,
            imported_at: self.imported_at,
            position: self.position,
            marked: self.marked,
        }
    }
}

/// A face of the drive: the relative path of its album, the name of its
/// photo and its rank among the faces of that photo.
pub type FaceKey<F = String> = (F, String, usize);

/// A person the user named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedPerson {
    pub name: String,
    /// How many faces the user named so.
    pub faces: usize,
    /// How many more may be theirs.
    pub maybe: usize,
}

/// The people of a drive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct People {
    pub named: Vec<NamedPerson>,
    /// The groups of faces nobody named, the largest first: the number
    /// of each and how many faces it holds.
    pub groups: Vec<(usize, usize)>,
    /// How many faces the user set aside.
    pub set_aside: usize,
}

/// Faces that are shown together.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FaceSet {
    /// Those of a person, and those that may be theirs.
    Person(String),
    /// A group of faces nobody named, by its number.
    Group(usize),
    /// The faces nobody named that are like no other.
    Alone,
    SetAside,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedFace<F = String> {
    pub key: FaceKey<F>,
    /// Whether it only may be of the person it is listed under.
    pub maybe: bool,
}

/// A face of a photo, as the photo itself is looked at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoFace<F = String> {
    pub key: FaceKey<F>,
    /// Who it is, or may be; empty when nobody named it.
    pub person: String,
    /// Whether it only may be that person.
    pub maybe: bool,
}

/// One of the files of a photo, and the folder it is in.
pub(crate) struct OneFile {
    pub folder: String,
    pub sha256: String,
    pub taken_at: String,
}

pub struct Library {
    conn: Connection,
    root: PathBuf,
    db_path: PathBuf,
    identity: Identity,
    /// Read when a file is first looked for.
    brought_home: OnceCell<BroughtFiles>,
}

/// What the trashes of the albums of a drive hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InTrash<F = String> {
    /// Each photo by its folder and its name.
    pub photos: Vec<(F, String)>,
    /// The size of all their files.
    pub bytes: u64,
}

impl<F> Default for InTrash<F> {
    fn default() -> InTrash<F> {
        InTrash {
            photos: Vec::new(),
            bytes: 0,
        }
    }
}

impl<F: std::ops::Deref<Target = str>> InTrash<F> {
    /// How many albums these photos are from, those filed by day only being
    /// in none.
    pub fn albums(&self) -> usize {
        self.photos
            .iter()
            .filter_map(|(folder, _)| AlbumTarget::from_relative_path(folder))
            .filter_map(|album| album.name().map(str::to_string))
            .collect::<BTreeSet<_>>()
            .len()
    }
}

/// Makes the table of addresses as it is now, keeping those known: it held
/// one only of a photo on each service, then no code.
fn every_address() -> String {
    format!(
        "ALTER TABLE published RENAME TO published_once; {PUBLISHED}
         INSERT INTO published (album_id, stem, service, at, link)
         SELECT album_id, stem, service, at, link FROM published_once;
         DROP TABLE published_once;"
    )
}

impl Library {
    pub fn exists(root: &Path) -> bool {
        root.join(RANGEE_DIR).join(DB_NAME).is_file()
    }

    pub fn open_or_create(root: &Path) -> Result<Library> {
        let rangee_dir = root.join(RANGEE_DIR);
        fs::create_dir_all(&rangee_dir).map_err(Error::io(&rangee_dir))?;
        let db_path = rangee_dir.join(DB_NAME);
        let conn = Connection::open(&db_path).map_err(Error::db(&db_path))?;
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(Error::db(&db_path))?;
        match version {
            0 => conn
                .execute_batch(&format!(
                    "BEGIN; {ALBUMS} {FILES} {TRASHED} {ANNOTATIONS} {SIDECARS} {MEASURES} {DESCRIBED} {WRITTEN} {FACES} {PUBLISHED} {HOW_TAKEN} {LIKENESS} {PLACES}
                     PRAGMA user_version = {SCHEMA_VERSION}; COMMIT;"
                ))
                .map_err(Error::db(&db_path))?,
            // The master is only a copy of the albums' own databases, so an
            // older one is not converted: what it lacks is dropped, and a
            // sync reads it again from the drive. Albums laid out the old
            // way (version 1) are no longer recognised: their rows go.
            1 => conn
                .execute_batch(&format!(
                    "BEGIN; DROP TABLE files; {DROP_LATER_TABLES} DELETE FROM albums;
                     {FILES} {TRASHED} {ANNOTATIONS} {SIDECARS} {MEASURES} {DESCRIBED} {WRITTEN} {FACES} {PUBLISHED} {HOW_TAKEN} {LIKENESS} {PLACES}
                     PRAGMA user_version = {SCHEMA_VERSION}; COMMIT;"
                ))
                .map_err(Error::db(&db_path))?,
            // Versions 2 to 8 lacked something about each file (when it was
            // imported, when it was verified, where it was taken, where
            // that comes from, whether it is marked), version 9 what
            // the trash of each album holds, and version 10 what XMP files
            // say, version 11 the XMP files of other software and
            // version 12 their size and time, version 13 what was
            // measured of each photo, version 14 of its face, version 15
            // which photos a model described, version 16 the faces of
            // photos, version 17 where photos were published, version 18
            // what took each photo, version 19 the lens said beside it: an album
            // without a checksum is
            // read again by the next sync. Before version 6, place names, where there
            // were any, were kept as one text: those are asked again.
            2..=19 => {
                let places = if version >= 6 {
                    String::new()
                } else {
                    format!("DROP TABLE IF EXISTS places; {PLACES}")
                };
                conn.execute_batch(&format!(
                    "BEGIN; DROP TABLE files; {DROP_LATER_TABLES}
                     UPDATE albums SET checksum = '';
                     {FILES} {TRASHED} {ANNOTATIONS} {SIDECARS} {MEASURES} {DESCRIBED} {WRITTEN} {FACES} {PUBLISHED} {HOW_TAKEN} {LIKENESS} {places}
                     PRAGMA user_version = {SCHEMA_VERSION}; COMMIT;"
                ))
                .map_err(Error::db(&db_path))?
            }
            // Version 20 lacked how well photos match, which the next sync
            // works out, and version 21 their grain and their lean. What it
            // holds stays: photos keep their stars until measured again.
            20 | 21 => {
                let likeness = if version == 20 { LIKENESS } else { "" };
                conn.execute_batch(&format!(
                    "BEGIN; {likeness}
                     ALTER TABLE measures ADD COLUMN grain REAL;
                     ALTER TABLE measures ADD COLUMN leans REAL;
                     {FACE_PARTS} {WRITTEN}
                     {}
                     PRAGMA user_version = {SCHEMA_VERSION}; COMMIT;",
                    every_address()
                ))
                .map_err(Error::db(&db_path))?
            }
            // Version 22 kept one address only of a photo on each service.
            22 => conn
                .execute_batch(&format!(
                    "BEGIN; {FACE_PARTS} {WRITTEN} {} PRAGMA user_version = {SCHEMA_VERSION}; COMMIT;",
                    every_address()
                ))
                .map_err(Error::db(&db_path))?,
            // Version 23 lacked where the eyes and the mouths are.
            23 => conn
                .execute_batch(&format!(
                    "BEGIN; {FACE_PARTS} {WRITTEN} {} PRAGMA user_version = {SCHEMA_VERSION}; COMMIT;",
                    every_address()
                ))
                .map_err(Error::db(&db_path))?,
            // Version 24 lacked the text written on photos.
            24 => conn
                .execute_batch(&format!(
                    "BEGIN; {WRITTEN} {} PRAGMA user_version = {SCHEMA_VERSION}; COMMIT;",
                    every_address()
                ))
                .map_err(Error::db(&db_path))?,
            // Version 25 lacked the codes shared copies bear.
            25 => conn
                .execute_batch(&format!(
                    "BEGIN; {} PRAGMA user_version = {SCHEMA_VERSION}; COMMIT;",
                    every_address()
                ))
                .map_err(Error::db(&db_path))?,
            SCHEMA_VERSION => {}
            found => {
                return Err(Error::SchemaVersion {
                    path: db_path,
                    found,
                    expected: SCHEMA_VERSION,
                });
            }
        }
        Library::over(conn, root, db_path, Identity::of(root)?)
    }

    /// Opens the library of a drive to look only: nothing can be written
    /// through it, and nothing is brought up to date.
    pub fn open_to_look(root: &Path) -> Result<Library> {
        let db_path = root.join(RANGEE_DIR).join(DB_NAME);
        let conn = Connection::open_with_flags(&db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(Error::db(&db_path))?;
        let found: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(Error::db(&db_path))?;
        let identity = Identity::read(root)?;
        match identity {
            Some(identity) if found == SCHEMA_VERSION => {
                Library::over(conn, root, db_path, identity)
            }
            _ => Err(Error::SchemaVersion {
                path: db_path,
                found,
                expected: SCHEMA_VERSION,
            }),
        }
    }

    fn over(
        conn: Connection,
        root: &Path,
        db_path: PathBuf,
        identity: Identity,
    ) -> Result<Library> {
        conn.create_scalar_function(
            "says",
            2,
            FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
            |given| {
                let (lines, wanted): (String, String) = (given.get(0)?, given.get(1)?);
                Ok(written::says(&lines, &wanted))
            },
        )
        .and_then(|()| {
            conn.create_scalar_function(
                "plain",
                1,
                FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
                |given| Ok(plain(given.get_raw(0).as_str()?)),
            )
        })
        .map_err(Error::db(&db_path))?;
        Ok(Library {
            conn,
            root: root.to_path_buf(),
            db_path,
            identity,
            brought_home: OnceCell::new(),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Which library the drive holds, and which copy of it.
    pub fn identity(&self) -> &Identity {
        &self.identity
    }

    pub fn album_dir(&self, target: &AlbumTarget) -> PathBuf {
        target
            .relative_path()
            .split('/')
            .fold(self.root.clone(), |dir, part| dir.join(part))
    }

    /// Relative paths of the albums the master knows, sorted.
    pub fn album_paths(&self) -> Result<Vec<String>> {
        let mut statement = self
            .conn
            .prepare("SELECT path FROM albums ORDER BY path")
            .map_err(Error::db(&self.db_path))?;
        statement
            .query_map([], |row| row.get(0))
            .and_then(|rows| rows.collect())
            .map_err(Error::db(&self.db_path))
    }

    pub fn file_count(&self) -> Result<u64> {
        self.conn
            .query_row("SELECT count(*) FROM files", [], |row| row.get::<_, i64>(0))
            .map(|count| count as u64)
            .map_err(Error::db(&self.db_path))
    }

    /// Every album with its number of photos, sorted by path.
    pub fn albums(&self) -> Result<Vec<AlbumInfo>> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT a.path, count(DISTINCT lower(f.stem)),
                        min(substr(f.taken_at, 1, 10)), max(substr(f.taken_at, 1, 10)),
                        (SELECT count(*) FROM annotations n
                         WHERE n.album_id = a.id AND n.stars > 0),
                        (SELECT total(n.stars) FROM annotations n WHERE n.album_id = a.id)
                 FROM albums a LEFT JOIN files f ON f.album_id = a.id
                 GROUP BY a.id ORDER BY a.path",
            )
            .map_err(Error::db(&self.db_path))?;
        type Row = (String, i64, [Option<String>; 2], Stars);
        let rows: Vec<Row> = statement
            .query_map([], |row| {
                let given = Stars {
                    photos: row.get::<_, i64>(4)? as u64,
                    sum: row.get::<_, f64>(5)? as u64,
                };
                let days = [row.get(2)?, row.get(3)?];
                Ok((row.get(0)?, row.get(1)?, days, given))
            })
            .and_then(|rows| rows.collect())
            .map_err(Error::db(&self.db_path))?;
        let bad = |value: String| Error::BadValue {
            path: self.db_path.clone(),
            value,
        };
        let day = |day: Option<String>| {
            day.map(|day| NaiveDate::parse_from_str(&day, DAY_FORMAT).map_err(|_| bad(day)))
                .transpose()
        };
        rows.into_iter()
            .map(|(path, photos, [first, last], given)| {
                let target = AlbumTarget::from_relative_path(&path).ok_or_else(|| bad(path))?;
                Ok(AlbumInfo {
                    target,
                    photos: photos as u64,
                    taken: day(first)?.zip(day(last)?),
                    given,
                })
            })
            .collect()
    }

    /// What each folder of photos weighs, and how many of them were measured.
    pub(crate) fn album_sizes(&self) -> Result<Vec<AlbumSize>> {
        self.conn
            .prepare(
                "SELECT path,
                        (SELECT coalesce(sum(size), 0) FROM files WHERE album_id = a.id),
                        (SELECT count(*) FROM measures WHERE album_id = a.id)
                 FROM albums a ORDER BY path",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| {
                        Ok(AlbumSize {
                            folder: row.get(0)?,
                            bytes: row.get::<_, i64>(1)? as u64,
                            analysed: row.get::<_, i64>(2)? as usize,
                        })
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// Writes a copy of this database, whole even while it is written to.
    pub(crate) fn copy_to(&self, path: &Path) -> Result<()> {
        let to = path.to_str().ok_or_else(|| Error::BadValue {
            path: path.to_path_buf(),
            value: path.display().to_string(),
        })?;
        self.conn
            .execute("VACUUM INTO ?1", [to])
            .map(|_| ())
            .map_err(Error::db(&self.db_path))
    }

    /// The folder of each photo that matches a search, with what tells it
    /// from the photos of any drive.
    pub(crate) fn ids_matching(&self, search: &Search) -> Result<Vec<(String, u64)>> {
        let found = self.photos_matching(search)?;
        if found.is_empty() {
            return Ok(Vec::new());
        }
        let ids: HashMap<(String, String), u64> = self
            .conn
            .prepare(
                // As `one_file_of_each_photo` chooses it.
                "SELECT a.path, lower(f.stem), f.sha256, min((f.kind = 'raw') || f.sha256)
                 FROM files f JOIN albums a ON a.id = f.album_id
                 GROUP BY f.album_id, lower(f.stem)",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| {
                        let sha256: String = row.get(2)?;
                        Ok(((row.get(0)?, row.get(1)?), seen_id(&sha256)))
                    })?
                    .filter_map(|row| match row {
                        Ok((photo, id)) => Some(Ok((photo, id?))),
                        Err(error) => Some(Err(error)),
                    })
                    .collect()
            })
            .map_err(Error::db(&self.db_path))?;
        let id = |photo: PhotoRow| {
            // Lowered as SQLite does, which leaves accented letters alone.
            let key = (photo.album, photo.stem.to_ascii_lowercase());
            ids.get(&key).copied().map(|id| (key.0, id))
        };
        Ok(found.into_iter().filter_map(id).collect())
    }

    /// Every file of the drive, with those in the trash of an album: thrown
    /// away, they are not to be imported again.
    pub(crate) fn files_known(&self) -> Result<Vec<KnownThere>> {
        self.files_known_in(None)
    }

    /// Those of one folder, or of all.
    fn files_known_in(&self, folder: Option<&str>) -> Result<Vec<KnownThere>> {
        self.conn
            .prepare(
                "WITH wanted AS (SELECT id FROM albums WHERE ?1 IS NULL OR path = ?1)
                 SELECT name, size, mtime, taken_at FROM files
                 WHERE album_id IN wanted
                 UNION ALL
                 SELECT name, size, NULL, taken_at FROM trashed
                 WHERE album_id IN wanted",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([folder], |row| {
                        Ok(KnownThere {
                            name: row.get(0)?,
                            size: row.get::<_, i64>(1)? as u64,
                            mtime: row.get(2)?,
                            taken_at: row.get(3)?,
                        })
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// The files of the album of that name, whatever its case, with those in
    /// its trash; `None` when the drive has no such album.
    pub(crate) fn files_of_album_named(&self, name: &str) -> Result<Option<Vec<KnownThere>>> {
        let Some(name) = self.album_named(name)? else {
            return Ok(None);
        };
        let mut files = Vec::new();
        for folder in self.folders_of_album(&name)? {
            files.extend(self.files_known_in(Some(&folder.relative_path()))?);
        }
        Ok(Some(files))
    }

    /// One file of each photo: the raw file only stands for a photo that has
    /// no other, so that a copy without the raw files is known as one.
    pub(crate) fn one_file_of_each_photo(
        &self,
        left_out: &BTreeSet<String>,
    ) -> Result<Vec<OneFile>> {
        let error = || Error::db(&self.db_path);
        let mut out = HashSet::new();
        if !left_out.is_empty() {
            let mut statement = self
                .conn
                .prepare(
                    "SELECT a.path || '/' || f.name, a.id, lower(f.stem)
                     FROM files f JOIN albums a ON a.id = f.album_id",
                )
                .map_err(error())?;
            let mut rows = statement.query([]).map_err(error())?;
            while let Some(row) = rows.next().map_err(error())? {
                let place: String = row.get(0).map_err(error())?;
                if left_out.contains(&place) {
                    let photo: (i64, String) =
                        (row.get(1).map_err(error())?, row.get(2).map_err(error())?);
                    out.insert(photo);
                }
            }
        }
        let photos: Vec<((i64, String), OneFile)> = self
            .conn
            .prepare(
                // Of the columns beside min(), SQLite gives those of its row.
                "SELECT f.album_id, lower(f.stem), a.path, f.sha256, f.taken_at,
                        min((f.kind = 'raw') || f.sha256)
                 FROM files f JOIN albums a ON a.id = f.album_id
                 GROUP BY f.album_id, lower(f.stem)",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| {
                        let file = OneFile {
                            folder: row.get(2)?,
                            sha256: row.get(3)?,
                            taken_at: row.get(4)?,
                        };
                        Ok(((row.get(0)?, row.get(1)?), file))
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(error())?;
        Ok(photos
            .into_iter()
            .filter(|(photo, _)| !out.contains(photo))
            .map(|(_, file)| file)
            .collect())
    }

    /// What the files of the photos weigh together.
    pub(crate) fn weight(&self) -> Result<u64> {
        self.conn
            .query_row("SELECT coalesce(sum(size), 0) FROM files", [], |row| {
                row.get::<_, i64>(0)
            })
            .map(|bytes| bytes as u64)
            .map_err(Error::db(&self.db_path))
    }

    /// The names of the albums: one may be several folders, a day in each.
    pub(crate) fn album_names(&self) -> Result<BTreeSet<String>> {
        Ok(self
            .album_paths()?
            .iter()
            .filter_map(|path| {
                AlbumTarget::from_relative_path(path)?
                    .name()
                    .map(str::to_string)
            })
            .collect())
    }

    /// What the drive holds, in numbers; its countries are those of the
    /// places named in `language`.
    pub fn counts(&self, language: &str) -> Result<Counts> {
        let albums = self.album_names()?.len();
        let marked = self.photos_marked()?.len();
        let trash = self.photos_in_trash()?;
        self.conn
            .query_row(
                "SELECT (SELECT count(DISTINCT camera) FROM how_taken),
                        (SELECT count(DISTINCT lens) FROM how_taken),
                        (SELECT count(DISTINCT p.country) FROM files f JOIN places p
                           ON p.latitude = f.place_latitude AND p.longitude = f.place_longitude
                          WHERE p.language = ?1 AND p.country <> ''),
                        (SELECT count(*) FROM faces WHERE NOT ignored),
                        (SELECT count(DISTINCT lower(word)) FROM keywords)",
                [language],
                |row| {
                    let number = |index| row.get::<_, i64>(index).map(|count| count as usize);
                    Ok(Counts {
                        albums,
                        cameras: number(0)?,
                        lenses: number(1)?,
                        countries: number(2)?,
                        faces: number(3)?,
                        keywords: number(4)?,
                        marked,
                        trashed: trash.photos.len(),
                        trashed_bytes: trash.bytes,
                    })
                },
            )
            .map_err(Error::db(&self.db_path))
    }

    /// The photos marked for the trash in all the albums, each by its
    /// folder and its name.
    pub fn photos_marked(&self) -> Result<Vec<(String, String)>> {
        self.conn
            .prepare(
                "SELECT DISTINCT a.path, f.stem FROM files f JOIN albums a ON a.id = f.album_id
                 WHERE f.marked ORDER BY a.path, f.stem",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                    .collect()
            })
            .map_err(Error::db(&self.db_path))
    }

    /// What the trashes of all the albums hold.
    pub fn photos_in_trash(&self) -> Result<InTrash> {
        let files: Vec<(String, String, i64)> = self
            .conn
            .prepare(
                "SELECT a.path, t.name, t.size FROM trashed t JOIN albums a ON a.id = t.album_id
                 ORDER BY a.path, t.name",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                    .collect()
            })
            .map_err(Error::db(&self.db_path))?;
        // A photo and its raw file, which is in a folder of its own, are one.
        let photos: BTreeMap<(String, String), String> = files
            .iter()
            .map(|(folder, name, _)| {
                let stem = split_extension(file_part(name)).0;
                ((folder.clone(), stem.to_lowercase()), stem.to_string())
            })
            .collect();
        Ok(InTrash {
            photos: photos
                .into_iter()
                .map(|((folder, _), stem)| (folder, stem))
                .collect(),
            bytes: files.iter().map(|&(_, _, size)| size as u64).sum(),
        })
    }

    /// When the oldest and the latest photos were taken, as stored, or `None`
    /// for a drive without photos.
    pub fn date_range(&self) -> Result<Option<(String, String)>> {
        self.conn
            .query_row(
                "SELECT min(taken_at), max(taken_at) FROM files
                 WHERE kind IN ('jpeg', 'raw')",
                [],
                |row| {
                    let oldest: Option<String> = row.get(0)?;
                    let latest: Option<String> = row.get(1)?;
                    Ok(oldest.zip(latest))
                },
            )
            .map_err(Error::db(&self.db_path))
    }

    /// Some of the pictures of the drive, spread over the time they were
    /// taken in: to tell what is usual among them.
    pub fn some_pictures(&self, count: usize) -> Result<Vec<PathBuf>> {
        const PICTURES: &str = "FROM files f JOIN albums a ON a.id = f.album_id
                                WHERE f.kind IN ('jpeg', 'heif')";
        let held: usize = self
            .conn
            .query_row(&format!("SELECT count(*) {PICTURES}"), [], |row| {
                row.get::<_, i64>(0)
            })
            .map_err(Error::db(&self.db_path))? as usize;
        let mut statement = self
            .conn
            .prepare(&format!(
                "SELECT a.path, f.name {PICTURES} ORDER BY f.taken_at, f.name LIMIT 1 OFFSET ?1"
            ))
            .map_err(Error::db(&self.db_path))?;
        (0..count.min(held))
            .map(|index| {
                statement
                    .query_row([(index * held / count.min(held)) as i64], |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                    })
                    .map(|(album, name)| self.root.join(album).join(name))
                    .map_err(Error::db(&self.db_path))
            })
            .collect()
    }

    /// The photos that stand for the drive: the latest one of each of its
    /// three latest albums, then the oldest one of all, then other recent
    /// ones when that makes fewer than four.
    pub fn cover_files(&self) -> Result<Vec<PathBuf>> {
        const PHOTO: &str = "kind IN ('jpeg', 'raw')";
        let latest = format!(
            "SELECT a.path, f.name FROM albums a JOIN files f ON f.id = (
                 SELECT id FROM files WHERE album_id = a.id AND {PHOTO}
                 ORDER BY taken_at DESC, name DESC LIMIT 1)
             ORDER BY f.taken_at DESC LIMIT 3"
        );
        let oldest = format!(
            "SELECT a.path, f.name FROM files f JOIN albums a ON a.id = f.album_id
             WHERE f.{PHOTO} ORDER BY f.taken_at, f.name LIMIT 1"
        );
        // More than are needed: some are photos already chosen.
        let recent = format!(
            "SELECT a.path, f.name FROM files f JOIN albums a ON a.id = f.album_id
             WHERE f.{PHOTO} ORDER BY f.taken_at DESC, f.name DESC LIMIT 16"
        );
        let mut chosen = Vec::new();
        for query in [latest, oldest, recent] {
            let mut statement = self
                .conn
                .prepare(&query)
                .map_err(Error::db(&self.db_path))?;
            let found: Vec<(String, String)> = statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                .and_then(|rows| rows.collect())
                .map_err(Error::db(&self.db_path))?;
            chosen.push(
                found
                    .into_iter()
                    .map(|(album, name)| self.root.join(album).join(name))
                    .collect::<Vec<_>>(),
            );
        }
        let recent = chosen.pop().unwrap_or_default();
        let mut covers = chosen.concat();
        crate::glance::fill_covers(&mut covers, recent);
        Ok(covers)
    }

    /// The photos that stand for what an online storage holds of the drive,
    /// chosen as those of [`Library::cover_files`] among those `held`, each
    /// told as [`crate::tally::Seen`] does.
    pub fn cover_files_among(&self, held: &HashSet<u64>) -> Result<Vec<PathBuf>> {
        let photos: Vec<(String, String, String)> = self
            .conn
            .prepare(
                "SELECT a.path, f.name, f.sha256 FROM files f JOIN albums a ON a.id = f.album_id
                 WHERE f.kind IN ('jpeg', 'raw') ORDER BY f.taken_at DESC, f.name DESC",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))?;
        let there: Vec<(String, PathBuf)> = photos
            .into_iter()
            .filter(|(_, _, sha256)| seen_id(sha256).is_some_and(|id| held.contains(&id)))
            .map(|(album, name, _)| {
                let file = self.root.join(&album).join(name);
                (album, file)
            })
            .collect();
        let mut albums = HashSet::new();
        let latest = there.iter().filter(|(album, _)| albums.insert(album));
        let mut covers: Vec<PathBuf> = latest.map(|(_, file)| file.clone()).take(3).collect();
        let oldest = there.last().map(|(_, file)| file.clone());
        let recent = there.iter().map(|(_, file)| file.clone());
        crate::glance::fill_covers(&mut covers, oldest.into_iter().chain(recent));
        Ok(covers)
    }

    /// One file of each photo that is not marked for the trash, as its folder,
    /// its name and its checksum, by date. The raw file only stands for a
    /// photo that has no other.
    pub(crate) fn photos_to_show(&self) -> Result<Vec<(String, String, String)>> {
        self.conn
            .prepare(
                // Of the columns beside min(), SQLite gives those of its row.
                "SELECT a.path, f.name, f.sha256, min((f.kind = 'raw') || f.sha256)
                 FROM files f JOIN albums a ON a.id = f.album_id
                 WHERE f.kind IN ('jpeg', 'raw') AND NOT f.marked
                 GROUP BY f.album_id, lower(f.stem) ORDER BY f.taken_at, f.name",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                    .collect()
            })
            .map_err(Error::db(&self.db_path))
    }

    /// The months in which photos were taken, as `(year, month, photos)`.
    pub fn months(&self) -> Result<Vec<(i32, u32, u64)>> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT CAST(substr(taken_at, 1, 4) AS INTEGER),
                        CAST(substr(taken_at, 6, 2) AS INTEGER),
                        count(DISTINCT album_id || '/' || lower(stem))
                 FROM files GROUP BY 1, 2 ORDER BY 1, 2",
            )
            .map_err(Error::db(&self.db_path))?;
        statement
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get::<_, i64>(2)? as u64))
            })
            .and_then(|rows| rows.collect())
            .map_err(Error::db(&self.db_path))
    }

    /// The keywords given to photos of the drive, sorted, each with how many
    /// photos have it. A keyword is one whatever the case of its ASCII
    /// letters, and is written as the one of its spellings that sorts first.
    pub fn keywords(&self) -> Result<Vec<(String, u64)>> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT min(word), count(DISTINCT album_id || '/' || lower(stem))
                 FROM keywords GROUP BY lower(word) ORDER BY lower(word)",
            )
            .map_err(Error::db(&self.db_path))?;
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get::<_, i64>(1)? as u64)))
            .and_then(|rows| rows.collect())
            .map_err(Error::db(&self.db_path))
    }

    /// The photos that have one of these keywords, each by the path of its
    /// album and its name.
    pub(crate) fn having_a_keyword(&self, words: &[String]) -> Result<Vec<(String, String)>> {
        let words: HashSet<String> = words.iter().map(|word| word.to_ascii_lowercase()).collect();
        let mut having = Vec::new();
        self.each_keyword(&mut |album, stem, word| {
            let photo = (album.to_string(), stem.to_string());
            if words.contains(word) && having.last() != Some(&photo) {
                having.push(photo);
            }
        })?;
        Ok(having)
    }

    /// How many photos are under each line of a tree of keywords: `lines_of`
    /// gives the lines a keyword, in small letters, stands under. A photo
    /// with several keywords under a line counts once there.
    pub fn count_keywords_under<K: Eq + std::hash::Hash>(
        &self,
        lines_of: impl Fn(&str) -> Vec<K>,
    ) -> Result<HashMap<K, u64>> {
        let mut counts: HashMap<K, u64> = HashMap::new();
        let mut photo = (String::new(), String::new());
        let mut lines: HashSet<K> = HashSet::new();
        self.each_keyword(&mut |album, stem, word| {
            if (photo.0.as_str(), photo.1.as_str()) != (album, stem) {
                photo = (album.to_string(), stem.to_string());
                for line in lines.drain() {
                    *counts.entry(line).or_default() += 1;
                }
            }
            lines.extend(lines_of(word));
        })?;
        for line in lines {
            *counts.entry(line).or_default() += 1;
        }
        Ok(counts)
    }

    /// Goes through the keywords of every photo, photo by photo: the path of
    /// its album, its name, and a keyword in small letters.
    fn each_keyword(&self, told: &mut dyn FnMut(&str, &str, &str)) -> Result<()> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT a.path, k.stem, lower(k.word) FROM keywords k
                 JOIN albums a ON a.id = k.album_id ORDER BY k.album_id, k.stem",
            )
            .map_err(Error::db(&self.db_path))?;
        let mut rows = statement.query([]).map_err(Error::db(&self.db_path))?;
        while let Some(row) = rows.next().map_err(Error::db(&self.db_path))? {
            let text = |column: usize| {
                row.get_ref(column)
                    .and_then(|value| value.as_str().map_err(rusqlite::Error::from))
                    .map_err(Error::db(&self.db_path))
            };
            told(text(0)?, text(1)?, text(2)?);
        }
        Ok(())
    }

    /// The photos that have one of these keywords, whatever the case of
    /// their ASCII letters.
    pub fn photos_with_keywords(&self, words: &[String]) -> Result<Vec<PhotoRow>> {
        let marks = vec!["?"; words.len()].join(", ");
        let words: Vec<String> = words.iter().map(|word| word.to_ascii_lowercase()).collect();
        let values: Vec<&dyn ToSql> = words.iter().map(|word| word as &dyn ToSql).collect();
        self.photos_where(
            &format!(
                "EXISTS (SELECT 1 FROM keywords k
                         WHERE k.album_id = f.album_id AND lower(k.stem) = lower(f.stem)
                           AND lower(k.word) IN ({marks}))"
            ),
            &values,
        )
    }

    /// The cameras that took photos of the drive, sorted, each with how
    /// many photos it took, then how many photos and films do not say what
    /// took them.
    pub fn cameras(&self) -> Result<(Vec<(String, u64)>, u64)> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT camera, count(*) FROM how_taken WHERE camera IS NOT NULL
                 GROUP BY camera ORDER BY lower(camera), camera",
            )
            .map_err(Error::db(&self.db_path))?;
        let cameras: Vec<(String, u64)> = statement
            .query_map([], |row| Ok((row.get(0)?, row.get::<_, i64>(1)? as u64)))
            .and_then(|rows| rows.collect())
            .map_err(Error::db(&self.db_path))?;
        let photos: i64 = self
            .conn
            .query_row(
                "SELECT count(DISTINCT album_id || '/' || lower(stem)) FROM files",
                [],
                |row| row.get(0),
            )
            .map_err(Error::db(&self.db_path))?;
        let said: u64 = cameras.iter().map(|(_, count)| count).sum();
        Ok((cameras, (photos as u64).saturating_sub(said)))
    }

    /// The lenses each camera of the drive took photos with, sorted by
    /// camera then lens, each with how many photos. No lens is what the
    /// photos of a camera that do not say theirs go under, last of it.
    pub fn lenses(&self) -> Result<Vec<(String, Option<String>, u64)>> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT camera, lens, count(*) FROM how_taken WHERE camera IS NOT NULL
                 GROUP BY camera, lens
                 ORDER BY lower(camera), camera, lens IS NULL, lower(lens), lens",
            )
            .map_err(Error::db(&self.db_path))?;
        statement
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get::<_, i64>(2)? as u64))
            })
            .and_then(|rows| rows.collect())
            .map_err(Error::db(&self.db_path))
    }

    /// The lenses without contacts photos of the drive name, by name: those
    /// a photo whose camera knew nothing of its lens may have been taken
    /// with. One keeps its place when no photo is left to it.
    pub fn lenses_without_contacts(&self) -> Result<Vec<KnownLens>> {
        let ratios = lens_ratio::read(&self.root)?;
        let lenses: Vec<(String, Option<f64>)> = self
            .conn
            .prepare(
                "SELECT name, max(focal) FROM (
                     SELECT lens AS name, focal_length AS focal FROM how_taken
                     WHERE aperture IS NULL AND lens IS NOT NULL
                     UNION ALL
                     SELECT file_lens, file_focal FROM how_taken
                     WHERE aperture IS NULL AND file_lens IS NOT NULL)
                 GROUP BY name ORDER BY lower(name), name",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))?;
        Ok(lenses
            .into_iter()
            .map(|(name, focal)| KnownLens {
                ratio: ratios.ratio(&name),
                lens: SaidLens::new(&name, focal),
            })
            .collect())
    }

    /// The photos whose camera knew nothing of the lens: the relative path of
    /// the album, the name of the photo, then the lens its file names, if any.
    /// Those of no camera are pictures that come from elsewhere.
    pub fn photos_without_contacts(&self) -> Result<Vec<(String, String, Option<String>)>> {
        self.conn
            .prepare(
                "SELECT a.path, h.stem, h.file_lens FROM how_taken h
                 JOIN albums a ON a.id = h.album_id
                 WHERE h.aperture IS NULL AND h.camera IS NOT NULL",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// The photos that probably name the wrong lens: see [`lens_check`].
    pub fn lens_doubts(&self) -> Result<Vec<Doubt>> {
        let known = self.lenses_without_contacts()?;
        // A lens is only taken for another one.
        if known.len() < 2 {
            return Ok(Vec::new());
        }
        let shots: Vec<Shot> = self
            .conn
            .prepare(
                // Only the albums that hold such a photo are read; what is
                // beside it is there too.
                "WITH held AS (SELECT DISTINCT album_id FROM how_taken
                               WHERE aperture IS NULL AND file_lens IS NOT NULL),
                      shot AS (SELECT album_id, stem, unixepoch(min(taken_at)) AS at FROM files
                               WHERE dated AND album_id IN held GROUP BY album_id, stem)
                 SELECT a.path, h.stem, COALESCE(h.camera, ''), f.at,
                        CASE WHEN h.aperture IS NULL THEN h.file_lens END,
                        CASE WHEN h.lens_said THEN COALESCE(h.lens, '') END, h.squeezed, h.face_on_film
                 FROM shot f
                 JOIN how_taken h ON h.album_id = f.album_id AND h.stem = f.stem
                 JOIN albums a ON a.id = h.album_id
                 ORDER BY 3, 4, h.stem",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| {
                        Ok(Shot {
                            album: row.get(0)?,
                            stem: row.get(1)?,
                            camera: row.get(2)?,
                            taken_at: row.get(3)?,
                            unchecked_lens: row.get(4)?,
                            said: row.get(5)?,
                            look: Look {
                                squeezed: row.get(6)?,
                                face_on_film: row.get(7)?,
                            },
                        })
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))?;
        Ok(lens_check::doubts(&shots, &known))
    }

    /// The photos taken with a lens, each by the path of its album and its
    /// name.
    pub(crate) fn taken_with(&self, lens: &str) -> Result<Vec<(String, String)>> {
        self.conn
            .prepare(
                "SELECT a.path, h.stem FROM how_taken h JOIN albums a ON a.id = h.album_id
                 WHERE h.lens = ?1 ORDER BY a.path, h.stem",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([lens], |row| Ok((row.get(0)?, row.get(1)?)))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// The photos that have a keyword, whatever the case of its ASCII letters.
    pub fn photos_with_keyword(&self, word: &str) -> Result<Vec<PhotoRow>> {
        self.photos_where(
            "EXISTS (SELECT 1 FROM keywords k
                     WHERE k.album_id = f.album_id AND lower(k.stem) = lower(f.stem)
                       AND lower(k.word) = lower(?1))",
            &[&word],
        )
    }

    /// The photos that match every term of a search. A word matches a
    /// keyword of the photo, or part of its title or caption, or what is
    /// written on it. Capitals and accents do not count.
    pub fn photos_matching(&self, search: &Search) -> Result<Vec<PhotoRow>> {
        self.photos_matching_within(search, true, true)
    }

    /// The same, a plain word being looked for among the names of `people`
    /// and in the `text` written on photos only if asked: finding a photo by
    /// them tells them.
    pub fn photos_matching_within(
        &self,
        search: &Search,
        people: bool,
        text: bool,
    ) -> Result<Vec<PhotoRow>> {
        let search = search.with_names(|name| self.is_named(name))?;
        // What is said of the photo of a file; a photo nothing is said of
        // has no row, which is no star and no label.
        let said = |column: &str, nothing: &str| {
            format!(
                "COALESCE((SELECT n.{column} FROM annotations n
                           WHERE n.album_id = f.album_id AND lower(n.stem) = lower(f.stem)),
                          {nothing})"
            )
        };
        // The stars of a photo are those it was given, or failing that
        // those rangée gives it by itself.
        let shown_stars = format!(
            "COALESCE(NULLIF({}, 0),
                      (SELECT m.stars FROM measures m
                       WHERE m.album_id = f.album_id AND lower(m.stem) = lower(f.stem)),
                      0)",
            said("stars", "0")
        );
        // What took the photo of a file, where `it` holds.
        let taken = |it: &str| {
            format!(
                "EXISTS (SELECT 1 FROM how_taken h
                         WHERE h.album_id = f.album_id AND lower(h.stem) = lower(f.stem)
                           AND {it})"
            )
        };
        // The photos on which this is written are looked for once, not for
        // each file.
        let written = |at: usize| {
            format!(
                "(f.album_id, lower(f.stem)) IN
                     (SELECT w.album_id, lower(w.stem) FROM written w WHERE says(w.lines, ?{at}))"
            )
        };
        let mut conditions = Vec::new();
        let mut values: Vec<Box<dyn ToSql>> = Vec::new();
        for term in &search.terms {
            let at = values.len() + 1;
            match term {
                Term::Stars(stars) => {
                    conditions.push(format!("{shown_stars} = ?{at}"));
                    values.push(Box::new(*stars));
                }
                Term::StarsAtLeast(stars) => {
                    conditions.push(format!("{shown_stars} >= ?{at}"));
                    values.push(Box::new(*stars));
                }
                Term::Label(label) => {
                    conditions.push(format!("{} = ?{at}", said("label", "''")));
                    values.push(Box::new(label.map_or("", Label::as_str)));
                }
                Term::Person(name) | Term::PersonIs(name) => {
                    let (compared, name) = match term {
                        Term::PersonIs(_) => ("lower", name.to_ascii_lowercase()),
                        _ => ("plain", plain(name)),
                    };
                    conditions.push(format!(
                        "EXISTS (SELECT 1 FROM faces p
                                 WHERE p.album_id = f.album_id AND lower(p.stem) = lower(f.stem)
                                   AND NOT p.ignored AND {compared}(p.person) = ?{at})"
                    ));
                    values.push(Box::new(name));
                }
                Term::Camera(None) => {
                    conditions.push(format!("NOT {}", taken("h.camera IS NOT NULL")));
                }
                Term::Camera(Some(part)) => {
                    conditions.push(taken(&format!(
                        "h.camera IS NOT NULL AND instr(plain(h.camera), ?{at}) > 0"
                    )));
                    values.push(Box::new(plain(part)));
                }
                Term::CameraIs(camera) => {
                    conditions.push(taken(&format!("lower(h.camera) = lower(?{at})")));
                    values.push(Box::new(camera.clone()));
                }
                Term::Lens(None) => {
                    conditions.push(format!("NOT {}", taken("h.lens IS NOT NULL")));
                }
                Term::Lens(Some(part)) => {
                    conditions.push(taken(&format!(
                        "h.lens IS NOT NULL AND instr(plain(h.lens), ?{at}) > 0"
                    )));
                    values.push(Box::new(plain(part)));
                }
                Term::LensIs(lens) => {
                    conditions.push(taken(&format!("lower(h.lens) = lower(?{at})")));
                    values.push(Box::new(lens.clone()));
                }
                Term::Flash(fired) => {
                    conditions.push(taken(&format!("h.flash = ?{at}")));
                    values.push(Box::new(*fired));
                }
                Term::Taken(from, to) => {
                    // Each as long as it was typed: a year holds its days.
                    conditions.push(format!(
                        "substr(f.taken_at, 1, length(?{at})) >= ?{at}
                         AND substr(f.taken_at, 1, length(?{to})) <= ?{to}",
                        to = at + 1
                    ));
                    values.push(Box::new(from.clone()));
                    values.push(Box::new(to.clone()));
                }
                Term::Place(part) => {
                    conditions.push(format!(
                        "EXISTS (SELECT 1 FROM places p
                                 WHERE p.latitude = f.place_latitude
                                   AND p.longitude = f.place_longitude
                                   AND (instr(plain(p.country), ?{at}) > 0
                                        OR instr(plain(p.city), ?{at}) > 0
                                        OR instr(plain(p.district), ?{at}) > 0))"
                    ));
                    values.push(Box::new(plain(part)));
                }
                Term::Text(words) => {
                    conditions.push(written(at));
                    values.push(Box::new(words.clone()));
                }
                Term::Video(wanted) => {
                    let film = crate::film::FILM_EXTENSIONS
                        .map(|extension| format!("lower(v.name) LIKE '%.{extension}'"))
                        .join(" OR ");
                    conditions.push(format!(
                        "{} (SELECT 1 FROM files v
                             WHERE v.album_id = f.album_id AND lower(v.stem) = lower(f.stem)
                               AND ({film}))",
                        if *wanted { "EXISTS" } else { "NOT EXISTS" }
                    ));
                }
                Term::Setting(setting, least, most) => {
                    let column = match setting {
                        Setting::Iso => "iso",
                        Setting::Focal => "focal_length",
                        Setting::Aperture => "aperture",
                        Setting::Exposure => "exposure_time",
                    };
                    conditions.push(taken(&format!("h.{column} BETWEEN ?{at} AND ?{}", at + 1)));
                    // What is typed and what the camera wrote are not the
                    // same number to the last digit: 1/250 is one, 0.004
                    // the other.
                    values.push(Box::new(least * (1.0 - SETTING_SLACK)));
                    values.push(Box::new(most * (1.0 + SETTING_SLACK)));
                }
                Term::Word(_) | Term::Named(..) => {
                    let (word, keywords) = match term {
                        Term::Named(word, keywords) => (word, keywords.as_slice()),
                        Term::Word(word) => (word, [].as_slice()),
                        _ => unreachable!("one of the two just matched"),
                    };
                    let others: String = (at + 1..=at + keywords.len())
                        .map(|other| format!(", ?{other}"))
                        .collect();
                    conditions.push(format!(
                        "(EXISTS (SELECT 1 FROM keywords k
                                  WHERE k.album_id = f.album_id AND lower(k.stem) = lower(f.stem)
                                    AND plain(k.word) IN (?{at}{others}))
                          OR ({people} AND EXISTS (SELECT 1 FROM faces p
                                     WHERE p.album_id = f.album_id AND lower(p.stem) = lower(f.stem)
                                       AND NOT p.ignored
                                       AND instr(plain(p.person), ?{at}) > 0))
                          OR instr(plain({}), ?{at}) > 0
                          OR instr(plain({}), ?{at}) > 0
                          OR ({text} AND {}))",
                        said("title", "''"),
                        said("caption", "''"),
                        written(at)
                    ));
                    values.push(Box::new(plain(word)));
                    for keyword in keywords {
                        values.push(Box::new(plain(keyword)));
                    }
                }
            }
        }
        let values: Vec<&dyn ToSql> = values.iter().map(Box::as_ref).collect();
        self.photos_where(&conditions.join(" AND "), &values)
    }

    /// Whether someone has this very name, whatever the case of its ASCII
    /// letters.
    pub(crate) fn is_named(&self, name: &str) -> Result<bool> {
        self.conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM faces
                                WHERE NOT ignored AND lower(person) = lower(?1))",
                [name],
                |row| row.get(0),
            )
            .map_err(Error::db(&self.db_path))
    }

    pub fn photos_in_album(&self, album_path: &str) -> Result<Vec<PhotoRow>> {
        self.photos_where("a.path = ?1", &[&album_path])
    }

    /// The photos of every folder under a folder of the drive, told by its
    /// path: all those of an album that has one folder per day, or of one
    /// of its years or months.
    pub fn photos_under(&self, folder: &str) -> Result<Vec<PhotoRow>> {
        // Not `LIKE`: a name may hold `%` or `_`.
        self.photos_where("substr(a.path, 1, length(?1) + 1) = ?1 || '/'", &[&folder])
    }

    /// Every photo of the drive, the latest first.
    pub fn photos_newest_first(&self) -> Result<Vec<PhotoRow>> {
        let mut photos = self.photos_where("1", &[])?;
        photos.reverse();
        Ok(photos)
    }

    /// The size of each file of a photo with its format (`jpg`, `raw`), the
    /// one to look at first. The copies other software exported of it are
    /// among them.
    pub fn file_sizes(&self, album_path: &str, stem: &str) -> Result<Vec<(String, u64)>> {
        let rows: Vec<(Option<String>, String, i64)> = self
            .conn
            .prepare(
                "SELECT f.kind, f.name, f.size FROM files f JOIN albums a ON a.id = f.album_id
                 WHERE a.path = ?1 AND lower(f.stem) = lower(?2)
                 UNION ALL
                 SELECT NULL, s.name, s.size FROM sidecars s JOIN albums a ON a.id = s.album_id
                 WHERE a.path = ?1 AND lower(s.stem) = lower(?2) AND s.name NOT LIKE '%.xmp'
                 ORDER BY 2",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([album_path, stem], |row| {
                        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                    })?
                    .collect()
            })
            .map_err(Error::db(&self.db_path))?;
        let mut files = Vec::with_capacity(rows.len());
        for (kind, name, size) in rows {
            let kind = match kind {
                Some(kind) => Kind::parse(&kind).ok_or_else(|| Error::BadValue {
                    path: self.db_path.clone(),
                    value: kind,
                })?,
                // An exported copy: its name tells what it is.
                None => Kind::of(&name),
            };
            files.push((kind, format_label(kind, &name), size as u64));
        }
        files.sort_by_key(|(kind, ..)| kind.rank());
        Ok(files
            .into_iter()
            .map(|(_, format, size)| (format, size))
            .collect())
    }

    /// The years in which photos were taken, as `(year, photos)`.
    pub fn years(&self) -> Result<Vec<(i32, u64)>> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT CAST(substr(taken_at, 1, 4) AS INTEGER),
                        count(DISTINCT album_id || '/' || lower(stem))
                 FROM files GROUP BY 1 ORDER BY 1",
            )
            .map_err(Error::db(&self.db_path))?;
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get::<_, i64>(1)? as u64)))
            .and_then(|rows| rows.collect())
            .map_err(Error::db(&self.db_path))
    }

    /// The days on which photos were taken, as `(day, photos)`.
    pub fn days(&self) -> Result<Vec<(NaiveDate, u64)>> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT substr(taken_at, 1, 10),
                        count(DISTINCT album_id || '/' || lower(stem))
                 FROM files GROUP BY 1 ORDER BY 1",
            )
            .map_err(Error::db(&self.db_path))?;
        let rows: Vec<(String, i64)> = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .and_then(|rows| rows.collect())
            .map_err(Error::db(&self.db_path))?;
        rows.into_iter()
            .map(|(day, photos)| {
                NaiveDate::parse_from_str(&day, DAY_FORMAT)
                    .map(|day| (day, photos as u64))
                    .map_err(|_| Error::BadValue {
                        path: self.db_path.clone(),
                        value: day,
                    })
            })
            .collect()
    }

    pub fn photos_in_year(&self, year: i32) -> Result<Vec<PhotoRow>> {
        self.photos_where("substr(f.taken_at, 1, 4) = ?1", &[&format!("{year:04}")])
    }

    pub fn photos_on_day(&self, day: NaiveDate) -> Result<Vec<PhotoRow>> {
        self.photos_where(
            "substr(f.taken_at, 1, 10) = ?1",
            &[&day.format(DAY_FORMAT).to_string()],
        )
    }

    /// Photos taken during one month, whatever album they are in.
    pub fn photos_in_month(&self, year: i32, month: u32) -> Result<Vec<PhotoRow>> {
        self.photos_where(
            "substr(f.taken_at, 1, 7) = ?1",
            &[&format!("{year:04}-{month:02}")],
        )
    }

    fn photos_where(&self, condition: &str, values: &[&dyn ToSql]) -> Result<Vec<PhotoRow>> {
        let mut statement = self
            .conn
            .prepare(&format!(
                "SELECT a.path, f.stem, f.name, f.size, f.kind, f.taken_at, f.dated, f.verified_at,
                        f.position_origin, f.imported_at, f.latitude, f.longitude, f.marked
                 FROM files f JOIN albums a ON a.id = f.album_id
                 WHERE {condition} ORDER BY a.path, lower(f.stem), f.name"
            ))
            .map_err(Error::db(&self.db_path))?;
        let rows = statement
            .query_map(values, |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)? as u64,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, bool>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, Option<f64>>(10)?
                        .zip(row.get::<_, Option<f64>>(11)?),
                    row.get::<_, bool>(12)?,
                ))
            })
            .map_err(Error::db(&self.db_path))?;

        // Each group of files sharing an album and a stem is one photo.
        let mut groups: Vec<(PhotoRow, Vec<(Kind, String)>)> = Vec::new();
        for row in rows {
            let (
                album,
                stem,
                name,
                size,
                kind,
                taken_at,
                dated,
                verified_at,
                origin,
                imported_at,
                position,
                marked,
            ) = row.map_err(Error::db(&self.db_path))?;
            let kind = Kind::parse(&kind).ok_or_else(|| Error::BadValue {
                path: self.db_path.clone(),
                value: kind,
            })?;
            let position_origin =
                PositionOrigin::parse(&origin).ok_or_else(|| Error::BadValue {
                    path: self.db_path.clone(),
                    value: origin,
                })?;
            match groups.last_mut() {
                Some((photo, files))
                    if photo.album == album && photo.stem.to_lowercase() == stem.to_lowercase() =>
                {
                    photo.size += size;
                    // A photo is as verified as the least verified of its files.
                    photo.verified_at = photo.verified_at.take().min(verified_at);
                    if imported_at < photo.imported_at {
                        photo.imported_at = imported_at;
                    }
                    photo.position = photo.position.or(position);
                    files.push((kind, name));
                }
                _ => groups.push((
                    PhotoRow {
                        album,
                        stem,
                        taken_at,
                        dated,
                        formats: String::new(),
                        size,
                        preferred_file: String::new(),
                        viewable_file: String::new(),
                        verified_at,
                        position_origin,
                        imported_at,
                        position,
                        marked,
                    },
                    vec![(kind, name)],
                )),
            }
        }
        let mut photos: Vec<PhotoRow> = groups
            .into_iter()
            .map(|(mut photo, mut files)| {
                files.sort_by_key(|(kind, _)| kind.rank());
                photo.formats = files
                    .iter()
                    .map(|(kind, name)| format_label(*kind, name))
                    .collect::<Vec<_>>()
                    .join("+");
                photo.viewable_file = files[0].1.clone();
                photo.preferred_file = files
                    .iter()
                    .find(|(kind, _)| *kind == Kind::Raw)
                    .unwrap_or(&files[0])
                    .1
                    .clone();
                photo
            })
            .collect();
        photos.sort_by(|a, b| {
            (&a.taken_at, &a.album, &a.stem).cmp(&(&b.taken_at, &b.album, &b.stem))
        });
        Ok(photos)
    }

    /// Files of the library having exactly this size: the only ones that can
    /// be identical to a file of that size.
    pub fn find_by_size(&self, size: u64) -> Result<Vec<KnownFile>> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT a.path, f.name, f.sha256 FROM files f JOIN albums a ON a.id = f.album_id
                 WHERE f.size = ?1",
            )
            .map_err(Error::db(&self.db_path))?;
        let rows = statement
            .query_map([size as i64], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(Error::db(&self.db_path))?;
        let mut known = Vec::new();
        for row in rows {
            let (album, name, sha256) = row.map_err(Error::db(&self.db_path))?;
            known.push(KnownFile {
                path: self.root.join(album).join(name),
                sha256,
            });
        }
        Ok(known)
    }

    /// The name kept for a place, in a language, if it was asked before. A
    /// place the service has no name for is kept too, as an unknown one.
    pub fn place_name(&self, place: PlaceKey, language: &str) -> Result<Option<PlaceName>> {
        self.conn
            .query_row(
                "SELECT country, city, district FROM places
                 WHERE latitude = ?1 AND longitude = ?2 AND language = ?3",
                params![place.latitude, place.longitude, language],
                |row| {
                    Ok(PlaceName {
                        country: row.get(0)?,
                        city: row.get(1)?,
                        district: row.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(Error::db(&self.db_path))
    }

    /// The name of the place a photo of an album was taken at, in a
    /// language; `None` when it says no position, or one not named yet.
    pub fn place_of(&self, album: &str, stem: &str, language: &str) -> Result<Option<PlaceName>> {
        let position = self
            .conn
            .query_row(
                "SELECT f.place_latitude, f.place_longitude FROM files f
                 JOIN albums a ON a.id = f.album_id
                 WHERE a.path = ?1 AND lower(f.stem) = lower(?2)
                   AND f.place_latitude IS NOT NULL",
                params![album, stem],
                |row| {
                    Ok(PlaceKey {
                        latitude: row.get(0)?,
                        longitude: row.get(1)?,
                    })
                },
            )
            .optional()
            .map_err(Error::db(&self.db_path))?;
        match position {
            Some(position) => self.place_name(position, language),
            None => Ok(None),
        }
    }

    pub fn remember_place(&self, place: PlaceKey, language: &str, name: &PlaceName) -> Result<()> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO places
                     (latitude, longitude, language, country, city, district)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    place.latitude,
                    place.longitude,
                    language,
                    name.country,
                    name.city,
                    name.district
                ],
            )
            .map(|_| ())
            .map_err(Error::db(&self.db_path))
    }

    /// The places photos of the drive were taken at whose name, in a
    /// language, was never asked.
    pub fn places_to_name(&self, language: &str) -> Result<Vec<PlaceKey>> {
        let mut statement = self
            .conn
            .prepare(&format!(
                "SELECT DISTINCT f.place_latitude, f.place_longitude FROM files f
                 WHERE f.place_latitude IS NOT NULL AND NOT EXISTS ({PLACE_OF_FILE})
                 ORDER BY 1, 2"
            ))
            .map_err(Error::db(&self.db_path))?;
        statement
            .query_map([language], |row| {
                Ok(PlaceKey {
                    latitude: row.get(0)?,
                    longitude: row.get(1)?,
                })
            })
            .and_then(|rows| rows.collect())
            .map_err(Error::db(&self.db_path))
    }

    /// How many photos were taken at each place, as named in a language.
    pub fn photos_by_place(&self, language: &str) -> Result<Vec<(Whereabouts, u64)>> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT f.place_latitude IS NOT NULL, p.country, p.city, p.district,
                        count(DISTINCT f.album_id || '/' || lower(f.stem))
                 FROM files f LEFT JOIN places p
                   ON p.latitude = f.place_latitude AND p.longitude = f.place_longitude
                  AND p.language = ?1
                 GROUP BY 1, 2, 3, 4 ORDER BY 1 DESC, 2, 3, 4",
            )
            .map_err(Error::db(&self.db_path))?;
        let rows: Vec<(Whereabouts, u64)> = statement
            .query_map([language], |row| {
                let name = PlaceName {
                    country: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    city: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    district: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
                };
                let whereabouts = if !row.get::<_, bool>(0)? {
                    Whereabouts::NoPosition
                } else if name.is_unknown() {
                    Whereabouts::Unnamed
                } else {
                    Whereabouts::Named(name)
                };
                Ok((whereabouts, row.get::<_, i64>(4)? as u64))
            })
            .and_then(|rows| rows.collect())
            .map_err(Error::db(&self.db_path))?;
        // A place not asked about yet and one the service has no name for
        // are two rows of the query, and one thing to show.
        let mut counts: Vec<(Whereabouts, u64)> = Vec::new();
        for (whereabouts, photos) in rows {
            match counts.iter_mut().find(|(known, _)| *known == whereabouts) {
                Some((_, count)) => *count += photos,
                None => counts.push((whereabouts, photos)),
            }
        }
        Ok(counts)
    }

    /// The photos taken in a country, or in one of its cities, or in a
    /// district of that city, as named in a language.
    pub fn photos_taken_in(
        &self,
        language: &str,
        country: &str,
        city: Option<&str>,
        district: Option<&str>,
    ) -> Result<Vec<PhotoRow>> {
        self.photos_where(
            &format!(
                "EXISTS ({PLACE_OF_FILE} AND p.country = ?2
                         AND (?3 IS NULL OR p.city = ?3) AND (?4 IS NULL OR p.district = ?4))"
            ),
            &[&language, &country, &city, &district],
        )
    }

    /// The photos that say where they were taken, at places without a name
    /// in a language: not asked yet, or unknown to the service.
    pub fn photos_at_unnamed_places(&self, language: &str) -> Result<Vec<PhotoRow>> {
        self.photos_where(
            &format!(
                "f.place_latitude IS NOT NULL AND NOT EXISTS ({PLACE_OF_FILE}
                     AND (p.country <> '' OR p.city <> '' OR p.district <> ''))"
            ),
            &[&language],
        )
    }

    /// The photos without a position that could take the one of the photo
    /// taken closest to them in time, no more than `longest` before or
    /// after, with the name of that place in a language. Those the user
    /// refused it for are left out.
    ///
    /// As at import, only photos that carry their own shooting time take
    /// part, and a borrowed position is not lent again.
    pub fn photos_that_can_borrow(
        &self,
        longest: TimeDelta,
        language: &str,
    ) -> Result<Vec<Borrowable>> {
        let mut borrowable = Vec::new();
        for (photo, position) in self.offers(longest)? {
            let place = self
                .place_name(PlaceKey::of(position), language)?
                .filter(|name| !name.is_unknown());
            borrowable.push(Borrowable {
                photo,
                position,
                place,
            });
        }
        Ok(borrowable)
    }

    pub fn can_borrow_count(&self, longest: TimeDelta) -> Result<u64> {
        self.offers(longest).map(|offers| offers.len() as u64)
    }

    /// Each photo that can borrow a position, with that position.
    fn offers(&self, longest: TimeDelta) -> Result<Vec<(PhotoRow, (f64, f64))>> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT DISTINCT taken_at, latitude, longitude FROM files
                 WHERE latitude IS NOT NULL AND longitude IS NOT NULL AND dated = 1
                   AND position_origin IN ('photo', 'by-hand')
                 ORDER BY taken_at",
            )
            .map_err(Error::db(&self.db_path))?;
        let rows: Vec<(String, f64, f64)> = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .and_then(|rows| rows.collect())
            .map_err(Error::db(&self.db_path))?;
        let mut lenders = Vec::with_capacity(rows.len());
        for (taken_at, latitude, longitude) in rows {
            lenders.push((self.shooting_time(&taken_at)?, (latitude, longitude)));
        }

        let mut offers = Vec::new();
        for photo in self.photos_where(
            "f.latitude IS NULL AND f.dated = 1 AND f.position_origin = 'photo'",
            &[],
        )? {
            let taken_at = self.shooting_time(&photo.taken_at)?;
            // Lenders are sorted by time: the nearest is one of the two
            // around the photo.
            let after = lenders.partition_point(|(lender, _)| *lender < taken_at);
            let nearest = lenders[after.saturating_sub(1)..]
                .iter()
                .take(2)
                .map(|(lender, position)| ((*lender - taken_at).abs(), *position))
                .filter(|(apart, _)| *apart <= longest)
                .min_by_key(|(apart, _)| *apart);
            if let Some((_, position)) = nearest {
                offers.push((photo, position));
            }
        }
        Ok(offers)
    }

    fn shooting_time(&self, taken_at: &str) -> Result<NaiveDateTime> {
        NaiveDateTime::parse_from_str(taken_at, TAKEN_AT_FORMAT).map_err(|_| Error::BadValue {
            path: self.db_path.clone(),
            value: taken_at.to_string(),
        })
    }

    /// The photos the user refused a borrowed position for.
    pub fn photos_refused_a_position(&self) -> Result<Vec<PhotoRow>> {
        self.photos_where("f.position_origin = 'refused'", &[])
    }

    pub fn refused_position_count(&self) -> Result<u64> {
        self.conn
            .query_row(
                "SELECT count(DISTINCT album_id || '/' || lower(stem)) FROM files
                 WHERE position_origin = 'refused'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .map(|count| count as u64)
            .map_err(Error::db(&self.db_path))
    }

    /// Records what the user decided about where photos were taken, each
    /// photo given by the relative path of its album and its stem. It is
    /// written in the albums' own databases; the photo files are untouched.
    pub fn decide_positions(&mut self, choices: &[(String, String, PositionChoice)]) -> Result<()> {
        lock::refuse(self.root())?;
        let mut albums: Vec<&String> = choices.iter().map(|(album, ..)| album).collect();
        albums.sort();
        albums.dedup();
        for album in albums {
            let target = AlbumTarget::from_relative_path(album).ok_or_else(|| Error::BadValue {
                path: self.db_path.clone(),
                value: album.clone(),
            })?;
            let mut folder = FolderDb::open_or_create(&self.album_dir(&target))?;
            for (_, stem, choice) in choices.iter().filter(|(of, ..)| of == album) {
                let (position, origin) = match *choice {
                    PositionChoice::Borrow(position) => (Some(position), PositionOrigin::Borrowed),
                    PositionChoice::ByHand(position) => (Some(position), PositionOrigin::ByHand),
                    PositionChoice::Refuse => (None, PositionOrigin::Refused),
                };
                folder.set_position(stem, position, origin)?;
            }
            folder.write_manifest_and_state()?;
            self.refresh_from(&target, &folder)?;
        }
        Ok(())
    }

    /// Every photo that says where it was taken, or was given a position,
    /// with the name of its place in a language.
    pub fn photos_on_map(&self, language: &str) -> Result<Vec<MapPhoto>> {
        // With a single min(), SQLite takes the other columns from the row
        // that holds the minimum: the JPEG of the photo when there is one.
        let mut statement = self
            .conn
            .prepare(
                "SELECT a.path, f.name, f.latitude, f.longitude,
                        p.country, p.city, p.district, min(f.kind <> 'jpeg')
                 FROM files f JOIN albums a ON a.id = f.album_id
                 LEFT JOIN places p
                   ON p.latitude = f.place_latitude AND p.longitude = f.place_longitude
                  AND p.language = ?1
                 WHERE f.latitude IS NOT NULL AND f.longitude IS NOT NULL
                 GROUP BY f.album_id, lower(f.stem) ORDER BY a.path, lower(f.stem)",
            )
            .map_err(Error::db(&self.db_path))?;
        statement
            .query_map([language], |row| {
                let name = PlaceName {
                    country: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
                    city: row.get::<_, Option<String>>(5)?.unwrap_or_default(),
                    district: row.get::<_, Option<String>>(6)?.unwrap_or_default(),
                };
                Ok(MapPhoto {
                    latitude: row.get(2)?,
                    longitude: row.get(3)?,
                    place: (!name.is_unknown()).then_some(name),
                    picture: Path::new(&row.get::<_, String>(0)?).join(row.get::<_, String>(1)?),
                })
            })
            .and_then(|rows| rows.collect())
            .map_err(Error::db(&self.db_path))
    }

    /// The photos, and other files, that do not say where they were taken,
    /// apart from those listed elsewhere: the ones that can borrow a
    /// position from a photo taken no more than `longest` before or after,
    /// and the ones the user refused that for.
    pub fn photos_without_position(&self, longest: TimeDelta) -> Result<Vec<PhotoRow>> {
        let can_borrow: HashSet<(String, String)> = self
            .offers(longest)?
            .into_iter()
            .map(|(photo, _)| (photo.album, photo.stem))
            .collect();
        let mut photos = self.photos_where(
            "f.place_latitude IS NULL AND f.position_origin <> 'refused'",
            &[],
        )?;
        photos.retain(|photo| !can_borrow.contains(&(photo.album.clone(), photo.stem.clone())));
        Ok(photos)
    }

    /// What is said of each photo of the drive that has an XMP file: the
    /// relative path of its album, its name, and what its file says.
    pub fn annotated(&self) -> Result<Vec<(String, String, Annotations)>> {
        let db_path = &self.db_path;
        let mut statement = self
            .conn
            .prepare(
                "SELECT a.path, n.stem, n.stars, n.label, n.title, n.caption, n.album_id,
                        n.lens, n.focal_tenths
                 FROM annotations n JOIN albums a ON a.id = n.album_id
                 ORDER BY a.path, n.stem",
            )
            .map_err(Error::db(db_path))?;
        type Row = (
            String,
            String,
            u8,
            String,
            String,
            String,
            i64,
            Option<SaidLens>,
        );
        let rows: Vec<Row> = statement
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    said_lens(row, 7)?,
                ))
            })
            .and_then(|rows| rows.collect())
            .map_err(Error::db(db_path))?;
        let mut words = self
            .conn
            .prepare("SELECT word FROM keywords WHERE album_id = ?1 AND stem = ?2 ORDER BY rank")
            .map_err(Error::db(db_path))?;
        let mut named = self
            .conn
            .prepare(
                "SELECT person FROM faces
                 WHERE album_id = ?1 AND lower(stem) = lower(?2) AND person <> '' AND NOT ignored
                 GROUP BY person ORDER BY MIN(rank)",
            )
            .map_err(Error::db(db_path))?;
        let mut all = Vec::new();
        for (album, stem, stars, label, title, caption, album_id, lens) in rows {
            // No label is kept as an empty text.
            let label = match label.as_str() {
                "" => None,
                name => Some(Label::parse(name).ok_or_else(|| Error::BadValue {
                    path: db_path.clone(),
                    value: label.clone(),
                })?),
            };
            let keywords = words
                .query_map(params![album_id, stem], |row| row.get(0))
                .and_then(|rows| rows.collect())
                .map_err(Error::db(db_path))?;
            let people = named
                .query_map(params![album_id, stem], |row| row.get(0))
                .and_then(|rows| rows.collect())
                .map_err(Error::db(db_path))?;
            all.push((
                album,
                stem,
                Annotations {
                    stars,
                    label,
                    keywords,
                    title,
                    caption,
                    people,
                    lens,
                },
            ));
        }
        Ok(all)
    }

    /// Whether the drive seems to hold this file already, were it in the
    /// trash of an album: one with the same name, size and shooting time.
    /// The modification time stands for the shooting time too, since how a
    /// file is dated can change from one version to the next (the trash
    /// does not keep it). A quick look for lists, not a proof: an import
    /// compares contents.
    pub fn looks_imported(&self, file: &SourceFile) -> Result<bool> {
        self.imported_at(file).map(|when| when.is_some())
    }

    /// When the file that seems to be this one (see `looks_imported`) was
    /// imported, as a UTC timestamp; `None` when the drive knows of none.
    pub fn imported_at(&self, file: &SourceFile) -> Result<Option<String>> {
        Ok(self.imported(file)?.map(|(when, _)| when))
    }

    /// When the file that seems to be this one (see `looks_imported`) was
    /// imported, as a UTC timestamp, and the folder it is in, or was in
    /// before it was brought to another drive; `None` when the drive knows
    /// of none.
    pub fn imported(&self, file: &SourceFile) -> Result<Option<(String, AlbumTarget)>> {
        let found: Option<(String, String)> = self
            .conn
            .query_row(
                // A raw file is recorded in its subfolder.
                "SELECT f.imported_at, a.path FROM files f JOIN albums a ON a.id = f.album_id
                 WHERE f.size = ?1 AND (f.taken_at = ?2 OR f.mtime = ?5)
                   AND f.name COLLATE NOCASE IN (?3, ?4)
                 UNION ALL
                 SELECT t.imported_at, a.path FROM trashed t JOIN albums a ON a.id = t.album_id
                 WHERE t.size = ?1 AND t.taken_at = ?2
                   AND t.name COLLATE NOCASE IN (?3, ?4)
                 LIMIT 1",
                params![
                    file.size as i64,
                    file.taken_at.format(TAKEN_AT_FORMAT).to_string(),
                    file.name,
                    in_raw_dir(&file.name),
                    unix_seconds(file.modified)
                ],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(Error::db(&self.db_path))?;
        let found = match found {
            Some(found) => Some(found),
            None => self
                .brought_home()?
                .find(
                    &file.name,
                    file.size,
                    &file.taken_at.format(TAKEN_AT_FORMAT).to_string(),
                    unix_seconds(file.modified),
                )
                .map(|file| (file.imported_at.clone(), file.folder.clone())),
        };
        found
            .map(|(when, path)| {
                let folder = AlbumTarget::from_relative_path(&path).ok_or(Error::BadValue {
                    path: self.db_path.clone(),
                    value: path,
                })?;
                Ok((when, folder))
            })
            .transpose()
    }

    fn brought_home(&self) -> Result<&BroughtFiles> {
        if let Some(files) = self.brought_home.get() {
            return Ok(files);
        }
        let files = BroughtFiles::read(&self.root)?;
        Ok(self.brought_home.get_or_init(|| files))
    }

    /// Makes sure the master has a row for the album and returns its id. A new
    /// row has no state yet, so a sync will read the album again unless
    /// `set_album_state` is called.
    pub(crate) fn register_album(&self, target: &AlbumTarget) -> Result<i64> {
        self.conn
            .execute(
                "INSERT INTO albums (path, year, month, name, checksum, updated)
                 VALUES (?1, ?2, ?3, ?4, '', '') ON CONFLICT (path) DO NOTHING",
                params![
                    target.relative_path(),
                    target.year(),
                    target.month(),
                    target.name().unwrap_or_default()
                ],
            )
            .map_err(Error::db(&self.db_path))?;
        self.conn
            .query_row(
                "SELECT id FROM albums WHERE path = ?1",
                [target.relative_path()],
                |row| row.get(0),
            )
            .map_err(Error::db(&self.db_path))
    }

    pub(crate) fn add_file(&self, album_id: i64, record: &FileRecord) -> Result<()> {
        insert_row(
            &self.conn,
            "INSERT",
            "files",
            FILE_COLUMNS,
            album_id,
            file_row(record),
        )
        .map_err(Error::db(&self.db_path))?;
        // A position belongs to the photo: the file of it that does not say
        // where (a raw file beside its JPEG, or the reverse) takes it from
        // the one that does, rather than keep a borrowed one.
        self.conn
            .execute(
                "UPDATE files
                 SET (latitude, longitude, place_latitude, place_longitude, position_origin) =
                     (SELECT latitude, longitude, place_latitude, place_longitude, 'photo'
                      FROM files
                      WHERE album_id = ?1 AND stem = ?2 COLLATE NOCASE
                        AND latitude IS NOT NULL AND position_origin = 'photo'
                      LIMIT 1)
                 WHERE album_id = ?1 AND stem = ?2 COLLATE NOCASE
                   AND (latitude IS NULL OR position_origin = 'borrowed')
                   AND EXISTS (SELECT 1 FROM files
                               WHERE album_id = ?1 AND stem = ?2 COLLATE NOCASE
                                 AND latitude IS NOT NULL AND position_origin = 'photo')",
                params![album_id, record.stem],
            )
            .map(|_| ())
            .map_err(Error::db(&self.db_path))
    }

    /// Adds files an album just listed, with what took their photos, in one
    /// write to the drive: all of them or none.
    pub(crate) fn add_files<'a>(
        &self,
        album_id: i64,
        files: impl Iterator<Item = (&'a FileRecord, &'a HowTaken)>,
    ) -> Result<()> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(Error::db(&self.db_path))?;
        for (record, taken) in files {
            if *taken != HowTaken::default() {
                // The other file of the photo may have told it already.
                let row = how_taken_row(&record.stem, taken, None, None);
                insert_row(
                    &self.conn,
                    "INSERT OR IGNORE",
                    "how_taken",
                    HOW_TAKEN_COLUMNS,
                    album_id,
                    row,
                )
                .map_err(Error::db(&self.db_path))?;
            }
            self.add_file(album_id, record)?;
        }
        tx.commit().map_err(Error::db(&self.db_path))
    }

    /// Blanks the album's state in the master, so that a sync reads the album
    /// again unless `set_album_state` is called first.
    pub(crate) fn mark_album_stale(&self, album_id: i64) -> Result<()> {
        self.conn
            .execute(
                "UPDATE albums SET checksum = '', updated = '' WHERE id = ?1",
                [album_id],
            )
            .map(|_| ())
            .map_err(Error::db(&self.db_path))
    }

    pub(crate) fn set_album_state(&self, album_id: i64, state: &AlbumState) -> Result<()> {
        self.conn
            .execute(
                "UPDATE albums SET checksum = ?1, updated = ?2 WHERE id = ?3",
                params![state.checksum, state.updated, album_id],
            )
            .map(|_| ())
            .map_err(Error::db(&self.db_path))
    }

    /// Replaces what the master knows of one album by what the album's own
    /// database says, repairing the album's `STATE` if an interrupted import
    /// left it behind.
    pub fn refresh_album(&mut self, target: &AlbumTarget) -> Result<()> {
        let folder = FolderDb::open_or_create(&self.album_dir(target))?;
        self.refresh_from(target, &folder)
    }

    /// [`Library::refresh_album`] from the database of the album, already
    /// open: what it holds in memory is not read from the drive again.
    pub(crate) fn refresh_from(&mut self, target: &AlbumTarget, folder: &FolderDb) -> Result<()> {
        let album_dir = self.album_dir(target);
        // Read as one: see `FolderDb::at_once`.
        folder.begin()?;
        let checksum = folder.checksum()?;
        let state = match read_state(&album_dir)? {
            Some(state) if state.checksum == checksum => state,
            _ => folder.write_manifest_and_state()?,
        };
        let files = folder.files()?;
        let trashed = folder.trashed()?;
        let annotated = folder.annotations()?;
        let measured = folder.measures()?;
        let described = folder.described_by()?;
        let written = folder.text()?;
        let published = folder.published()?;
        let how_taken = folder.how_taken()?;
        let lens_looks = folder.lens_looks()?;
        let faces = folder.faces()?;
        folder.commit()?;

        let album_id = self.register_album(target)?;
        let mut annotations = Vec::new();
        let mut keywords = Vec::new();
        for photo in annotated.iter() {
            let said = &photo.annotations;
            let (lens, focal_tenths) = lens_columns(said);
            annotations.push(vec![
                photo.stem.clone().into(),
                said.stars.into(),
                said.label.map_or("", Label::as_str).to_string().into(),
                said.title.clone().into(),
                said.caption.clone().into(),
                photo.sidecar.0.into(),
                photo.sidecar.1.into(),
                lens.to_string().into(),
                focal_tenths.into(),
            ]);
            for (rank, word) in said.keywords.iter().enumerate() {
                keywords.push(vec![
                    photo.stem.clone().into(),
                    (rank as i64).into(),
                    word.clone().into(),
                ]);
            }
        }
        let how_taken = how_taken
            .iter()
            .map(|(stem, taken)| {
                let said = annotated
                    .iter()
                    .find(|photo| photo.stem.eq_ignore_ascii_case(stem))
                    .and_then(|photo| photo.annotations.lens.as_ref());
                how_taken_row(stem, taken, said, lens_looks.get(stem))
            })
            .collect();
        // A face of which nothing changed keeps its row, and with it where
        // it stands among people.
        let faces = faces
            .iter()
            .flat_map(|(stem, faces)| {
                faces.iter().enumerate().map(|(rank, face)| {
                    vec![
                        stem.clone().into(),
                        (rank as i64).into(),
                        signature_bytes(&face.signature).into(),
                        face.person.clone().into(),
                        face.refused.join("\n").into(),
                        face.ignored.into(),
                    ]
                })
            })
            .collect();
        let described = described
            .into_iter()
            .map(|(stem, model)| vec![stem.into(), model.into()])
            .collect();
        let written = written
            .into_iter()
            .map(|(stem, lines)| vec![stem.into(), lines.join("\n").into()])
            .collect();
        let published = published
            .into_iter()
            .map(|(stem, published)| {
                vec![
                    stem.into(),
                    published.service.into(),
                    published.at.into(),
                    published.link.into(),
                    published.code.into(),
                ]
            })
            .collect();
        let measured = measured
            .into_iter()
            .map(|(stem, measures)| {
                vec![
                    stem.into(),
                    measures.sharpness.into(),
                    measures.sharpest_areas.into(),
                    measures.blown.into(),
                    measures.crushed.into(),
                    measures.brightness.into(),
                    measures.contrast.into(),
                    measures.fingerprint.to_vec().into(),
                    measures.face.map(|face| face.eyes_sharpness).into(),
                    measures.face.map(|face| face.eyes_open).into(),
                    measures.face.map(|face| face.smile).into(),
                    measures.grain.into(),
                    measures.leans.into(),
                    parts_to_text(&measures.face_parts).into(),
                ]
            })
            .collect();
        let trashed = trashed
            .into_iter()
            .map(|file| {
                let record = file.record;
                vec![
                    record.name.into(),
                    (record.size as i64).into(),
                    record.taken_at.into(),
                    record.imported_at.into(),
                ]
            })
            .collect();

        let db_path = &self.db_path;
        let tx = self.conn.transaction().map_err(Error::db(db_path))?;
        for (table, columns, rows) in [
            ("files", FILE_COLUMNS, files.iter().map(file_row).collect()),
            (
                "annotations",
                "stem, stars, label, title, caption, sidecar_size, sidecar_mtime, lens,
                 focal_tenths",
                annotations,
            ),
            ("keywords", "stem, rank, word", keywords),
            ("how_taken", HOW_TAKEN_COLUMNS, how_taken),
            (
                "faces",
                "stem, rank, signature, person, refused, ignored",
                faces,
            ),
            ("described", "stem, model", described),
            ("written", "stem, lines", written),
            ("published", "stem, service, at, link, code", published),
            (
                "measures",
                "stem, sharpness, sharpest_areas, blown, crushed, brightness, contrast,
                 fingerprint, eyes_sharpness, eyes_open, smile, grain, leans,
                 face_parts",
                measured,
            ),
            ("trashed", "name, size, taken_at, imported_at", trashed),
        ] {
            write_rows(&tx, table, columns, album_id, rows).map_err(Error::db(db_path))?;
        }
        tx.execute(
            "UPDATE albums SET checksum = ?1, updated = ?2 WHERE id = ?3",
            params![state.checksum, state.updated, album_id],
        )
        .map_err(Error::db(db_path))?;
        tx.commit().map_err(Error::db(db_path))?;
        self.score_album(target)
    }

    /// Gives their stars again to the measured photos of the album a
    /// folder is part of: those of all its folders, compared together.
    fn score_album(&mut self, folder: &AlbumTarget) -> Result<()> {
        let folders = match folder.name() {
            Some(name) => self.folders_of_album(name)?,
            None => vec![folder.clone()],
        };
        let db_path = &self.db_path;
        let mut photos: Vec<(i64, String)> = Vec::new();
        let mut album = Vec::new();
        {
            let mut statement = self
                .conn
                .prepare(&format!(
                    "SELECT m.album_id, m.stem, {MEASURED}
                     FROM measures m JOIN albums a ON a.id = m.album_id
                     WHERE a.path = ?1 ORDER BY m.stem"
                ))
                .map_err(Error::db(db_path))?;
            for folder in &folders {
                let rows = statement
                    .query_map([folder.relative_path()], |row| {
                        Ok(((row.get(0)?, row.get(1)?), measures_of(row, 2)?))
                    })
                    .map_err(Error::db(db_path))?;
                for row in rows {
                    let (photo, measures) = row.map_err(Error::db(db_path))?;
                    photos.push(photo);
                    album.push(measures);
                }
            }
        }
        let tx = self.conn.transaction().map_err(Error::db(db_path))?;
        for ((album_id, stem), stars) in photos.iter().zip(automatic_stars(&album)) {
            tx.execute(
                "UPDATE measures SET stars = ?1 WHERE album_id = ?2 AND stem = ?3
                 AND stars <> ?1",
                params![stars, album_id, stem],
            )
            .map_err(Error::db(db_path))?;
        }
        tx.commit().map_err(Error::db(db_path))
    }

    /// The groups of photos that look alike, each of two photos or more
    /// told by the relative path of its album and its name, the best first:
    /// see [`Library::alike_ranks`]. Each photo is compared with the one
    /// taken before it in its album, all its folders together;
    /// `difference` is how much they may differ, in percent. Photos not
    /// compared yet are in no group: see [`Library::compare_neighbours`].
    pub fn alike_photos(&self, difference: u32) -> Result<Vec<Vec<(String, String)>>> {
        let groups = self.ranked_groups(difference)?;
        Ok(groups
            .into_iter()
            .map(|group| {
                group
                    .into_iter()
                    .map(|ranked| (ranked.album, ranked.stem))
                    .collect()
            })
            .collect())
    }

    /// The groups of [`Library::alike_photos`], the sharpest photo of each
    /// first.
    fn groups_alike(&self, difference: u32) -> Result<Vec<Vec<(String, String)>>> {
        let known: HashMap<([u8; 32], [u8; 32]), f64> = self
            .conn
            .prepare("SELECT before, after, likeness FROM likeness")
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok(((row.get(0)?, row.get(1)?), row.get(2)?)))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))?;
        let mut groups = Vec::new();
        for series in self.series()? {
            let mut alike = series.chunk_by(|before, after| {
                known
                    .get(&(before.fingerprint, after.fingerprint))
                    .is_some_and(|likeness| look_alike(*likeness, difference))
            });
            for group in alike.by_ref().filter(|group| group.len() > 1) {
                let mut group: Vec<&Shown> = group.iter().collect();
                group.sort_by(|a, b| b.sharpest_areas.total_cmp(&a.sharpest_areas));
                groups.push(
                    group
                        .into_iter()
                        .map(|photo| (photo.folder.clone(), photo.stem.clone()))
                        .collect(),
                );
            }
        }
        Ok(groups)
    }

    /// The measured photos of each album, all its folders together, in the
    /// order they were taken; a new series starts where none was taken for
    /// [`SAME_SERIES`].
    fn series(&self) -> Result<Vec<Vec<Shown>>> {
        let photos: Vec<Shown> = self
            .conn
            .prepare(
                "WITH shot AS (SELECT album_id, stem, unixepoch(min(taken_at)) AS at
                               FROM files GROUP BY album_id, stem)
                 SELECT a.path, m.stem, m.fingerprint, m.sharpest_areas, s.at
                 FROM measures m
                 JOIN shot s ON s.album_id = m.album_id AND s.stem = m.stem
                 JOIN albums a ON a.id = m.album_id
                 ORDER BY s.at, m.stem, a.path",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| {
                        Ok(Shown {
                            folder: row.get(0)?,
                            stem: row.get(1)?,
                            fingerprint: row.get(2)?,
                            sharpest_areas: row.get(3)?,
                            at: row.get(4)?,
                        })
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))?;
        // The photos of each album together: by its name, or by its folder
        // for the photos that are in none.
        let mut albums: BTreeMap<(bool, String), Vec<Shown>> = BTreeMap::new();
        for photo in photos {
            let name = AlbumTarget::from_relative_path(&photo.folder)
                .and_then(|folder| folder.name().map(str::to_string));
            let album = match name {
                Some(name) => (true, name),
                None => (false, photo.folder.clone()),
            };
            albums.entry(album).or_default().push(photo);
        }
        let mut series: Vec<Vec<Shown>> = Vec::new();
        for photos in albums.into_values() {
            let mut last: Option<i64> = None;
            for photo in photos {
                if last.is_none_or(|last| photo.at - last > SAME_SERIES) {
                    series.push(Vec::new());
                }
                last = Some(photo.at);
                series.last_mut().expect("one was just made").push(photo);
            }
        }
        Ok(series)
    }

    /// Works out how well each photo matches the one taken before it, on
    /// their small pictures, where that is not known yet. Photos without a
    /// small picture are left for a later time. It takes a few
    /// milliseconds a photo: not for the window to wait for.
    pub fn compare_neighbours(&mut self) -> Result<()> {
        let known: HashSet<([u8; 32], [u8; 32])> = self
            .conn
            .prepare("SELECT before, after FROM likeness")
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))?;
        for series in self.series()? {
            let mut found = Vec::new();
            // The one before, kept for the next: most are looked at twice.
            let mut sketched: Option<(usize, Option<Sketch>)> = None;
            for (index, pair) in series.windows(2).enumerate() {
                let fingerprints = (pair[0].fingerprint, pair[1].fingerprint);
                if known.contains(&fingerprints) {
                    continue;
                }
                let before = match sketched.take() {
                    Some((of, sketch)) if of == index => sketch,
                    _ => self.sketch(&pair[0].folder, &pair[0].stem)?,
                };
                let after = self.sketch(&pair[1].folder, &pair[1].stem)?;
                if let (Some(before), Some(after)) = (&before, &after) {
                    found.push((fingerprints, likeness(before, after)));
                }
                sketched = Some((index + 1, after));
            }
            if found.is_empty() {
                continue;
            }
            // Series by series: what was worked out stays when it is
            // stopped.
            let tx = self.conn.transaction().map_err(Error::db(&self.db_path))?;
            for ((before, after), likeness) in found {
                tx.execute(
                    "INSERT OR REPLACE INTO likeness (before, after, likeness)
                     VALUES (?1, ?2, ?3)",
                    params![before, after, likeness],
                )
                .map_err(Error::db(&self.db_path))?;
            }
            tx.commit().map_err(Error::db(&self.db_path))?;
        }
        Ok(())
    }

    /// What is compared of a photo, from its small picture. `None` when it
    /// has none, or one that cannot be read.
    pub(crate) fn sketch(&self, folder: &str, stem: &str) -> Result<Option<Sketch>> {
        let store = ThumbStore::open_or_create(&self.root.join(folder))?;
        let jpeg = store.get(stem)?.filter(|jpeg| !jpeg.is_empty());
        // One that cannot be read shows as such in the list of photos.
        Ok(jpeg.and_then(|jpeg| small_pixels(&jpeg, SKETCHED_FROM).and_then(Sketch::of).ok()))
    }

    /// What was measured of each photo of the folder at `path`, by its name,
    /// with where each measure stands among those of its whole album: see
    /// [`levels`].
    pub fn levels_in_album(&self, path: &str) -> Result<HashMap<String, Levelled>> {
        let folders = match AlbumTarget::from_relative_path(path) {
            Some(folder) => match folder.name() {
                Some(name) => self.folders_of_album(name)?,
                None => vec![folder],
            },
            None => Vec::new(),
        };
        let mut photos: Vec<(String, String)> = Vec::new();
        let mut album = Vec::new();
        let mut statement = self
            .conn
            .prepare(&format!(
                "SELECT m.stem, {MEASURED}
                 FROM measures m JOIN albums a ON a.id = m.album_id
                 WHERE a.path = ?1 ORDER BY m.stem"
            ))
            .map_err(Error::db(&self.db_path))?;
        for folder in &folders {
            let place = folder.relative_path();
            let rows = statement
                .query_map([&place], |row| Ok((row.get(0)?, measures_of(row, 1)?)))
                .map_err(Error::db(&self.db_path))?;
            for row in rows {
                let (stem, measures) = row.map_err(Error::db(&self.db_path))?;
                photos.push((place.clone(), stem));
                album.push(measures);
            }
        }
        let levels = levels(&album);
        Ok(photos
            .into_iter()
            .zip(album)
            .zip(levels)
            .filter(|(((place, _), _), _)| place == path)
            .map(|(((_, stem), measures), levels)| (stem, Levelled { measures, levels }))
            .collect())
    }

    /// Where each photo that has look-alikes stands among them, by how good
    /// it is next to them: see [`scores`]. `difference` is as for
    /// [`Library::alike_photos`].
    pub fn alike_ranks(&self, difference: u32) -> Result<Vec<Ranked>> {
        Ok(self
            .ranked_groups(difference)?
            .into_iter()
            .flatten()
            .collect())
    }

    /// The photos of each group that look alike, the best first; those as
    /// good as each other, the sharpest first.
    pub(crate) fn ranked_groups(&self, difference: u32) -> Result<Vec<Vec<Ranked>>> {
        let measured: HashMap<(String, String), Measures> = self
            .conn
            .prepare(&format!(
                "SELECT a.path, m.stem, {MEASURED}
                 FROM measures m JOIN albums a ON a.id = m.album_id"
            ))
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| {
                        Ok(((row.get(0)?, row.get(1)?), measures_of(row, 2)?))
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))?;
        let mut groups = Vec::new();
        for group in self.groups_alike(difference)? {
            let measures: Vec<Measures> = group
                .iter()
                .filter_map(|photo| measured.get(photo).cloned())
                .collect();
            // Read in one go with the groups: every photo has its measures.
            if measures.len() != group.len() {
                continue;
            }
            let scores = scores(&measures);
            let of = group.len();
            let mut ranked: Vec<Ranked> = group
                .into_iter()
                .zip(&scores)
                .zip(ranks(&scores))
                .map(|(((album, stem), score), rank)| Ranked {
                    album,
                    stem,
                    rank,
                    of,
                    score: *score,
                })
                .collect();
            ranked.sort_by_key(|ranked| ranked.rank);
            groups.push(ranked);
        }
        Ok(groups)
    }

    /// Works out again where every face of the drive stands among people
    /// (see [`sort_out`]), when the faces of some album changed since it
    /// was. The faces are taken album by album, photo by photo.
    pub fn group_people(&mut self) -> Result<()> {
        let db_path = &self.db_path;
        let stale: bool = self
            .conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM faces WHERE standing = '')",
                [],
                |row| row.get(0),
            )
            .map_err(Error::db(db_path))?;
        if !stale {
            return Ok(());
        }
        // The album, the photo and the rank of a face, then what the
        // album says of it.
        type Read = (i64, String, i64, Vec<u8>, String, String, bool);
        let read: Vec<Read> = self
            .conn
            .prepare(
                "SELECT f.album_id, f.stem, f.rank, f.signature, f.person, f.refused, f.ignored
                 FROM faces f JOIN albums a ON a.id = f.album_id
                 ORDER BY a.path, f.stem, f.rank",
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
                        ))
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(db_path))?;
        let mut known = Vec::with_capacity(read.len());
        for (_, _, _, bytes, person, refused, ignored) in &read {
            known.push(Known {
                person: person.clone(),
                refused: refused.lines().map(str::to_string).collect(),
                ignored: *ignored,
                signature: signature_from(bytes).ok_or_else(|| Error::BadValue {
                    path: db_path.clone(),
                    value: format!("a face signature of {} bytes", bytes.len()),
                })?,
            });
        }
        let standings = sort_out(&known);
        let tx = self.conn.transaction().map_err(Error::db(db_path))?;
        for ((album_id, stem, rank, ..), standing) in read.iter().zip(standings) {
            let (standing, who, grouped) = match standing {
                Standing::Ignored => ("ignored", String::new(), 0),
                Standing::Named(who) => ("named", who, 0),
                Standing::Maybe(who) => ("maybe", who, 0),
                Standing::Group(group) => ("group", String::new(), group as i64),
            };
            tx.execute(
                "UPDATE faces SET standing = ?4, who = ?5, grouped = ?6
                 WHERE album_id = ?1 AND stem = ?2 AND rank = ?3",
                params![album_id, stem, rank, standing, who, grouped],
            )
            .map_err(Error::db(db_path))?;
        }
        tx.commit().map_err(Error::db(db_path))
    }

    /// The people of the drive: those named, sorted by name, then the
    /// groups of faces nobody named, the largest first.
    pub fn people(&self) -> Result<People> {
        let db_path = &self.db_path;
        let counts = |sql: &str| -> Result<Vec<(String, i64, i64)>> {
            self.conn
                .prepare(sql)
                .and_then(|mut statement| {
                    statement
                        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                        .and_then(|rows| rows.collect())
                })
                .map_err(Error::db(db_path))
        };
        let named = counts(
            "SELECT who, SUM(standing = 'named'), SUM(standing = 'maybe') FROM faces
             WHERE standing IN ('named', 'maybe') GROUP BY who ORDER BY who COLLATE NOCASE, who",
        )?
        .into_iter()
        .map(|(name, faces, maybe)| NamedPerson {
            name,
            faces: faces as usize,
            maybe: maybe as usize,
        })
        .collect();
        let groups = counts(
            "SELECT '', grouped, COUNT(*) FROM faces WHERE standing = 'group'
             GROUP BY grouped ORDER BY grouped",
        )?
        .into_iter()
        .map(|(_, group, faces)| (group as usize, faces as usize))
        .collect();
        let set_aside: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM faces WHERE standing = 'ignored'",
                [],
                |row| row.get(0),
            )
            .map_err(Error::db(db_path))?;
        Ok(People {
            named,
            groups,
            set_aside: set_aside as usize,
        })
    }

    /// The faces of a set, each told by the relative path of its album,
    /// the name of its photo and its rank among the faces of that photo:
    /// for a person, those named first, then those that may be theirs.
    pub fn faces_in(&self, set: &FaceSet) -> Result<Vec<ListedFace>> {
        let group = match set {
            FaceSet::Group(group) => *group as i64,
            _ => 0,
        };
        let (which, given): (&str, Vec<&dyn ToSql>) = match set {
            FaceSet::Person(name) => (
                "f.standing IN ('named', 'maybe') AND f.who = ?1",
                vec![name],
            ),
            FaceSet::Group(_) => ("f.standing = 'group' AND f.grouped = ?1", vec![&group]),
            FaceSet::Alone => (
                "f.standing = 'group' AND 1 =
                     (SELECT COUNT(*) FROM faces o
                      WHERE o.standing = 'group' AND o.grouped = f.grouped)",
                Vec::new(),
            ),
            FaceSet::SetAside => ("f.standing = 'ignored'", Vec::new()),
        };
        self.conn
            .prepare(&format!(
                "SELECT a.path, f.stem, f.rank, f.standing = 'maybe'
                 FROM faces f JOIN albums a ON a.id = f.album_id WHERE {which}
                 ORDER BY f.standing = 'maybe', a.path, f.stem, f.rank"
            ))
            .and_then(|mut statement| {
                statement
                    .query_map(given.as_slice(), |row| {
                        Ok(ListedFace {
                            key: (row.get(0)?, row.get(1)?, row.get::<_, i64>(2)? as usize),
                            maybe: row.get(3)?,
                        })
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// The faces of a photo but those set aside, in the order they are kept.
    pub fn faces_of_photo(&self, album: &str, stem: &str) -> Result<Vec<PhotoFace>> {
        self.conn
            .prepare(
                "SELECT f.rank, f.who, f.standing = 'maybe'
                 FROM faces f JOIN albums a ON a.id = f.album_id
                 WHERE a.path = ?1 AND f.stem = ?2 AND f.standing <> 'ignored'
                 ORDER BY f.rank",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([album, stem], |row| {
                        let rank = row.get::<_, i64>(0)? as usize;
                        Ok(PhotoFace {
                            key: (album.to_string(), stem.to_string(), rank),
                            person: row.get(1)?,
                            maybe: row.get(2)?,
                        })
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// Records what the user says of faces, in the album of each, has the
    /// XMP file of each photo name the people it shows, and works out
    /// again where the faces of the drive stand. `on_face` is told how
    /// many faces are done, of how many.
    pub fn say_of_faces(
        &mut self,
        faces: &[FaceKey],
        said: &SaidOfFace,
        on_face: &mut dyn FnMut(usize, usize),
    ) -> Result<()> {
        lock::refuse(self.root())?;
        let mut done = 0;
        let mut albums: Vec<&String> = faces.iter().map(|(album, ..)| album).collect();
        albums.sort_unstable();
        albums.dedup();
        for album in albums {
            let target = AlbumTarget::from_relative_path(album)
                .ok_or_else(|| Error::NoSuchAlbum(album.clone()))?;
            let mut folder = FolderDb::open_or_create(&self.album_dir(&target))?;
            // Written in one go for the album, twice: one write per face
            // takes minutes on a hard disk when a person has hundreds.
            folder.begin()?;
            for (_, stem, rank) in faces.iter().filter(|(of, ..)| of == album) {
                folder.say_of_face(stem, *rank, said)?;
            }
            folder.commit()?;
            // The XMP files after the database, which is what counts: were
            // one not written, it would be the next time its photo is told
            // of.
            folder.begin()?;
            for (_, stem, _) in faces.iter().filter(|(of, ..)| of == album) {
                folder.name_people_in_sidecar(stem)?;
                done += 1;
                on_face(done, faces.len());
            }
            folder.commit()?;
            folder.write_manifest_and_state()?;
            self.refresh_from(&target, &folder)?;
        }
        self.group_people()
    }

    /// Gives a person another name; when someone has that name already,
    /// the two become one person. The faces said not to be theirs still
    /// are not.
    pub fn rename_person(
        &mut self,
        name: &str,
        new_name: &str,
        on_face: &mut dyn FnMut(usize, usize),
    ) -> Result<()> {
        lock::refuse(self.root())?;
        let new_name = new_name.trim();
        // The names a face is refused are kept one per line.
        let refusing: Vec<String> = self
            .conn
            .prepare(
                "SELECT DISTINCT a.path FROM faces f JOIN albums a ON a.id = f.album_id
                 WHERE instr(char(10) || f.refused || char(10), char(10) || ?1 || char(10)) > 0",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([name], |row| row.get(0))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))?;
        for album in refusing {
            let target = AlbumTarget::from_relative_path(&album)
                .ok_or_else(|| Error::NoSuchAlbum(album.clone()))?;
            let folder = FolderDb::open_or_create(&self.album_dir(&target))?;
            folder.rename_refused(name, new_name)?;
            folder.write_manifest_and_state()?;
            self.refresh_from(&target, &folder)?;
        }
        let faces: Vec<FaceKey> = self
            .faces_in(&FaceSet::Person(name.to_string()))?
            .into_iter()
            .filter(|face| !face.maybe)
            .map(|face| face.key)
            .collect();
        self.say_of_faces(&faces, &SaidOfFace::Is(new_name.to_string()), on_face)
    }

    /// What took each photo that says so: the relative path of the album,
    /// the name of the photo, then the maker and model.
    pub fn camera_of_photos(&self) -> Result<Vec<(String, String, String)>> {
        self.photos_with_a_name(
            "SELECT a.path, h.stem, h.camera FROM how_taken h
             JOIN albums a ON a.id = h.album_id WHERE h.camera IS NOT NULL",
        )
    }

    /// The lens each photo that says so was taken with: the relative path of
    /// the album, the name of the photo, then the lens.
    pub fn lens_of_photos(&self) -> Result<Vec<(String, String, String)>> {
        self.photos_with_a_name(
            "SELECT a.path, h.stem, h.lens FROM how_taken h
             JOIN albums a ON a.id = h.album_id WHERE h.lens IS NOT NULL",
        )
    }

    /// Who was named on the photos: the relative path of the album, the
    /// name of the photo, then that of the person, one line for each.
    pub fn people_of_photos(&self) -> Result<Vec<(String, String, String)>> {
        self.photos_with_a_name(
            "SELECT DISTINCT a.path, f.stem, f.person FROM faces f
             JOIN albums a ON a.id = f.album_id WHERE f.person <> '' AND NOT f.ignored",
        )
    }

    fn photos_with_a_name(&self, sql: &str) -> Result<Vec<(String, String, String)>> {
        self.conn
            .prepare(sql)
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// The photos of the drive whose caption or keywords are still as a
    /// model wrote them: the relative path of the album, the name of the
    /// photo and that of the model.
    pub fn described_by(&self) -> Result<Vec<(String, String, String)>> {
        self.conn
            .prepare(
                "SELECT a.path, d.stem, d.model FROM described d
                 JOIN albums a ON a.id = d.album_id ORDER BY a.path, d.stem",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// The lines of text read on a photo; none when nothing is written on it,
    /// or when that was not looked for.
    pub fn text_of(&self, album_path: &str, stem: &str) -> Result<Vec<String>> {
        let lines: Option<String> = self
            .conn
            .query_row(
                "SELECT w.lines FROM written w JOIN albums a ON a.id = w.album_id
                 WHERE a.path = ?1 AND lower(w.stem) = lower(?2)",
                [album_path, stem],
                |row| row.get(0),
            )
            .optional()
            .map_err(Error::db(&self.db_path))?;
        Ok(lines.map_or(Vec::new(), |lines| {
            lines.lines().map(str::to_string).collect()
        }))
    }

    /// Where the photos of the drive were published: the relative path
    /// of the album and the name of each, sorted by them then by service, the
    /// latest address of each service first.
    pub fn published(&self) -> Result<Vec<(String, String, Published)>> {
        self.conn
            .prepare(
                "SELECT a.path, p.stem, p.service, p.at, p.link, p.code FROM published p
                 JOIN albums a ON a.id = p.album_id 
                 ORDER BY a.path, p.stem, p.service, p.at DESC, p.rowid",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            Published {
                                service: row.get(2)?,
                                at: row.get(3)?,
                                link: row.get(4)?,
                                code: row.get(5)?,
                            },
                        ))
                    })
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// The measured photos of the drive a face was found in: the relative
    /// path of the album and the name of each.
    pub fn photos_with_a_face(&self) -> Result<Vec<(String, String)>> {
        self.conn
            .prepare(
                "SELECT a.path, m.stem FROM measures m JOIN albums a ON a.id = m.album_id
                 WHERE m.eyes_open IS NOT NULL ORDER BY a.path, m.stem",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// The stars rangée gives by itself to each measured photo of the
    /// drive: the relative path of its album, its name, its stars.
    pub fn automatic_stars(&self) -> Result<Vec<(String, String, u8)>> {
        self.conn
            .prepare(
                "SELECT a.path, m.stem, m.stars FROM measures m
                 JOIN albums a ON a.id = m.album_id ORDER BY a.path, m.stem",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                    .and_then(|rows| rows.collect())
            })
            .map_err(Error::db(&self.db_path))
    }

    /// Brings the master up to date with the albums on the drive, reading
    /// again only those whose `STATE` or file listing differs from what the
    /// master holds.
    pub fn sync(&mut self) -> Result<SyncReport> {
        let mut report = SyncReport::default();
        let mut on_drive = discover_albums(&self.root)?;
        // Nothing is moved on a locked drive, nor read again from the XMP files
        // of other software: that waits until it is unlocked.
        let locked = lock::is_locked(&self.root);
        let (gathered, scattered) = match locked {
            true => (false, Vec::new()),
            false => self.gather_albums(&on_drive)?,
        };
        if gathered {
            on_drive = discover_albums(&self.root)?;
        }
        report.discrepancies.extend(scattered);

        for target in &on_drive {
            let path = target.relative_path();
            let album_dir = self.album_dir(target);
            let state = read_state(&album_dir)?;
            let mut refreshed = state.is_none() || state != self.album_state(&path)?;
            if refreshed {
                self.refresh_album(target)?;
            }
            let (mut discrepancies, stale, mut others) = self.compare_listing(target)?;
            if !discrepancies.is_empty() && !refreshed {
                // The album's database may know these files even though its
                // STATE was not rewritten.
                self.refresh_album(target)?;
                refreshed = true;
                (discrepancies, _, others) = self.compare_listing(target)?;
            }
            self.note_other_sidecars(&path, others)?;
            if !stale.is_empty() && !locked {
                // Other software wrote, or deleted, what is said of these
                // photos: the album reads it again.
                let mut folder = FolderDb::open_or_create(&album_dir)?;
                // Not all in one go: nothing else can be said of the album
                // meanwhile.
                for some in stale.chunks(PHOTOS_PER_WRITE) {
                    folder.begin()?;
                    for stem in some {
                        match folder.take_sidecar(stem) {
                            Ok(()) => {}
                            // A file nothing can be made of is told, and does
                            // not keep the rest of the drive from being read.
                            Err(Error::Sidecar { .. }) => discrepancies.push(Discrepancy {
                                album: path.clone(),
                                name: sidecar_name(stem),
                                kind: DiscrepancyKind::Unreadable,
                            }),
                            Err(error) => return Err(error),
                        }
                    }
                    folder.commit()?;
                }
                folder.write_manifest_and_state()?;
                self.refresh_from(target, &folder)?;
                refreshed = true;
            }
            if refreshed {
                report.refreshed.push(path);
            } else {
                report.unchanged += 1;
            }
            report.discrepancies.extend(discrepancies);
        }

        let on_drive: Vec<String> = on_drive.iter().map(AlbumTarget::relative_path).collect();
        for path in self.album_paths()? {
            if !on_drive.contains(&path) {
                self.forget_album(&path)?;
                report.removed.push(path);
            }
        }
        self.group_people()?;
        self.compare_neighbours()?;
        Ok(report)
    }

    /// Empties the master and reads every album again.
    pub fn rebuild(&mut self) -> Result<SyncReport> {
        self.conn
            .execute_batch(
                "BEGIN; DELETE FROM files; DELETE FROM trashed; DELETE FROM annotations;
                 DELETE FROM keywords; DELETE FROM sidecars; DELETE FROM measures;
                 DELETE FROM described; DELETE FROM faces; DELETE FROM published;
                 DELETE FROM likeness; DELETE FROM written;
                 DELETE FROM albums; COMMIT;",
            )
            .map_err(Error::db(&self.db_path))?;
        self.sync()
    }

    fn album_state(&self, path: &str) -> Result<Option<AlbumState>> {
        self.conn
            .query_row(
                "SELECT checksum, updated FROM albums WHERE path = ?1",
                [path],
                |row| {
                    Ok(AlbumState {
                        checksum: row.get(0)?,
                        updated: row.get(1)?,
                    })
                },
            )
            .optional()
            .map_err(Error::db(&self.db_path))
    }

    pub(crate) fn forget_album(&mut self, path: &str) -> Result<()> {
        let db_path = &self.db_path;
        let tx = self.conn.transaction().map_err(Error::db(db_path))?;
        tx.execute(
            "DELETE FROM files WHERE album_id = (SELECT id FROM albums WHERE path = ?1)",
            [path],
        )
        .map_err(Error::db(db_path))?;
        for table in [
            "trashed",
            "annotations",
            "keywords",
            "sidecars",
            "measures",
            "described",
            "written",
            "faces",
            "published",
            "how_taken",
        ] {
            tx.execute(
                &format!(
                    "DELETE FROM {table} WHERE album_id = (SELECT id FROM albums WHERE path = ?1)"
                ),
                [path],
            )
            .map_err(Error::db(db_path))?;
        }
        tx.execute("DELETE FROM albums WHERE path = ?1", [path])
            .map_err(Error::db(db_path))?;
        tx.commit().map_err(Error::db(db_path))
    }

    /// Moves a folder of photos, with all it holds, to another place of the
    /// drive, because its album changes shape. The folders it leaves empty
    /// behind it are removed.
    pub(crate) fn move_folder(&mut self, from: &AlbumTarget, to: &AlbumTarget) -> Result<()> {
        let (from_dir, to_dir) = (self.album_dir(from), self.album_dir(to));
        if to_dir.exists() {
            return Err(Error::AlbumExists(to.relative_path()));
        }
        if to_dir.starts_with(&from_dir) {
            // An album shot in one day gets a folder for that day, inside
            // its own: all it holds goes there.
            fs::create_dir(&to_dir).map_err(Error::io(&to_dir))?;
            for entry in fs::read_dir(&from_dir).map_err(Error::io(&from_dir))? {
                let entry = entry.map_err(Error::io(&from_dir))?;
                let path = entry.path();
                if path != to_dir {
                    fs::rename(&path, to_dir.join(entry.file_name())).map_err(Error::io(&path))?;
                }
            }
        } else {
            let parent = to_dir.parent().expect("a folder of photos is in another");
            fs::create_dir_all(parent).map_err(Error::io(parent))?;
            // One step: an unplugged drive leaves the folder whole, at one
            // place or the other.
            fs::rename(&from_dir, &to_dir).map_err(Error::io(&from_dir))?;
            let mut left = from_dir.parent();
            while let Some(dir) = left.filter(|dir| *dir != self.root)
                && fs::read_dir(dir).map_err(Error::io(dir))?.next().is_none()
            {
                fs::remove_dir(dir).map_err(Error::io(dir))?;
                left = dir.parent();
            }
        }
        // Its files are where they are since now.
        FolderDb::open_or_create(&to_dir)?.placed_now()?;
        self.forget_album(&from.relative_path())?;
        self.refresh_album(to)
    }

    /// The folders of the album of that name the master knows.
    pub fn folders_of_album(&self, name: &str) -> Result<Vec<AlbumTarget>> {
        Ok(self
            .album_paths()?
            .iter()
            .filter_map(|path| AlbumTarget::from_relative_path(path))
            .filter(|folder| folder.name() == Some(name))
            .collect())
    }

    /// How the album of that name is written, whatever the case of `name`;
    /// `None` when there is none.
    pub fn album_named(&self, name: &str) -> Result<Option<String>> {
        let name = name.to_lowercase();
        Ok(self
            .album_paths()?
            .iter()
            .filter_map(|path| {
                AlbumTarget::from_relative_path(path)?
                    .name()
                    .map(str::to_string)
            })
            .find(|known| known.to_lowercase() == name))
    }

    /// Keeps the list of the XMP files other software wrote in an album, as
    /// `(stem, name)`. Nothing is written when the list has not changed,
    /// which is the usual case and costs the drive nothing.
    fn note_other_sidecars(&mut self, album: &str, mut found: Vec<OtherFile>) -> Result<()> {
        found.sort();
        let db_path = &self.db_path;
        let rows: Vec<(OtherFile, bool)> = self
            .conn
            .prepare(
                "SELECT s.stem, s.name, s.size, s.mtime, s.taken FROM sidecars s
                 JOIN albums a ON a.id = s.album_id WHERE a.path = ?1 ORDER BY 1, 2",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([album], |row| {
                        Ok((
                            (row.get(0)?, row.get(1)?, (row.get(2)?, row.get(3)?)),
                            row.get(4)?,
                        ))
                    })?
                    .collect()
            })
            .map_err(Error::db(db_path))?;
        if rows.iter().map(|(file, _)| file).eq(found.iter()) {
            return Ok(());
        }
        let tx = self.conn.transaction().map_err(Error::db(db_path))?;
        tx.execute(
            "DELETE FROM sidecars WHERE album_id = (SELECT id FROM albums WHERE path = ?1)",
            [album],
        )
        .map_err(Error::db(db_path))?;
        for file in &found {
            // A file that did not change keeps having been taken.
            let taken = rows.iter().any(|(known, taken)| known == file && *taken);
            let (stem, name, (size, mtime)) = file;
            tx.execute(
                "INSERT INTO sidecars (album_id, stem, name, size, mtime, taken)
                 SELECT id, ?2, ?3, ?4, ?5, ?6 FROM albums WHERE path = ?1",
                rusqlite::params![album, stem, name, size, mtime, taken],
            )
            .map_err(Error::db(db_path))?;
        }
        tx.commit().map_err(Error::db(db_path))
    }

    /// The XMP files of other software whose content was not yet taken
    /// into what rangée says of their photo, as `(album path, stem, name,
    /// time of the file)`.
    pub(crate) fn other_sidecars_to_take(&self) -> Result<Vec<(String, String, String, i64)>> {
        self.conn
            .prepare(
                "SELECT a.path, s.stem, s.name, s.mtime FROM sidecars s
                 JOIN albums a ON a.id = s.album_id
                 WHERE s.taken = 0 AND s.name LIKE '%.xmp' ORDER BY 1, 3",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| {
                        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
                    })?
                    .collect()
            })
            .map_err(Error::db(&self.db_path))
    }

    pub(crate) fn other_sidecar_taken(&mut self, album: &str, name: &str) -> Result<()> {
        self.conn
            .execute(
                "UPDATE sidecars SET taken = 1 WHERE name = ?2
                 AND album_id = (SELECT id FROM albums WHERE path = ?1)",
                [album, name],
            )
            .map(|_| ())
            .map_err(Error::db(&self.db_path))
    }

    /// Looks again at what other software keeps for the photos of one
    /// album, without waiting for the next sync.
    pub fn note_kept_by_other_software(&mut self, album: &AlbumTarget) -> Result<()> {
        let (_, _, others) = self.compare_listing(album)?;
        self.note_other_sidecars(&album.relative_path(), others)
    }

    /// The XMP files other software keeps for one file of a photo, as
    /// `(album path, stem, name in the album)`.
    pub fn other_sidecars(&self) -> Result<Vec<(String, String, String)>> {
        self.kept_by_other_software("s.name LIKE '%.xmp'")
    }

    /// The copies of photos other software exported, as
    /// `(album path, stem, place in the album)`.
    pub fn exports(&self) -> Result<Vec<(String, String, String)>> {
        self.kept_by_other_software("s.name NOT LIKE '%.xmp'")
    }

    fn kept_by_other_software(&self, condition: &str) -> Result<Vec<(String, String, String)>> {
        self.conn
            .prepare(&format!(
                "SELECT a.path, s.stem, s.name FROM sidecars s
                 JOIN albums a ON a.id = s.album_id WHERE {condition} ORDER BY 1, 2, 3"
            ))
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                    .collect()
            })
            .map_err(Error::db(&self.db_path))
    }

    /// Differences between the files in the album's folder and the master's
    /// rows, the photos whose XMP file is not the one the master knows, and
    /// what other software keeps for a photo (the XMP file of one of its
    /// files, its exported copies), as `(stem, name)`.
    ///
    /// XMP files are not photos: the one of a photo, and the one darktable
    /// writes for a file (`DSCF1234.RAF.xmp`), are no difference.
    fn compare_listing(
        &self,
        target: &AlbumTarget,
    ) -> Result<(Vec<Discrepancy>, Vec<String>, Vec<OtherFile>)> {
        let album = target.relative_path();
        let mut statement = self
            .conn
            .prepare(
                "SELECT f.name, f.size, f.mtime, f.stem FROM files f
                 JOIN albums a ON a.id = f.album_id WHERE a.path = ?1",
            )
            .map_err(Error::db(&self.db_path))?;
        let rows: Vec<(String, i64, i64, String)> = statement
            .query_map([&album], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .and_then(|rows| rows.collect())
            .map_err(Error::db(&self.db_path))?;
        // What each XMP file there may be is about: a photo, by its stem,
        // and whether it is the photo's own or the one of a single file,
        // which other software keeps.
        let mut sidecars: HashMap<String, (&str, bool)> = HashMap::new();
        for (name, _, _, stem) in &rows {
            sidecars.insert(sidecar_name(name).to_lowercase(), (stem, false));
            sidecars.insert(sidecar_name(stem).to_lowercase(), (stem, true));
        }
        let mut others = Vec::new();
        let mut known: HashMap<String, (i64, i64)> = rows
            .iter()
            .map(|(name, size, mtime, _)| (name.clone(), (*size, *mtime)))
            .collect();
        let mut read: HashMap<String, (i64, i64)> = self
            .conn
            .prepare(
                "SELECT n.stem, n.sidecar_size, n.sidecar_mtime FROM annotations n
                 JOIN albums a ON a.id = n.album_id WHERE a.path = ?1",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([&album], |row| {
                        Ok((row.get(0)?, (row.get(1)?, row.get(2)?)))
                    })?
                    .collect()
            })
            .map_err(Error::db(&self.db_path))?;
        let mut stale = Vec::new();

        let album_dir = self.album_dir(target);
        let mut discrepancies = Vec::new();
        for listed in listed_files(&album_dir)? {
            let stamp = listed.stamp()?;
            let Some(name) = listed.name else {
                return Err(Error::NonUnicodeName(listed.path));
            };
            match sidecars.get(&name.to_lowercase()) {
                Some((stem, false)) => {
                    others.push((stem.to_string(), name, stamp));
                    continue;
                }
                Some((stem, true)) => {
                    if read.remove(*stem) != Some(stamp) {
                        stale.push(stem.to_string());
                    }
                    continue;
                }
                None => {}
            }
            let kind = match known.remove(&name) {
                None => DiscrepancyKind::Untracked,
                Some(recorded) if recorded == stamp => continue,
                Some(_) => DiscrepancyKind::Changed,
            };
            discrepancies.push(Discrepancy {
                album: album.clone(),
                name,
                kind,
            });
        }
        discrepancies.extend(known.into_keys().map(|name| Discrepancy {
            album: album.clone(),
            name,
            kind: DiscrepancyKind::Missing,
        }));
        for export in listed_exports(&album_dir)? {
            let copied = rows
                .iter()
                .find(|(.., stem)| is_export_of(stem, file_part(&export)));
            if let Some((.., stem)) = copied {
                let stamp = file_stamp(&album_dir.join(&export))?;
                others.push((stem.clone(), export, stamp));
            }
        }
        discrepancies.sort_by(|a, b| a.name.cmp(&b.name));
        // The files the master knows of and that are gone.
        stale.extend(read.into_keys());
        Ok((discrepancies, stale, others))
    }
}

fn format_label(kind: Kind, name: &str) -> String {
    match kind {
        Kind::Jpeg => "jpg".to_string(),
        Kind::Heif => "heif".to_string(),
        Kind::Raw => "raw".to_string(),
        Kind::Other => split_extension(name)
            .1
            .map(str::to_lowercase)
            .unwrap_or_else(|| "file".to_string()),
    }
}

const HOW_TAKEN_COLUMNS: &str = "stem, camera, lens, focal_length, aperture, exposure_time, iso,
     flash, file_lens, file_focal, lens_said, squeezed, face_on_film";

fn how_taken_row(
    stem: &str,
    taken: &HowTaken,
    said: Option<&SaidLens>,
    look: Option<&Look>,
) -> Vec<Value> {
    // Nothing for a photo said to have none.
    let lens = said
        .map_or(taken.lens.as_ref(), |lens| Some(&lens.name))
        .filter(|name| !name.is_empty());
    vec![
        stem.to_string().into(),
        taken.camera.clone().into(),
        lens.cloned().into(),
        said.map_or(taken.focal_length, SaidLens::focal_length)
            .into(),
        taken.aperture.into(),
        taken.exposure_time.into(),
        taken.iso.into(),
        taken.flash_fired.into(),
        taken.lens.clone().into(),
        taken.focal_length.into(),
        said.is_some().into(),
        look.and_then(|look| look.squeezed).into(),
        look.and_then(|look| look.face_on_film).into(),
    ]
}

const FILE_COLUMNS: &str = "name, stem, size, mtime, sha256, kind, taken_at, dated, imported_at,
     verified_at, latitude, longitude, place_latitude, place_longitude, position_origin, marked";

fn file_row(record: &FileRecord) -> Vec<Value> {
    let place = record.position.map(PlaceKey::of);
    vec![
        record.name.clone().into(),
        record.stem.clone().into(),
        (record.size as i64).into(),
        record.mtime.into(),
        record.sha256.clone().into(),
        record.kind.as_str().to_string().into(),
        record.taken_at.clone().into(),
        record.dated.into(),
        record.imported_at.clone().into(),
        record.verified_at.clone().into(),
        record.position.map(|(latitude, _)| latitude).into(),
        record.position.map(|(_, longitude)| longitude).into(),
        place.map(|place| place.latitude).into(),
        place.map(|place| place.longitude).into(),
        record.position_origin.as_str().to_string().into(),
        record.marked.into(),
    ]
}

/// Adds the row of an album to a table; `columns` leaves out `album_id`.
fn insert_row(
    conn: &Connection,
    insert: &str,
    table: &str,
    columns: &str,
    album_id: i64,
    row: Vec<Value>,
) -> rusqlite::Result<()> {
    let marks = ", ?".repeat(row.len());
    conn.prepare_cached(&format!(
        "{insert} INTO {table} (album_id, {columns}) VALUES (?{marks})"
    ))?
    .execute(params_from_iter(
        std::iter::once(Value::from(album_id)).chain(row),
    ))
    .map(|_| ())
}

/// Makes `rows` the rows of an album in a table. Those already there are
/// left alone: writing them all again for a photo that changed is what
/// takes the time on a network drive.
fn write_rows(
    conn: &Connection,
    table: &str,
    columns: &str,
    album_id: i64,
    rows: Vec<Vec<Value>>,
) -> rusqlite::Result<()> {
    // A row is told by its text, as numbers with decimals are no key.
    let mut held: HashMap<String, Vec<i64>> = HashMap::new();
    let mut statement = conn.prepare(&format!(
        "SELECT rowid, {columns} FROM {table} WHERE album_id = ?1"
    ))?;
    let width = statement.column_count();
    let mut found = statement.query([album_id])?;
    while let Some(row) = found.next()? {
        let values = (1..width)
            .map(|at| row.get(at))
            .collect::<rusqlite::Result<Vec<Value>>>()?;
        held.entry(format!("{values:?}"))
            .or_default()
            .push(row.get(0)?);
    }
    let new: Vec<_> = rows
        .into_iter()
        .filter(|row| {
            held.get_mut(&format!("{row:?}"))
                .and_then(Vec::pop)
                .is_none()
        })
        .collect();
    for id in held.into_values().flatten() {
        conn.prepare_cached(&format!("DELETE FROM {table} WHERE rowid = ?1"))?
            .execute([id])?;
    }
    for row in new {
        insert_row(conn, "INSERT", table, columns, album_id, row)?;
    }
    Ok(())
}

/// Folders that carry an album database and are where rangée files
/// photos. Anything else on the drive is not rangée's and is left alone.
pub(crate) fn discover_albums(root: &Path) -> Result<Vec<AlbumTarget>> {
    let mut albums = Vec::new();
    for (year_dir, year_name) in visible_subdirs(root)? {
        // The drive may hold much else. Besides year folders, only an
        // album over several years is at its root, and it holds year
        // folders: nothing else of a folder that is not rangée's is
        // read, nor is a folder that may not be.
        if !is_number(&year_name, 4) {
            let years = match visible_subdirs(&year_dir) {
                Ok(years) => years,
                Err(Error::Io { source, .. })
                    if source.kind() == std::io::ErrorKind::PermissionDenied =>
                {
                    continue;
                }
                Err(error) => return Err(error),
            };
            for (in_year, in_year_name) in years {
                if is_number(&in_year_name, 4) {
                    let place = format!("{year_name}/{in_year_name}");
                    wide_album_days(&in_year, &place, &mut albums)?;
                }
            }
            continue;
        }
        for (folder_dir, folder_name) in visible_subdirs(&year_dir)? {
            let folder = format!("{year_name}/{folder_name}");
            let mut candidates = vec![(folder_dir.clone(), folder.clone())];
            for (day_dir, day_name) in visible_subdirs(&folder_dir)? {
                candidates.push((day_dir, format!("{folder}/{day_name}")));
            }
            wide_album_days(&folder_dir, &folder, &mut albums)?;
            for (dir, path) in candidates {
                if has_folder_db(&dir)
                    && let Some(target) = AlbumTarget::from_relative_path(&path)
                {
                    albums.push(target);
                }
            }
        }
    }
    albums.sort_by_key(AlbumTarget::relative_path);
    Ok(albums)
}

/// Adds the day folders an album over several months or years keeps in
/// `dir`, inside one folder per month.
fn wide_album_days(dir: &Path, place: &str, albums: &mut Vec<AlbumTarget>) -> Result<()> {
    for (month_dir, month_name) in visible_subdirs(dir)? {
        // Day folders are looked for in month folders only.
        if month_name.len() != 7 {
            continue;
        }
        for (day_dir, day_name) in visible_subdirs(&month_dir)? {
            if has_folder_db(&day_dir)
                && let Some(target) =
                    AlbumTarget::from_relative_path(&format!("{place}/{month_name}/{day_name}"))
            {
                albums.push(target);
            }
        }
    }
    Ok(())
}

fn visible_subdirs(dir: &Path) -> Result<Vec<(PathBuf, String)>> {
    let mut subdirs = Vec::new();
    for entry in fs::read_dir(dir).map_err(Error::io(dir))? {
        let entry = entry.map_err(Error::io(dir))?;
        let path = entry.path();
        if !entry.file_type().map_err(Error::io(&path))?.is_dir() {
            continue;
        }
        // A folder rangée did not name can have any name; it is not an album.
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        if !name.starts_with('.') {
            subdirs.push((path, name));
        }
    }
    Ok(subdirs)
}

/// Whole seconds since the Unix epoch, negative before it.
pub(crate) fn unix_seconds(time: std::time::SystemTime) -> i64 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_secs() as i64,
        Err(before) => -(before.duration().as_secs() as i64),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_folder_survives_its_path() {
        let day = NaiveDate::from_ymd_opt(2026, 6, 22).unwrap();
        let name = "Concert Paris".to_string();
        for (target, path) in [
            (AlbumTarget::Day(day), "2026/2026-06/2026-06-22"),
            (
                AlbumTarget::Album {
                    year: 2026,
                    month: 6,
                    name: name.clone(),
                },
                "2026/2026-06 Concert Paris",
            ),
            (
                AlbumTarget::AlbumDay {
                    year: 2026,
                    month: 5,
                    name,
                    day,
                },
                "2026/2026-05 Concert Paris/2026-06-22",
            ),
        ] {
            assert_eq!(target.relative_path(), path);
            assert_eq!(AlbumTarget::from_relative_path(path), Some(target));
        }
    }

    #[test]
    fn paths_rangee_does_not_write_are_not_folders_of_its_own() {
        for path in [
            "2026",
            "2026/2026-06",
            "2026/2026-06/Concert",
            "2026/2026-06/2026-07-01",
            "2026/2026-6 Concert",
            "2026/2026-13 Concert",
            "2026/2025-06 Concert",
            "2026/2026-06Concert",
            "2026/2026-06 ",
            "2026/2026-06 Concert/2026-6-22",
            "2026/2026-06 Concert/2026-06-22/more",
            "Photos/2026-06 Concert",
        ] {
            assert_eq!(AlbumTarget::from_relative_path(path), None, "{path}");
        }
    }
}
