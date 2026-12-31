//! What is done to albums once they exist: creating an empty one, renaming,
//! moving to the trash, moving photos from one to another, and moving
//! photos to the trash of their album and back.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{Datelike, NaiveDate};

use crate::elsewhere::refuse_name_elsewhere;
use crate::folder_db::{self, FileRecord, FolderDb, RANGEE_DIR, TAKEN_AT_FORMAT};
use crate::gone::{self, GoneFile};
use crate::import::{refuse_case_collision, sort_into_folders};
use crate::kept_albums::KeptAlbums;
use crate::library_db::{AlbumTarget, Discrepancy, DiscrepancyKind, KnownThere, Library};
use crate::lock;
use crate::names::{file_part, is_export_of, validate_album_name};
use crate::thumbs::ThumbStore;
use crate::xmp::{
    Annotations, Label, MOST_STARS, SaidLens, read_other_sidecar, read_sidecar, sidecar_name,
    write_sidecar,
};
use crate::{Error, Result};

/// Where albums moved to the trash are kept, under the `.rangee` folder of
/// the drive.
pub const TRASH_DIR: &str = "trash";

/// How many photos are moved between two writes of the databases to the
/// drive: few enough for little to be out of step if the drive is unplugged
/// meanwhile, many enough for a hard disk not to spend its time writing.
pub(crate) const PHOTOS_PER_WRITE: usize = 100;

/// The two folders a photo moves between, and their small pictures.
struct Stores<'a> {
    from_dir: &'a Path,
    to_dir: &'a Path,
    source_thumbs: &'a ThumbStore,
    thumbs: &'a ThumbStore,
}

/// Moves one photo, with all its files and its small picture. The folder it
/// leaves still tells of it: [`FolderDb::take_known`] is to come.
/// Returns whether it moved: it stays where it is when the folder it goes
/// to already holds a photo or a file of that name.
fn move_photo(files: &[FileRecord], stores: &Stores, destination: &mut FolderDb) -> Result<bool> {
    let stem = &files[0].stem;
    let mut taken = destination.has_photo(stem)?;
    for file in files {
        taken = taken || destination.has_name(&file.name)?;
    }
    let beside = companions(stores.from_dir, files)?;
    // A file left there by other software would be written over.
    taken = taken || beside.iter().any(|name| stores.to_dir.join(name).exists());
    if taken {
        return Ok(false);
    }
    move_files(files, stores.from_dir, stores.to_dir)?;
    for file in files {
        destination.insert_file(file)?;
    }
    destination.take_sidecar(stem)?;
    if let Some(jpeg) = stores.source_thumbs.get(stem)? {
        stores.thumbs.put(stem, &jpeg)?;
        stores.source_thumbs.remove(stem)?;
    }
    Ok(true)
}

/// The name the small picture of a photo in the trash is kept under: no
/// photo can be named so, a name holding no `/`.
fn trashed_thumb(stem: &str) -> String {
    format!("{}/{stem}", folder_db::TRASH_DIR)
}

/// The day a file recorded in the folder `dir` was taken.
fn day_of(record: &FileRecord, dir: &Path) -> Result<NaiveDate> {
    chrono::NaiveDateTime::parse_from_str(&record.taken_at, TAKEN_AT_FORMAT)
        .map(|taken| taken.date())
        .map_err(|_| Error::BadValue {
            path: dir.to_path_buf(),
            value: record.taken_at.clone(),
        })
}

/// The files of each photo together, in the order of the files.
pub(crate) fn by_photo(files: impl IntoIterator<Item = FileRecord>) -> Vec<Vec<FileRecord>> {
    let mut photos: Vec<Vec<FileRecord>> = Vec::new();
    for file in files {
        match photos
            .iter_mut()
            .find(|photo| photo[0].stem.eq_ignore_ascii_case(&file.stem))
        {
            Some(photo) => photo.push(file),
            None => photos.push(vec![file]),
        }
    }
    photos
}

/// The files a folder holds beside those of a photo that are about it
/// and go where it goes: its XMP file, the XMP file darktable writes
/// for each of its files (`DSCF1234.RAF.xmp`), and the copies of it other
/// software exported.
fn companions(dir: &Path, files: &[FileRecord]) -> Result<Vec<String>> {
    Ok(companions_among(
        dir,
        &folder_db::listed_exports(dir)?,
        files,
    ))
}

/// [`companions`] in a folder whose exported copies are listed already.
pub(crate) fn companions_among(
    dir: &Path,
    exports: &[String],
    files: &[FileRecord],
) -> Vec<String> {
    let stem = &files[0].stem;
    let mut names = vec![sidecar_name(stem)];
    names.extend(files.iter().map(|file| sidecar_name(&file.name)));
    names.retain(|name| dir.join(name).is_file());
    names.extend(
        exports
            .iter()
            .filter(|export| is_export_of(stem, file_part(export)))
            .cloned(),
    );
    names
}

/// Moves the files of a photo from a folder to another, with the files
/// that are about it, making the subfolder a raw file goes to.
fn move_files(files: &[FileRecord], from_dir: &Path, to_dir: &Path) -> Result<()> {
    let names = files
        .iter()
        .map(|file| file.name.clone())
        .chain(companions(from_dir, files)?);
    for name in names {
        let (old, new) = (from_dir.join(&name), to_dir.join(&name));
        if let Some(parent) = new.parent() {
            fs::create_dir_all(parent).map_err(Error::io(parent))?;
        }
        fs::rename(&old, &new).map_err(Error::io(&old))?;
    }
    Ok(())
}

/// What rangée does with what the XMP file of other software, such as
/// darktable's, says of a photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtherSidecarRule {
    /// What the photo does not have yet is taken from it.
    FillEmpty,
    /// What it says replaces what the photo has, when it is the more
    /// recent of the two files.
    LatestWins,
    /// It is shown, and nothing is taken from it.
    ShowOnly,
}

/// What a photo takes from the XMP file of other software, by the rule:
/// `said` and `other` are what rangée and that file say of it, and the
/// times are those of the two files (`None` when rangée has none).
/// What the other file leaves empty never takes anything away.
pub fn taken_from_other(
    rule: OtherSidecarRule,
    said: &Annotations,
    said_at: Option<i64>,
    other: &Annotations,
    other_at: i64,
) -> Change {
    let replaces = match rule {
        OtherSidecarRule::ShowOnly => return Change::default(),
        OtherSidecarRule::FillEmpty => false,
        OtherSidecarRule::LatestWins => said_at.is_none_or(|said_at| other_at > said_at),
    };
    let text = |said: &String, other: &String| {
        (!other.is_empty() && (replaces || said.is_empty())).then(|| other.clone())
    };
    let takes_keywords = !other.keywords.is_empty() && (replaces || said.keywords.is_empty());
    Change {
        stars: (other.stars > 0 && (replaces || said.stars == 0)).then_some(other.stars),
        label: (other.label.is_some() && (replaces || said.label.is_none())).then_some(other.label),
        title: text(&said.title, &other.title),
        caption: text(&said.caption, &other.caption),
        add_keywords: if takes_keywords {
            other.keywords.clone()
        } else {
            Vec::new()
        },
        remove_keywords: if takes_keywords {
            said.keywords.clone()
        } else {
            Vec::new()
        },
        // Other software repeats there what the camera said.
        lens: None,
    }
}

/// What to change in what is said of photos: each part that is `None`, or
/// empty for the keywords, is left as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Change {
    pub stars: Option<u8>,
    /// `Some(None)` takes the label away.
    pub label: Option<Option<Label>>,
    pub title: Option<String>,
    pub caption: Option<String>,
    pub add_keywords: Vec<String>,
    pub remove_keywords: Vec<String>,
    /// `Some(None)` leaves what the photo file says.
    pub lens: Option<Option<SaidLens>>,
}

impl Change {
    /// What to change for `from` to be as `to`. The people are not among
    /// what is changed that way.
    pub fn between(from: &Annotations, to: &Annotations) -> Change {
        let lacking = |all: &[String], of: &[String]| -> Vec<String> {
            all.iter()
                .filter(|word| !of.contains(word))
                .cloned()
                .collect()
        };
        Change {
            stars: (from.stars != to.stars).then_some(to.stars),
            label: (from.label != to.label).then_some(to.label),
            title: (from.title != to.title).then(|| to.title.clone()),
            caption: (from.caption != to.caption).then(|| to.caption.clone()),
            add_keywords: lacking(&to.keywords, &from.keywords),
            remove_keywords: lacking(&from.keywords, &to.keywords),
            lens: (from.lens != to.lens).then(|| to.lens.clone()),
        }
    }

    /// What is said of a photo once changed. A keyword is one whatever its
    /// case: it is not added twice, and is removed however it was typed.
    pub fn applied_to(&self, said: &Annotations) -> Annotations {
        let mut said = said.clone();
        if let Some(stars) = self.stars {
            said.stars = stars.min(MOST_STARS);
        }
        if let Some(label) = self.label {
            said.label = label;
        }
        if let Some(lens) = &self.lens {
            said.lens = lens.clone();
        }
        if let Some(title) = &self.title {
            said.title = title.trim().to_string();
        }
        if let Some(caption) = &self.caption {
            said.caption = caption.trim().to_string();
        }
        let same = |a: &str, b: &str| a.to_lowercase() == b.trim().to_lowercase();
        said.keywords
            .retain(|word| !self.remove_keywords.iter().any(|gone| same(word, gone)));
        for word in &self.add_keywords {
            let word = word.trim();
            if !word.is_empty() && !said.keywords.iter().any(|known| same(known, word)) {
                said.keywords.push(word.to_string());
            }
        }
        said
    }
}

/// A photo in the trash of an album.
#[derive(Debug, Clone, PartialEq)]
pub struct TrashedPhoto {
    pub stem: String,
    /// Its files, as they were named in the album.
    pub files: Vec<String>,
    /// Total size of its files.
    pub size: u64,
    pub taken_at: String,
    /// When it was moved to the trash, as a UTC timestamp.
    pub trashed_at: String,
}

/// What emptying the trash of an album deleted.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Emptied {
    pub photos: usize,
    pub bytes: u64,
}

/// What moving photos from an album to another did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct MoveReport {
    pub moved: usize,
    /// The photos left where they were, because the album they were going
    /// to already holds a photo or a file of that name.
    pub kept: Vec<String>,
    /// Those that moved to another album, with the day each was taken: what
    /// [`Library::move_back`] needs. Empty for the trash.
    pub photos: Vec<(NaiveDate, String)>,
}

/// How far apart the days of an album are, from the nearest: it decides
/// the shape of the album's folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Spread {
    OneDay,
    Days,
    Months,
    Years,
}

impl Spread {
    fn of(folder: &AlbumTarget) -> Spread {
        match folder {
            AlbumTarget::Day(_) | AlbumTarget::Album { .. } => Spread::OneDay,
            AlbumTarget::AlbumDay { .. } => Spread::Days,
            AlbumTarget::AlbumMonthDay { .. } => Spread::Months,
            AlbumTarget::AlbumYearDay { .. } => Spread::Years,
        }
    }

    fn over(days: &BTreeSet<NaiveDate>) -> Spread {
        let (Some(first), Some(last)) = (days.first(), days.last()) else {
            return Spread::OneDay;
        };
        if first.year() != last.year() {
            Spread::Years
        } else if first.month() != last.month() {
            Spread::Months
        } else if first != last {
            Spread::Days
        } else {
            Spread::OneDay
        }
    }
}

/// Where the photos of an album go, day by day.
pub(crate) struct Placement {
    name: String,
    spread: Spread,
    /// The month an album within one month is filed under.
    filed_under: (i32, u32),
}

impl Placement {
    /// The folder of the album for the photos of a day.
    pub(crate) fn folder(&self, day: NaiveDate) -> AlbumTarget {
        let ((year, month), name) = (self.filed_under, self.name.clone());
        match self.spread {
            Spread::OneDay => AlbumTarget::Album { year, month, name },
            Spread::Days => AlbumTarget::AlbumDay {
                year,
                month,
                name,
                day,
            },
            Spread::Months => AlbumTarget::AlbumMonthDay { name, day },
            Spread::Years => AlbumTarget::AlbumYearDay { name, day },
        }
    }
}

impl Library {
    /// Gives the album of that name, whose folders are `folders`, the shape
    /// it needs to hold photos of the days `coming` besides its own, and
    /// moves its folders there. An album grows from one day to several, to
    /// several months, to several years, and never back. `None` when the
    /// album has no folder and no day is coming.
    pub(crate) fn settle_album(
        &mut self,
        name: &str,
        folders: Vec<AlbumTarget>,
        coming: &BTreeSet<NaiveDate>,
    ) -> Result<Option<Placement>> {
        // Each folder with the day of its photos.
        let mut held: Vec<(AlbumTarget, Option<NaiveDate>)> = Vec::new();
        for folder in folders {
            let day = match &folder {
                AlbumTarget::Day(_) => continue,
                AlbumTarget::Album { .. } => {
                    let album_dir = self.album_dir(&folder);
                    let days = FolderDb::open_or_create(&album_dir)?.days()?;
                    if days.len() > 1 {
                        return Err(Error::AlbumSpansDays {
                            album: folder.relative_path(),
                        });
                    }
                    match days.into_iter().next() {
                        Some(day) => {
                            Some(NaiveDate::parse_from_str(&day, "%Y-%m-%d").map_err(|_| {
                                Error::BadValue {
                                    path: album_dir.clone(),
                                    value: day,
                                }
                            })?)
                        }
                        None => None,
                    }
                }
                AlbumTarget::AlbumDay { day, .. }
                | AlbumTarget::AlbumMonthDay { day, .. }
                | AlbumTarget::AlbumYearDay { day, .. } => Some(*day),
            };
            held.push((folder, day));
        }
        let mut days = coming.clone();
        days.extend(held.iter().filter_map(|(_, day)| *day));
        let spread = held
            .iter()
            .map(|(folder, _)| Spread::of(folder))
            .max()
            .unwrap_or(Spread::OneDay)
            .max(Spread::over(&days));
        let filed_under = held
            .iter()
            .filter(|(folder, _)| Spread::of(folder) <= Spread::Days)
            .map(|(folder, _)| (folder.year(), folder.month()))
            .min()
            .or(days.first().map(|day| (day.year(), day.month())));
        let Some(filed_under) = filed_under else {
            return Ok(None);
        };
        let placement = Placement {
            name: name.to_string(),
            spread,
            filed_under,
        };
        let alone = held.len() == 1;
        for (folder, day) in held {
            // An album that never received a photo has no day of its own:
            // alone, its empty database becomes that of the first day to
            // come. Beside other folders of the album it is left there.
            let Some(day) = day.or_else(|| coming.first().copied().filter(|_| alone)) else {
                continue;
            };
            let to = placement.folder(day);
            if to != folder {
                self.move_folder(&folder, &to)?;
            }
        }
        Ok(Some(placement))
    }

    /// Brings together the albums whose folders are at several places of
    /// the drive: one whose growing was cut short by an unplugged drive, or
    /// two of the same name made before a name was one album. Tells whether
    /// it had to, and the albums that could not be.
    pub(crate) fn gather_albums(
        &mut self,
        on_drive: &[AlbumTarget],
    ) -> Result<(bool, Vec<Discrepancy>)> {
        let mut places: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
        for folder in on_drive {
            if let (Some(name), Some(place)) = (folder.name(), folder.album_root()) {
                places.entry(name).or_default().insert(place);
            }
        }
        let mut scattered = Vec::new();
        let mut gathered = false;
        for (name, places) in places {
            if places.len() < 2 {
                continue;
            }
            gathered = true;
            let folders = on_drive
                .iter()
                .filter(|folder| folder.name() == Some(name))
                .cloned()
                .collect();
            match self.settle_album(name, folders, &BTreeSet::new()) {
                Ok(_) => {}
                // Told, and the rest of the drive is still read.
                Err(error @ (Error::AlbumExists(_) | Error::AlbumSpansDays { .. })) => {
                    scattered.push(Discrepancy {
                        album: name.to_string(),
                        name: error.to_string(),
                        kind: DiscrepancyKind::Scattered,
                    });
                }
                Err(error) => return Err(error),
            }
        }
        Ok((gathered, scattered))
    }

    /// The folders of an album that is on the drive.
    fn existing_folders_of(&self, name: &str) -> Result<Vec<AlbumTarget>> {
        let folders = self.folders_of_album(name)?;
        if folders.is_empty() {
            return Err(Error::NoSuchAlbum(name.to_string()));
        }
        Ok(folders)
    }

    /// Creates an empty album filed under a month.
    pub fn create_album(&mut self, year: i32, month: u32, name: &str) -> Result<AlbumTarget> {
        lock::refuse(self.root())?;
        validate_album_name(name)?;
        let album = AlbumTarget::Album {
            year,
            month,
            name: name.to_string(),
        };
        refuse_case_collision(self, name)?;
        // One name is one album on the whole drive.
        if let Some(existing) = self.folders_of_album(name)?.first() {
            return Err(Error::AlbumExists(
                existing.album_root().expect("an album has a folder"),
            ));
        }
        refuse_name_elsewhere(self, name, &[])?;
        let album_dir = self.album_dir(&album);
        if album_dir.exists() {
            return Err(Error::AlbumExists(album.relative_path()));
        }
        FolderDb::open_or_create(&album_dir)?.write_manifest_and_state()?;
        self.refresh_album(&album)?;
        Ok(album)
    }

    /// The folder of an album that is on the drive.
    fn existing_album_dir(&self, album: &AlbumTarget) -> Result<PathBuf> {
        let album_dir = self.album_dir(album);
        if album_dir.is_dir() {
            Ok(album_dir)
        } else {
            Err(Error::NoSuchAlbum(album.relative_path()))
        }
    }

    /// The folders that hold all of an album, relative to the library
    /// root: one, unless its folders are at several places of the drive.
    fn places_of(folders: &[AlbumTarget]) -> BTreeSet<String> {
        folders.iter().filter_map(AlbumTarget::album_root).collect()
    }

    /// Gives an album another name. It stays where it is filed, and its
    /// photos are not touched: only its folder is renamed. Returns its
    /// folders under their new name.
    pub fn rename_album(&mut self, name: &str, new_name: &str) -> Result<Vec<AlbumTarget>> {
        lock::refuse(self.root())?;
        let files = self.files_of_album_named(name)?.unwrap_or_default();
        refuse_name_elsewhere(self, new_name, &files)?;
        self.follow_rename(name, new_name)
    }

    /// Renames an album as another copy of the drive did, where the name was
    /// looked at.
    pub(crate) fn follow_rename(&mut self, name: &str, new_name: &str) -> Result<Vec<AlbumTarget>> {
        lock::refuse(self.root())?;
        validate_album_name(new_name)?;
        let folders = self.existing_folders_of(name)?;
        refuse_case_collision(self, new_name)?;
        // One name is one album on the whole drive.
        if let Some(taken) = self.folders_of_album(new_name)?.first() {
            return Err(Error::AlbumExists(
                taken.album_root().expect("an album has a folder"),
            ));
        }
        let renamed: Vec<AlbumTarget> = folders
            .iter()
            .map(|folder| folder.renamed(new_name))
            .collect();
        let places = Self::places_of(&folders)
            .into_iter()
            .zip(Self::places_of(&renamed));
        for (from, to) in places {
            let (from, to_dir) = (self.root().join(&from), self.root().join(&to));
            // A name that differs by case only is the same folder on some
            // drives: it is then there already, and is the album itself.
            if to_dir.exists() && !name.eq_ignore_ascii_case(new_name) {
                return Err(Error::AlbumExists(to));
            }
            fs::rename(&from, &to_dir).map_err(Error::io(&from))?;
        }
        // Only this album changed: the rest of the drive is not read again.
        for (old, new) in folders.iter().zip(&renamed) {
            // Its files are where they are since now.
            FolderDb::open_or_create(&self.album_dir(new))?.placed_now()?;
            self.forget_album(&old.relative_path())?;
            self.refresh_album(new)?;
        }
        crate::link::follow_rename(self.root(), name, new_name)?;
        Ok(renamed)
    }

    /// Moves an album to the trash of the drive if it holds no photo.
    pub fn trash_empty_album(&mut self, name: &str, when: &str) -> Result<()> {
        for folder in self.existing_folders_of(name)? {
            if !self.photos_in_album(&folder.relative_path())?.is_empty() {
                return Ok(());
            }
        }
        self.trash_album(name, when)?;
        Ok(())
    }

    /// Moves an album, with all it holds, to the trash kept on the drive,
    /// and returns where it is now. Nothing is erased: the folder can be
    /// moved back by hand.
    pub fn trash_album(&mut self, name: &str, when: &str) -> Result<PathBuf> {
        lock::refuse(self.root())?;
        let folders = self.existing_folders_of(name)?;
        let places = Self::places_of(&folders);
        // All of an album goes to the trash as one folder.
        let [place] = Vec::from_iter(&places)[..] else {
            return Err(Error::AlbumScattered(name.to_string()));
        };
        let from = self.root().join(place);
        let trash = self.root().join(RANGEE_DIR).join(TRASH_DIR);
        fs::create_dir_all(&trash).map_err(Error::io(&trash))?;
        let folder = place.rsplit('/').next().expect("a path has a last part");
        // Timestamps hold colons, which some drives refuse in names.
        let to = trash.join(format!("{} {folder}", when.replace(':', "-")));
        if to.exists() {
            return Err(Error::AlbumExists(to.display().to_string()));
        }
        // What the album held, while its databases are where they were.
        let mut gone = Vec::new();
        for folder in &folders {
            let place = folder.relative_path();
            let db = FolderDb::open_or_create(&self.album_dir(folder))?;
            for file in db.files()? {
                gone.push(GoneFile {
                    place: format!("{place}/{}", file.name),
                    sha256: file.sha256,
                    at: when.to_string(),
                });
            }
            // Those that had left it before: its database goes with it.
            for file in db.gone()? {
                gone.push(GoneFile {
                    place: format!("{place}/{}", file.name),
                    sha256: file.sha256,
                    at: file.at,
                });
            }
        }
        fs::rename(&from, &to).map_err(Error::io(&from))?;
        gone::add(self.root(), &gone)?;
        for folder in &folders {
            self.forget_album(&folder.relative_path())?;
        }
        // Had it been about to leave this drive only, the others would take
        // it for one this drive does not hold, and keep it.
        let mut choice = KeptAlbums::read(self.root())?;
        if choice.leaving.contains(&Some(name.to_string())) {
            choice.say(Some(name), Some(true), false);
            choice.write(self.root())?;
        }
        Ok(to)
    }

    /// Changes what is said of photos of a folder: each photo's XMP file is
    /// made to say it (see [`write_sidecar`]), and the databases follow.
    pub fn annotate(
        &mut self,
        album: &AlbumTarget,
        stems: &[String],
        change: &Change,
    ) -> Result<()> {
        self.annotate_telling(album, stems, change, &mut |_| {})
    }

    /// [`Library::annotate`], telling after each photo how many are done.
    pub fn annotate_telling(
        &mut self,
        album: &AlbumTarget,
        stems: &[String],
        change: &Change,
        on_photo: &mut dyn FnMut(usize),
    ) -> Result<()> {
        lock::refuse(self.root())?;
        let album_dir = self.existing_album_dir(album)?;
        let mut folder = FolderDb::open_or_create(&album_dir)?;
        // One write of the database for all the photos: one for each is
        // what takes the time on a hard disk, and more so on a network.
        folder.begin()?;
        // Before anything is written: a wrong name changes no photo.
        for stem in stems {
            if !folder.has_photo(stem)? {
                return Err(Error::NoSuchPhoto {
                    album: album_dir,
                    stem: stem.clone(),
                });
            }
        }
        for (done, stem) in stems.iter().enumerate() {
            let said = folder.annotations_of(stem)?;
            let wanted = change.applied_to(&said);
            if wanted != said {
                write_sidecar(&album_dir.join(sidecar_name(stem)), &wanted)?;
                folder.take_sidecar(stem)?;
            }
            on_photo(done + 1);
        }
        folder.commit()?;
        folder.write_manifest_and_state()?;
        self.refresh_from(album, &folder)
    }

    /// Has the XMP file of each photo that has one of these keywords give
    /// them with the parents they now have. `on_photo` is told how many are
    /// done, and of how many. Stopped before the end, it leaves the rest as
    /// it was.
    pub fn write_branches(
        &mut self,
        words: &[String],
        cancel: &AtomicBool,
        on_photo: &mut dyn FnMut(usize, usize),
    ) -> Result<()> {
        lock::refuse(self.root())?;
        let mut by_album: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (album, stem) in self.having_a_keyword(words)? {
            by_album.entry(album).or_default().push(stem);
        }
        let count = by_album.values().map(Vec::len).sum();
        let mut done = 0;
        for (path, stems) in by_album {
            let album = AlbumTarget::from_relative_path(&path).ok_or_else(|| Error::BadValue {
                path: self.root().to_path_buf(),
                value: path.clone(),
            })?;
            let album_dir = self.existing_album_dir(&album)?;
            let mut folder = FolderDb::open_or_create(&album_dir)?;
            folder.begin()?;
            for stem in &stems {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let sidecar = album_dir.join(sidecar_name(stem));
                if let Some(said) = read_sidecar(&sidecar)? {
                    write_sidecar(&sidecar, &said)?;
                    folder.take_sidecar(stem)?;
                }
                done += 1;
                on_photo(done, count);
            }
            folder.commit()?;
            folder.write_manifest_and_state()?;
            self.refresh_from(&album, &folder)?;
            if cancel.load(Ordering::Relaxed) {
                break;
            }
        }
        Ok(())
    }

    /// Takes into what rangée says of photos what the XMP files of other
    /// software say of them, by the rule, for the files that are new or
    /// changed since they were last taken. Returns how many photos
    /// changed, and the files that could not be read.
    pub fn take_from_other_sidecars(
        &mut self,
        rule: OtherSidecarRule,
    ) -> Result<(usize, Vec<String>)> {
        if rule == OtherSidecarRule::ShowOnly || lock::is_locked(self.root()) {
            return Ok((0, Vec::new()));
        }
        let (mut changed, mut unreadable) = (HashSet::new(), Vec::new());
        for (album, stem, name, other_at) in self.other_sidecars_to_take()? {
            let target =
                AlbumTarget::from_relative_path(&album).ok_or_else(|| Error::BadValue {
                    path: self.root().to_path_buf(),
                    value: album.clone(),
                })?;
            let album_dir = self.existing_album_dir(&target)?;
            match read_other_sidecar(&album_dir.join(&name)) {
                Ok(other) => {
                    let said = FolderDb::open_or_create(&album_dir)?.annotations_of(&stem)?;
                    let own = album_dir.join(sidecar_name(&stem));
                    let said_at = match own.is_file() {
                        true => Some(folder_db::file_stamp(&own)?.1),
                        false => None,
                    };
                    let other = Annotations {
                        keywords: other.flat_keywords(),
                        ..other.annotations
                    };
                    let change = taken_from_other(rule, &said, said_at, &other, other_at);
                    if change.applied_to(&said) != said {
                        self.annotate(&target, std::slice::from_ref(&stem), &change)?;
                        changed.insert((album.clone(), stem.to_lowercase()));
                    }
                }
                // Told, and not tried again until the file changes.
                Err(Error::Sidecar { .. }) => unreadable.push(format!("{album}/{name}")),
                Err(error) => return Err(error),
            }
            self.other_sidecar_taken(&album, &name)?;
        }
        Ok((changed.len(), unreadable))
    }

    /// Marks photos of a folder to be moved to its trash, or takes their
    /// mark away.
    pub fn mark_photos(
        &mut self,
        album: &AlbumTarget,
        stems: &[String],
        marked: bool,
    ) -> Result<()> {
        lock::refuse(self.root())?;
        let album_dir = self.existing_album_dir(album)?;
        let mut folder = FolderDb::open_or_create(&album_dir)?;
        folder.set_marked(stems, marked)?;
        folder.write_manifest_and_state()?;
        self.refresh_from(album, &folder)
    }

    /// Moves the marked photos of a folder, each with all its files, to the
    /// trash of that folder, from where they can be restored.
    ///
    /// A photo stays where it is, still marked, when the trash already
    /// holds a photo or a file of that name.
    pub fn trash_marked(&mut self, album: &AlbumTarget, when: &str) -> Result<MoveReport> {
        self.trash_those(album, when, &|file| file.marked)
    }

    /// Moves the photos of a folder that have those names to its trash, as
    /// [`Library::trash_marked`] does the marked ones.
    pub fn trash_photos(
        &mut self,
        album: &AlbumTarget,
        stems: &[String],
        when: &str,
    ) -> Result<MoveReport> {
        self.trash_those(album, when, &|file| {
            stems
                .iter()
                .any(|stem| stem.eq_ignore_ascii_case(&file.stem))
        })
    }

    fn trash_those(
        &mut self,
        album: &AlbumTarget,
        when: &str,
        those: &dyn Fn(&FileRecord) -> bool,
    ) -> Result<MoveReport> {
        lock::refuse(self.root())?;
        let album_dir = self.existing_album_dir(album)?;
        let trash_dir = album_dir.join(RANGEE_DIR).join(folder_db::TRASH_DIR);
        let mut folder = FolderDb::open_or_create(&album_dir)?;
        let thumbs = ThumbStore::open_or_create(&album_dir)?;
        let photos = by_photo(folder.files()?.into_iter().filter(|file| those(file)));
        // What is known of the photos in the trash is kept beside them, to
        // come back with them.
        let mut trash = FolderDb::open_or_create(&trash_dir)?;

        let mut report = MoveReport::default();
        for group in photos.chunks(PHOTOS_PER_WRITE) {
            let mut going = Vec::new();
            for files in group {
                let mut held = false;
                for file in files {
                    held = held || folder.trash_has(&file.stem, &file.name)?;
                }
                if !held {
                    going.push(files);
                }
            }
            trash.keep_known(&album_dir, &going)?;
            folder.begin()?;
            thumbs.begin()?;
            let mut moved = Ok(());
            for files in group {
                let stem = &files[0].stem;
                let trashed = (|| {
                    for file in files {
                        if folder.trash_has(stem, &file.name)? {
                            return Ok(false);
                        }
                    }
                    move_files(files, &album_dir, &trash_dir)?;
                    folder.put_in_trash(files, when)?;
                    folder.remove_photo(stem)?;
                    if let Some(jpeg) = thumbs.get(stem)? {
                        thumbs.put(&trashed_thumb(stem), &jpeg)?;
                        thumbs.remove(stem)?;
                    }
                    Ok(true)
                })();
                match trashed {
                    Ok(true) => report.moved += 1,
                    Ok(false) => report.kept.push(stem.clone()),
                    Err(error) => {
                        moved = Err(error);
                        break;
                    }
                }
            }
            // Whatever went wrong, the photos moved so far did move: what
            // was written about them is kept.
            thumbs.commit()?;
            folder.commit()?;
            moved?;
        }
        folder.write_manifest_and_state()?;
        self.refresh_from(album, &folder)?;
        Ok(report)
    }

    /// The photos in the trash of a folder, sorted by name.
    pub fn trashed_photos(&self, album: &AlbumTarget) -> Result<Vec<TrashedPhoto>> {
        let folder = FolderDb::open_or_create(&self.existing_album_dir(album)?)?;
        let mut photos: Vec<TrashedPhoto> = Vec::new();
        for file in folder.trashed()? {
            match photos
                .iter_mut()
                .find(|photo| photo.stem.eq_ignore_ascii_case(&file.record.stem))
            {
                Some(photo) => {
                    photo.size += file.record.size;
                    photo.files.push(file.record.name);
                }
                None => photos.push(TrashedPhoto {
                    stem: file.record.stem,
                    files: vec![file.record.name],
                    size: file.record.size,
                    taken_at: file.record.taken_at,
                    trashed_at: file.trashed_at,
                }),
            }
        }
        Ok(photos)
    }

    /// The small picture of a photo in the trash of a folder, as a JPEG,
    /// when it had one.
    pub fn trashed_thumbnail(&self, album: &AlbumTarget, stem: &str) -> Result<Option<Vec<u8>>> {
        ThumbStore::open_or_create(&self.existing_album_dir(album)?)?.get(&trashed_thumb(stem))
    }

    /// Puts photos back from the trash of a folder into that folder, as
    /// they were.
    ///
    /// A photo stays in the trash when the folder now holds a photo or a
    /// file of that name.
    pub fn restore_photos(&mut self, album: &AlbumTarget, stems: &[String]) -> Result<MoveReport> {
        lock::refuse(self.root())?;
        let album_dir = self.existing_album_dir(album)?;
        let trash_dir = album_dir.join(RANGEE_DIR).join(folder_db::TRASH_DIR);
        let mut folder = FolderDb::open_or_create(&album_dir)?;
        let thumbs = ThumbStore::open_or_create(&album_dir)?;
        let stems: HashSet<String> = stems.iter().map(|stem| stem.to_lowercase()).collect();
        let photos = by_photo(
            folder
                .trashed()?
                .into_iter()
                .map(|file| file.record)
                .filter(|record| stems.contains(&record.stem.to_lowercase())),
        );

        let mut trash = FolderDb::open_or_create(&trash_dir)?;

        let mut report = MoveReport::default();
        for group in photos.chunks(PHOTOS_PER_WRITE) {
            folder.begin()?;
            thumbs.begin()?;
            let mut moved = Ok(());
            let mut back: Vec<String> = Vec::new();
            for files in group {
                let stem = &files[0].stem;
                let restored = (|| {
                    let mut taken = folder.has_photo(stem)?;
                    for file in files {
                        taken = taken || folder.has_name(&file.name)?;
                    }
                    if taken {
                        return Ok(false);
                    }
                    move_files(files, &trash_dir, &album_dir)?;
                    for file in files {
                        folder.insert_file(file)?;
                        // What the album kept of it left with the photo.
                        folder.note_how_taken(file)?;
                    }
                    folder.take_sidecar(stem)?;
                    folder.take_from_trash(stem)?;
                    let kept = trashed_thumb(stem);
                    if let Some(jpeg) = thumbs.get(&kept)? {
                        thumbs.put(stem, &jpeg)?;
                        thumbs.remove(&kept)?;
                    }
                    Ok(true)
                })();
                match restored {
                    Ok(true) => back.push(stem.clone()),
                    Ok(false) => report.kept.push(stem.clone()),
                    Err(error) => {
                        moved = Err(error);
                        break;
                    }
                }
            }
            thumbs.commit()?;
            folder.commit()?;
            report.moved += back.len();
            // Nothing was kept of the photos an earlier rangée put there.
            let mut known = Vec::new();
            for stem in back {
                if trash.has_photo(&stem)? {
                    known.push(stem);
                }
            }
            folder.take_known(&trash_dir, &known)?;
            folder.unmarked_now(&known)?;
            trash.begin()?;
            for stem in &known {
                trash.remove_photo(stem)?;
            }
            trash.commit()?;
            moved?;
        }
        folder.write_manifest_and_state()?;
        self.refresh_from(album, &folder)?;
        Ok(report)
    }

    /// Deletes for good the photos in the trash of a folder.
    pub fn empty_trash(&mut self, album: &AlbumTarget) -> Result<Emptied> {
        self.empty_trash_of(album, &|_| true)
    }

    /// Deletes for good, from the trash of a folder, the photos whose names
    /// are among `those`. This is the only place where rangée deletes
    /// photos from the drive.
    pub(crate) fn empty_trash_of(
        &mut self,
        album: &AlbumTarget,
        those: &dyn Fn(&str) -> bool,
    ) -> Result<Emptied> {
        lock::refuse(self.root())?;
        let album_dir = self.existing_album_dir(album)?;
        let trash_dir = album_dir.join(RANGEE_DIR).join(folder_db::TRASH_DIR);
        let mut folder = FolderDb::open_or_create(&album_dir)?;
        let thumbs = ThumbStore::open_or_create(&album_dir)?;
        let mut emptied = Emptied::default();
        let (going, staying): (Vec<_>, Vec<_>) =
            by_photo(folder.trashed()?.into_iter().map(|file| file.record))
                .into_iter()
                .partition(|files| those(&files[0].stem));
        for files in &going {
            for name in companions(&trash_dir, files)? {
                let path = trash_dir.join(name);
                fs::remove_file(&path).map_err(Error::io(&path))?;
            }
            for file in files {
                let path = trash_dir.join(&file.name);
                match fs::remove_file(&path) {
                    Ok(()) => emptied.bytes += file.size,
                    // Already deleted by hand: it is gone all the same.
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => return Err(Error::io(&path)(error)),
                }
            }
            folder.take_from_trash(&files[0].stem)?;
            thumbs.remove(&trashed_thumb(&files[0].stem))?;
            emptied.photos += 1;
        }
        // What was kept of these photos goes with them.
        let known = trash_dir.join(RANGEE_DIR);
        if known.is_dir() {
            if staying.is_empty() {
                fs::remove_dir_all(&known).map_err(Error::io(&known))?;
            } else {
                let mut kept = FolderDb::open_or_create(&trash_dir)?;
                for files in &going {
                    kept.remove_photo(&files[0].stem)?;
                }
            }
        }
        // The master knows what the trash holds, to tell a card so.
        self.refresh_album(album)?;
        Ok(emptied)
    }

    /// Moves photos, each with all its files, out of the folder `from` and
    /// into an album: the one named `album`, or, without a name, the
    /// folders of photos filed by day only. Each photo
    /// goes to the folder of the day it was taken, as when imported.
    ///
    /// A photo whose name the album already holds stays where it is.
    pub fn move_photos(
        &mut self,
        from: &AlbumTarget,
        stems: &[String],
        album: Option<&str>,
    ) -> Result<MoveReport> {
        // Dropped on the album they are in: they are where they belong.
        if album.is_some() && from.name() == album {
            return Ok(MoveReport::default());
        }
        lock::refuse(self.root())?;
        let from_dir = self.existing_album_dir(from)?;
        let mut source = FolderDb::open_or_create(&from_dir)?;
        let report = self.take_photos_of(&from_dir, &mut source, stems, album)?;
        source.write_manifest_and_state()?;
        self.refresh_from(from, &source)?;
        Ok(report)
    }

    /// [`Library::move_photos`] out of any folder of this drive that is made
    /// as those of albums are: `from_dir`, told by `source`.
    pub(crate) fn take_photos_of(
        &mut self,
        from_dir: &Path,
        source: &mut FolderDb,
        stems: &[String],
        album: Option<&str>,
    ) -> Result<MoveReport> {
        // Names of photos are the same whatever their case.
        let stems: HashSet<String> = stems.iter().map(|stem| stem.to_lowercase()).collect();
        let wanted = |record: &FileRecord| stems.contains(&record.stem.to_lowercase());
        // One entry per photo: its day, and its files.
        let mut photos: Vec<(NaiveDate, Vec<FileRecord>)> = Vec::new();
        for record in source.files()?.into_iter().filter(wanted) {
            match photos
                .iter_mut()
                .find(|(_, files)| files[0].stem.eq_ignore_ascii_case(&record.stem))
            {
                Some((_, files)) => files.push(record),
                None => {
                    let day = day_of(&record, from_dir)?;
                    photos.push((day, vec![record]));
                }
            }
        }

        if let Some(name) = album
            && self.folders_of_album(name)?.is_empty()
        {
            let files = photos.iter().flat_map(|(_, files)| files);
            let files: Vec<KnownThere> = files.map(KnownThere::from).collect();
            refuse_name_elsewhere(self, name, &files)?;
        }

        let mut report = MoveReport::default();
        let source_thumbs = ThumbStore::open_or_create(from_dir)?;
        for (target, photos) in sort_into_folders(self, photos, album)? {
            let to_dir = self.album_dir(&target);
            // Photos filed by day that are dropped on the days: already there.
            if to_dir == from_dir {
                continue;
            }
            let mut destination = FolderDb::open_or_create(&to_dir)?;
            let thumbs = ThumbStore::open_or_create(&to_dir)?;
            for group in photos.chunks(PHOTOS_PER_WRITE) {
                let stores = Stores {
                    from_dir,
                    to_dir: &to_dir,
                    source_thumbs: &source_thumbs,
                    thumbs: &thumbs,
                };
                destination.begin()?;
                source_thumbs.begin()?;
                thumbs.begin()?;
                let mut moved = Ok(());
                let mut arrived: Vec<String> = Vec::new();
                let mut days: Vec<NaiveDate> = Vec::new();
                for files in group {
                    match move_photo(files, &stores, &mut destination) {
                        Ok(true) => {
                            arrived.push(files[0].stem.clone());
                            days.push(day_of(&files[0], from_dir)?);
                        }
                        Ok(false) => report.kept.push(files[0].stem.clone()),
                        Err(error) => {
                            moved = Err(error);
                            break;
                        }
                    }
                }
                // Whatever went wrong, the photos moved so far did move:
                // what was written about them is kept.
                thumbs.commit()?;
                source_thumbs.commit()?;
                destination.commit()?;
                destination.take_known(from_dir, &arrived)?;
                source.begin()?;
                for stem in &arrived {
                    source.remove_photo(stem)?;
                }
                source.commit()?;
                report.moved += arrived.len();
                report.photos.extend(days.into_iter().zip(arrived));
                moved?;
            }
            destination.write_manifest_and_state()?;
            self.refresh_from(&target, &destination)?;
        }
        Ok(report)
    }

    /// Puts photos that [`Self::move_photos`] took from the folder `from`
    /// to the album `album` back where they were. They are looked for by
    /// name and day: the folders of that album may have changed since.
    ///
    /// Nothing moves when either album is no longer there under its name.
    pub fn move_back(
        &mut self,
        album: Option<&str>,
        from: &AlbumTarget,
        photos: &[(NaiveDate, String)],
    ) -> Result<MoveReport> {
        lock::refuse(self.root())?;
        if let Some(name) = from.name() {
            self.existing_folders_of(name)?;
        }
        let folders = match album {
            Some(name) => self.existing_folders_of(name)?,
            None => photos
                .iter()
                .map(|(day, _)| *day)
                .collect::<BTreeSet<NaiveDate>>()
                .into_iter()
                .map(AlbumTarget::Day)
                .collect(),
        };
        let wanted: HashSet<(NaiveDate, String)> = photos
            .iter()
            .map(|(day, stem)| (*day, stem.to_lowercase()))
            .collect();
        let mut report = MoveReport::default();
        for folder in folders {
            let dir = self.existing_album_dir(&folder)?;
            let mut stems: Vec<String> = Vec::new();
            for files in by_photo(FolderDb::open_or_create(&dir)?.files()?) {
                let day = day_of(&files[0], &dir)?;
                if wanted.contains(&(day, files[0].stem.to_lowercase())) {
                    stems.push(files[0].stem.clone());
                }
            }
            if stems.is_empty() {
                continue;
            }
            let back = self.move_photos(&folder, &stems, from.name())?;
            report.moved += back.moved;
            report.kept.extend(back.kept);
        }
        Ok(report)
    }
}
