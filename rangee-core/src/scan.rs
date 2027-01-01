//! Lists what a memory card or a folder holds.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Local, NaiveDateTime};

use crate::film::{is_film, recorded_at};
use crate::folder_db::RANGEE_DIR;
use crate::metadata::{Shot, read_shot};
use crate::names::split_extension;
use crate::{Error, Result};

pub const DCIM: &str = "DCIM";

const JPEG_EXTENSIONS: &[&str] = &["jpg", "jpeg"];
/// Only the HIF of a Fujifilm camera has been tested against a real file.
const HEIF_EXTENSIONS: &[&str] = &["hif", "heif", "heic"];
/// Only RAF has been tested against real files.
const RAW_EXTENSIONS: &[&str] = &[
    "raf", "cr2", "cr3", "nef", "nrw", "arw", "sr2", "srf", "orf", "rw2", "dng", "pef", "srw",
    "x3f", "3fr", "iiq", "erf", "kdc", "dcr", "mos", "mrw", "rwl",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Jpeg,
    /// A photo ready to be looked at, like a JPEG, in the HEIF format.
    Heif,
    Raw,
    Other,
}

impl Kind {
    pub fn of(name: &str) -> Kind {
        let extension = split_extension(name).1.unwrap_or("").to_ascii_lowercase();
        if JPEG_EXTENSIONS.contains(&extension.as_str()) {
            Kind::Jpeg
        } else if HEIF_EXTENSIONS.contains(&extension.as_str()) {
            Kind::Heif
        } else if RAW_EXTENSIONS.contains(&extension.as_str()) {
            Kind::Raw
        } else {
            Kind::Other
        }
    }

    /// Where a file stands among those of one photo: the one to look at
    /// first, the JPEG, then the HEIF, then the raw file.
    pub fn rank(self) -> u8 {
        match self {
            Kind::Jpeg => 0,
            Kind::Heif => 1,
            Kind::Raw => 2,
            Kind::Other => 3,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Jpeg => "jpeg",
            Kind::Heif => "heif",
            Kind::Raw => "raw",
            Kind::Other => "other",
        }
    }

    pub fn parse(text: &str) -> Option<Kind> {
        match text {
            "jpeg" => Some(Kind::Jpeg),
            "heif" => Some(Kind::Heif),
            "raw" => Some(Kind::Raw),
            "other" => Some(Kind::Other),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub modified: SystemTime,
    pub kind: Kind,
    /// Shooting time from the file, or its modification time when `dated` is false.
    pub taken_at: NaiveDateTime,
    pub dated: bool,
    /// Where it was taken, when the file says: latitude and longitude in
    /// degrees, north and east positive.
    pub position: Option<(f64, f64)>,
    /// Whether that position is not its own but the one of a photo taken
    /// shortly before or after (see [`crate::groups::borrow_positions`]).
    pub position_borrowed: bool,
    /// The checksum its content is known to have, when its drive keeps one:
    /// a file that no longer matches it is damaged, and is not copied.
    pub sha256: Option<String>,
}

/// Which kinds of files an import takes. Those left out stay at the origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Takes {
    /// The JPEG and HEIF files.
    pub pictures: bool,
    pub raws: bool,
    pub films: bool,
}

impl Takes {
    pub const ALL: Takes = Takes {
        pictures: true,
        raws: true,
        films: true,
    };

    /// The files to take among these. A file that is neither a photo nor a
    /// film goes with the one of the same name, and is taken if it has none.
    pub fn among<'a>(&self, files: &'a [SourceFile]) -> Vec<&'a SourceFile> {
        let nothing = Takes {
            pictures: false,
            raws: false,
            films: false,
        };
        if *self == nothing {
            return Vec::new();
        }
        let own = |file: &SourceFile| match file.kind {
            Kind::Jpeg | Kind::Heif => Some(self.pictures),
            Kind::Raw => Some(self.raws),
            Kind::Other => is_film(&file.name).then_some(self.films),
        };
        // Whether each photo or film, by its path without its extension,
        // has a file to take.
        let mut named: HashMap<PathBuf, bool> = HashMap::new();
        for file in files {
            if let Some(taken) = own(file) {
                *named.entry(file.path.with_extension("")).or_default() |= taken;
            }
        }
        files
            .iter()
            .filter(|file| {
                own(file).unwrap_or_else(|| {
                    let of = may_go_with(&file.path);
                    let of = of.iter().filter_map(|path| named.get(path));
                    of.copied().max().unwrap_or(true)
                })
            })
            .collect()
    }
}

/// The paths, without their extension, of the photos or films a file that is
/// neither goes with: `a.xmp` goes with `a.jpg`, `a.jpg.xmp` too.
fn may_go_with(path: &Path) -> [PathBuf; 2] {
    let short = path.with_extension("");
    [short.with_extension(""), short]
}

/// Whether `name` is that of an XMP file, which says things of a photo.
pub fn is_xmp(name: &str) -> bool {
    let extension = split_extension(name).1;
    extension.is_some_and(|extension| extension.eq_ignore_ascii_case("xmp"))
}

/// What an XMP file is about.
#[derive(Debug, Clone)]
pub(crate) struct About {
    /// The path of a file of the photo.
    pub(crate) photo: PathBuf,
    /// About that very file, as `1.RAF.xmp`, not about the photo, as `1.xmp`.
    pub(crate) one_file: bool,
}

/// What each XMP file among `files` is about, by its path; those about none
/// of these files are left out.
pub(crate) fn what_xmp_files_are_about(files: &[SourceFile]) -> HashMap<PathBuf, About> {
    let mut of_photo: HashMap<PathBuf, &SourceFile> = HashMap::new();
    let mut paths = HashSet::new();
    for file in files.iter().filter(|file| is_own(file)) {
        paths.insert(&file.path);
        let first = of_photo.entry(file.path.with_extension("")).or_insert(file);
        if file.kind.rank() < first.kind.rank() {
            *first = file;
        }
    }
    let about = |file: &SourceFile| {
        let short = file.path.with_extension("");
        let one_file = paths.contains(&short);
        let photo = match one_file {
            true => short,
            false => of_photo.get(&short)?.path.clone(),
        };
        Some((file.path.clone(), About { photo, one_file }))
    };
    let xmp = files.iter().filter(|file| is_xmp(&file.name));
    xmp.filter_map(about).collect()
}

/// Whether a file is a photo or a film, not one that goes with it.
fn is_own(file: &SourceFile) -> bool {
    file.kind != Kind::Other || is_film(&file.name)
}

/// Gives the files that are neither photos nor films the date of the one
/// they go with: an XMP file is often written long after its photo is taken,
/// and is filed where its photo is.
fn date_with_their_photo(files: &mut [SourceFile]) {
    let dates: HashMap<PathBuf, (NaiveDateTime, bool)> = files
        .iter()
        .filter(|file| is_own(file))
        .map(|file| (file.path.with_extension(""), (file.taken_at, file.dated)))
        .collect();
    for file in files.iter_mut().filter(|file| !is_own(file)) {
        let of = may_go_with(&file.path);
        if let Some(&date) = of.iter().find_map(|path| dates.get(path)) {
            (file.taken_at, file.dated) = date;
        }
    }
}

/// Every file under the card's `DCIM` folder, sorted by path.
pub fn scan_card(card_root: &Path) -> Result<Vec<SourceFile>> {
    scan_card_watched(card_root, &mut |_, _| {})
}

/// As `scan_card`, telling after each file how many were read, of how many:
/// a card full of photos takes a while.
pub fn scan_card_watched(
    card_root: &Path,
    told: &mut dyn FnMut(usize, usize),
) -> Result<Vec<SourceFile>> {
    let dcim = card_root.join(DCIM);
    if !dcim.is_dir() {
        return Err(Error::NoDcim(card_root.to_path_buf()));
    }
    scan_folder_watched(&dcim, told)
}

/// Every file under `root`, subfolders included, sorted by path.
pub fn scan_folder(root: &Path) -> Result<Vec<SourceFile>> {
    scan_folder_watched(root, &mut |_, _| {})
}

/// As `scan_folder`, telling after each file how many were read, of how many.
pub fn scan_folder_watched(
    root: &Path,
    told: &mut dyn FnMut(usize, usize),
) -> Result<Vec<SourceFile>> {
    let mut paths = Vec::new();
    collect_files(root, &mut paths)?;
    paths.sort();
    let mut files = paths
        .iter()
        .enumerate()
        .map(|(done, path)| {
            let described = describe(path);
            told(done + 1, paths.len());
            described
        })
        .collect::<Result<Vec<_>>>()?;
    date_with_their_photo(&mut files);
    Ok(files)
}

fn collect_files(dir: &Path, into: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir).map_err(Error::io(dir))? {
        let entry = entry.map_err(Error::io(dir))?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(Error::io(&path))?;
        if file_type.is_dir() {
            // rangée's own bookkeeping describes another drive, not photos.
            if entry.file_name() != RANGEE_DIR {
                collect_files(&path, into)?;
            }
        } else if file_type.is_file() {
            into.push(path);
        }
    }
    Ok(())
}

/// What importing needs to know of one file: its name, size, kind and when
/// it was shot.
pub fn describe(path: &Path) -> Result<SourceFile> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| Error::NonUnicodeName(path.to_path_buf()))?
        .to_string();
    let metadata = fs::metadata(path).map_err(Error::io(path))?;
    let modified = metadata.modified().map_err(Error::io(path))?;
    let kind = Kind::of(&name);
    let shot = match kind {
        Kind::Jpeg | Kind::Heif | Kind::Raw => read_shot(path).map_err(Error::io(path))?,
        Kind::Other if is_film(&name) => Shot {
            taken_at: recorded_at(path).map_err(Error::io(path))?,
            position: None,
        },
        Kind::Other => Shot::default(),
    };
    let exif_date = shot.taken_at;
    Ok(SourceFile {
        path: path.to_path_buf(),
        name,
        size: metadata.len(),
        modified,
        kind,
        taken_at: exif_date.unwrap_or_else(|| DateTime::<Local>::from(modified).naive_local()),
        dated: exif_date.is_some(),
        position: shot.position,
        position_borrowed: false,
        sha256: None,
    })
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};

    use super::*;

    #[test]
    fn reading_a_folder_tells_how_far_it_is_after_each_file() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a.txt", "b.txt", "c.txt"] {
            fs::write(dir.path().join(name), name).unwrap();
        }
        let mut told = Vec::new();
        let files =
            scan_folder_watched(dir.path(), &mut |done, total| told.push((done, total))).unwrap();
        assert_eq!(files.len(), 3);
        assert_eq!(told, [(1, 3), (2, 3), (3, 3)]);
    }

    #[test]
    fn an_import_takes_only_the_kinds_chosen_and_what_goes_with_them() {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "1.JPG",
            "1.RAF",
            "1.xmp",
            "2.HIF",
            "2.HIF.xmp",
            "3.MOV",
            "3.THM",
            "4.RAF",
            "note.txt",
        ] {
            fs::write(dir.path().join(name), name).unwrap();
        }
        let files = scan_folder(dir.path()).unwrap();
        let taken = |pictures, raws, films| -> Vec<&str> {
            let takes = Takes {
                pictures,
                raws,
                films,
            };
            let taken = takes.among(&files);
            taken.iter().map(|file| file.name.as_str()).collect()
        };
        assert_eq!(Takes::ALL.among(&files).len(), files.len());
        assert_eq!(
            taken(true, false, false),
            ["1.JPG", "1.xmp", "2.HIF", "2.HIF.xmp", "note.txt"]
        );
        assert_eq!(
            taken(false, true, false),
            ["1.RAF", "1.xmp", "4.RAF", "note.txt"]
        );
        assert_eq!(taken(false, false, true), ["3.MOV", "3.THM", "note.txt"]);
        assert!(taken(false, false, false).is_empty());
    }

    #[test]
    fn a_film_is_dated_by_what_it_says_and_not_by_its_file() {
        // Made one day after the start of 1904, which no file date is.
        let mut film = Vec::new();
        for (kind, content) in [
            (b"ftyp", b"mp42".to_vec()),
            (b"moov", {
                let mut header = vec![0u8, 0, 0, 0];
                header.extend_from_slice(&86_400u32.to_be_bytes());
                header.extend_from_slice(&[0u8; 92]);
                let mut inner = 108u32.to_be_bytes().to_vec();
                inner.extend_from_slice(b"mvhd");
                inner.extend(header);
                inner
            }),
        ] {
            film.extend_from_slice(&(content.len() as u32 + 8).to_be_bytes());
            film.extend_from_slice(kind);
            film.extend(content);
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("DSCF0001.MP4");
        fs::write(&path, film).unwrap();
        let other = dir.path().join("notes.txt");
        fs::write(&other, b"not a film").unwrap();

        let described = describe(&path).unwrap();

        assert!(described.dated);
        let made = Utc.with_ymd_and_hms(1904, 1, 2, 0, 0, 0).unwrap();
        assert_eq!(described.taken_at, made.with_timezone(&Local).naive_local());
        assert_eq!(described.kind, Kind::Other);
        assert!(!describe(&other).unwrap().dated);
    }

    #[test]
    fn kinds_follow_extensions_whatever_their_case() {
        assert_eq!(Kind::of("DSCF1.JPG"), Kind::Jpeg);
        assert_eq!(Kind::of("a.jpeg"), Kind::Jpeg);
        assert_eq!(Kind::of("DSCF1.HIF"), Kind::Heif);
        assert_eq!(Kind::of("phone.heic"), Kind::Heif);
        assert_eq!(Kind::parse(Kind::Heif.as_str()), Some(Kind::Heif));
        // Of the files of one photo, the JPEG is looked at before the HEIF,
        // and both before the raw file.
        assert!(Kind::Jpeg.rank() < Kind::Heif.rank());
        assert!(Kind::Heif.rank() < Kind::Raw.rank());
        assert!(Kind::Raw.rank() < Kind::Other.rank());
        assert_eq!(Kind::of("DSCF1.RAF"), Kind::Raw);
        assert_eq!(Kind::of("clip.MOV"), Kind::Other);
        assert_eq!(Kind::of("noextension"), Kind::Other);
    }

    #[test]
    fn a_card_without_dcim_is_refused() {
        let card = tempfile::tempdir().unwrap();
        assert!(matches!(scan_card(card.path()), Err(Error::NoDcim(_))));
    }
}
