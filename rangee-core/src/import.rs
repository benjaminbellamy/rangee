//! Brings files from a card or a folder into a library, filed by day or by
//! album.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use crate::ahead::{Ahead, read_ahead};
use crate::albums::Change;
use crate::copy::{
    CopyError, Partial, copy_verified, make_entries_last, remove_empty_incoming, rename_to_free,
    send_to_drive, waiting_name, write_aside,
};
use crate::device::{Device, described};
use crate::drives::in_no_library;
use crate::folder_db::{
    FileRecord, FolderDb, PositionOrigin, TAKEN_AT_FORMAT, has_folder_db, how_taken_in,
};
use crate::hash::{hash_file, hash_file_from_drive, hash_reader};
use crate::library_db::{AlbumTarget, KnownFile, Library, unix_seconds};
use crate::lock;
use crate::metadata::HowTaken;
use crate::moving;
use crate::names::{
    RAW_DIR, file_part, in_raw_dir, numbered, split_extension, validate_album_name, with_slashes,
};
use crate::platform::{available_space, on_same_file_system, sync_file_system};
use crate::scan::{About, Kind, SourceFile, is_xmp, what_xmp_files_are_about};
use crate::thumbs::{ThumbStore, make_thumbnail};
use crate::xmp::sidecar_name;
use crate::{Error, Result, now_utc};

use chrono::NaiveDate;

#[derive(Debug)]
pub enum Outcome {
    /// Copied and read back identical. `renamed` is true when another file of
    /// the album already had this name.
    Copied {
        destination: PathBuf,
        renamed: bool,
        /// The file itself was moved: it is no longer where it was.
        moved: bool,
    },
    /// The library already holds a file with the same content.
    AlreadyInLibrary {
        existing: PathBuf,
    },
    Failed {
        reason: String,
    },
}

#[derive(Debug)]
pub struct ImportedFile {
    pub source: SourceFile,
    /// Hash of the source, when it could be read to the end.
    pub sha256: Option<String>,
    pub outcome: Outcome,
}

#[derive(Debug)]
pub struct ImportReport {
    pub album_dir: PathBuf,
    /// One entry per file handled, in order. Files not reached are absent.
    pub files: Vec<ImportedFile>,
    pub cancelled: bool,
    /// Set when the drive stopped accepting writes, or kept giving back
    /// something else than what was written; the import ended there.
    pub stopped_by: Option<Error>,
}

impl ImportReport {
    pub fn completed(&self) -> bool {
        !self.cancelled && self.stopped_by.is_none()
    }
}

pub enum ImportEvent<'a> {
    FileStarted {
        index: usize,
        name: &'a str,
    },
    /// Bytes written or read back since the previous event. Over a whole
    /// import they add up to twice the size of the files copied.
    Bytes(u64),
    FileFinished {
        index: usize,
        file: &'a ImportedFile,
    },
    /// A file was copied, but its picture cannot be read: its photo has no
    /// small picture to show.
    NoThumbnail {
        name: &'a str,
        reason: &'a str,
    },
}

pub(crate) fn ensure_space(needed: u64, available: u64) -> Result<()> {
    if needed > available {
        return Err(Error::DriveFull { needed, available });
    }
    Ok(())
}

/// The month an import belongs to: that of its earliest file.
pub fn earliest_month(files: &[SourceFile]) -> Option<(i32, u32)> {
    use chrono::Datelike;
    files
        .iter()
        .map(|file| file.taken_at)
        .min()
        .map(|earliest| (earliest.year(), earliest.month()))
}

/// A part of an import: files, and the album they go to when they have one.
/// How fast an import is taken to go, in bytes of files per second, onto a
/// drive where none was measured yet: a card read at 80 MB/s, each file
/// written then read back.
pub const USUAL_SPEED: u64 = 40_000_000;

fn speed_file(root: &Path) -> PathBuf {
    root.join(crate::folder_db::RANGEE_DIR).join("import-speed")
}

/// How fast the last import onto the drive `root` went, in bytes of files
/// per second, to tell how long the next one takes; `None` before any. It
/// is kept on the drive, so that it is known wherever the drive is plugged.
pub fn remembered_speed(root: &Path) -> Result<Option<u64>> {
    let path = speed_file(root);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Error::io(&path)(error)),
    };
    match text.trim().parse::<u64>() {
        Ok(speed) if speed > 0 => Ok(Some(speed)),
        _ => Err(Error::BadValue {
            path,
            value: text.trim().to_string(),
        }),
    }
}

pub fn remember_speed(root: &Path, speed: u64) -> Result<()> {
    let path = speed_file(root);
    std::fs::write(&path, format!("{speed}\n")).map_err(Error::io(&path))
}

pub struct Batch {
    /// The album the files go to: the one of that name if the drive has
    /// one, whatever the dates of the files, or else a new one.
    pub album: Option<String>,
    pub files: Vec<SourceFile>,
    /// What to say of the photos copied: a title, a caption, keywords.
    /// Photos the drive already holds are left as they are.
    pub said: Change,
}

/// Copies `files` where they belong on the drive and returns one report per
/// folder filled, in order. Nothing at the origin is modified.
///
/// Without an album, each shooting day gets its own folder. With one, the
/// photos go into the album's folder when the album covers a single day, and
/// into one folder per day inside it otherwise; an album that held one day
/// directly is reorganised when it gains another.
///
/// The import ends at the first folder that is cancelled or stopped: the last
/// report then says so, and folders not reached have none.
pub fn import_sorted(
    library: &mut Library,
    files: Vec<SourceFile>,
    album: Option<&str>,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
) -> Result<Vec<ImportReport>> {
    let batch = Batch {
        album: album.map(str::to_string),
        files,
        said: Change::default(),
    };
    import_batches(library, vec![batch], cancel, on_event)
}

/// [`import_sorted`] for files that do not all go to the same album. Batches
/// that name the same album are one album. Nothing is copied when a name is
/// not acceptable.
pub fn import_batches(
    library: &mut Library,
    batches: Vec<Batch>,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
) -> Result<Vec<ImportReport>> {
    batches_from(library, Origin::Copied, batches, cancel, on_event)
}

/// [`import_batches`] for files that are not to stay where they are. Those on
/// the file system of the drive are moved, which writes nothing again: each
/// is read once, for its checksum. The others are copied, and it is for
/// [`crate::card_cleanup`] to delete them once the import is over.
///
/// Files of another drive of rangée are refused: its albums would miss them.
pub fn move_batches(
    library: &mut Library,
    batches: Vec<Batch>,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
) -> Result<Vec<ImportReport>> {
    for file in batches.iter().flat_map(|batch| &batch.files) {
        in_no_library(&file.path)?;
    }
    batches_from(library, Origin::Moved, batches, cancel, on_event)
}

/// [`import_batches`] for files of a phone or a camera plugged by USB, as
/// [`crate::device::describe`] tells of them.
pub fn import_batches_from(
    library: &mut Library,
    device: &dyn Device,
    batches: Vec<Batch>,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
) -> Result<Vec<ImportReport>> {
    batches_from(library, Origin::Device(device), batches, cancel, on_event)
}

/// Where the files of an import come from, and what becomes of them there.
#[derive(Clone, Copy)]
enum Origin<'a> {
    /// The computer, where they stay.
    Copied,
    /// The computer, where they do not stay if they can be moved.
    Moved,
    Device(&'a dyn Device),
}

impl<'a> Origin<'a> {
    fn device(self) -> Option<&'a dyn Device> {
        match self {
            Origin::Device(device) => Some(device),
            Origin::Copied | Origin::Moved => None,
        }
    }

    /// Whether `file` goes to the drive at `root` by changing its name only.
    /// One that changed since it was listed is copied, as is one whose state
    /// cannot be read: copying tells what is wrong. So is one whose path
    /// cannot be written down exactly.
    fn moves(self, file: &SourceFile, root: &Path) -> bool {
        matches!(self, Origin::Moved)
            && file.path.to_str().is_some()
            && fs::symlink_metadata(&file.path).is_ok_and(|found| {
                found.is_file()
                    && found.len() == file.size
                    && found.modified().is_ok_and(|at| at == file.modified)
            })
            && on_same_file_system(&file.path, root).unwrap_or(false)
    }

    /// The room the files take on the drive at `root`.
    fn room(self, files: &[SourceFile], root: &Path) -> u64 {
        let written = files.iter().filter(|file| !self.moves(file, root));
        written.map(|file| file.size).sum()
    }
}

/// The whole of a file of a device, handed over as it arrives.
fn arriving<'a>(device: &'a dyn Device, source: &SourceFile) -> io::Result<Box<dyn Read + 'a>> {
    let file = described(source)
        .ok_or_else(|| io::Error::other(format!("{}: not a file of a device", source.name)))?;
    device.read(&file).map_err(io::Error::other)
}

fn batches_from(
    library: &mut Library,
    origin: Origin<'_>,
    batches: Vec<Batch>,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
) -> Result<Vec<ImportReport>> {
    lock::refuse(library.root())?;
    moving::put_back(library.root())?;
    let batches = one_batch_per_album(batches)?;
    let mut needed = 0;
    for batch in &batches {
        if let Some(name) = &batch.album {
            library.can_import_to(name, &batch.files)?;
        }
        // A device is no folder of the computer: it cannot be the drive.
        if origin.device().is_none() {
            refuse_source_inside_drive(&batch.files, library.root())?;
        }
        needed += origin.room(&batch.files, library.root());
    }
    let available = available_space(library.root()).map_err(Error::io(library.root()))?;
    ensure_space(needed, available)?;

    let mut reports = Vec::new();
    let mut before = 0;
    for batch in batches {
        let folders = sort_into_folders(
            library,
            batch
                .files
                .into_iter()
                .map(|file| (file.taken_at.date(), file))
                .collect(),
            batch.album.as_deref(),
        )?;
        let said = batch.said;
        for (target, files) in folders {
            let count = files.len();
            let numbered = &mut |event: ImportEvent<'_>| {
                // Files are numbered over the whole import, not per folder.
                on_event(match event {
                    ImportEvent::FileStarted { index, name } => ImportEvent::FileStarted {
                        index: before + index,
                        name,
                    },
                    ImportEvent::FileFinished { index, file } => ImportEvent::FileFinished {
                        index: before + index,
                        file,
                    },
                    other @ (ImportEvent::Bytes(_) | ImportEvent::NoThumbnail { .. }) => other,
                })
            };
            let report = import_from(library, origin, files, &target, cancel, numbered, &|_| {})?;
            before += count;
            // Also when the import stopped: what was copied is annotated.
            let copied = copied_photos(&report);
            if said != Change::default() && !copied.is_empty() {
                library.annotate(&target, &copied, &said)?;
            }
            let completed = report.completed();
            reports.push(report);
            if !completed {
                return Ok(reports);
            }
        }
    }
    Ok(reports)
}

/// The photos a report says were copied, each once whatever its files. An
/// XMP file is none.
fn copied_photos(report: &ImportReport) -> Vec<String> {
    let mut photos: Vec<String> = Vec::new();
    for file in &report.files {
        if let Outcome::Copied { destination, .. } = &file.outcome
            && let Some(name) = destination.file_name().and_then(|name| name.to_str())
            && !is_xmp(name)
        {
            let photo = split_extension(name).0.to_string();
            if !photos.contains(&photo) {
                photos.push(photo);
            }
        }
    }
    photos
}

/// The batches with those of a same album joined, in the order albums first
/// appear. A name that is not portable, or two names that differ only by
/// case, are refused here: before anything is copied.
fn one_batch_per_album(batches: Vec<Batch>) -> Result<Vec<Batch>> {
    let mut joined: Vec<Batch> = Vec::new();
    for batch in batches {
        if let Some(name) = &batch.album {
            validate_album_name(name)?;
            let other = joined
                .iter()
                .filter_map(|known| known.album.as_ref())
                .find(|other| *other != name && other.to_lowercase() == name.to_lowercase());
            if let Some(other) = other {
                return Err(Error::AlbumNameCollision {
                    name: name.clone(),
                    existing: other.clone(),
                });
            }
        }
        match joined.iter_mut().find(|known| known.album == batch.album) {
            Some(known) => {
                known.files.extend(batch.files);
                // An album has one saying: the first given.
                if known.said == Change::default() {
                    known.said = batch.said;
                }
            }
            None => joined.push(batch),
        }
    }
    Ok(joined)
}

/// Decides the folder of each file, reorganising the album first when it has
/// to change shape: within one day its photos are in its folder, over
/// several days in one folder per day, over several months those are in one
/// folder per month, and over several years in one per year.
pub(crate) fn sort_into_folders<T>(
    library: &mut Library,
    files: Vec<(NaiveDate, T)>,
    album: Option<&str>,
) -> Result<Vec<(AlbumTarget, Vec<T>)>> {
    let mut by_day: BTreeMap<NaiveDate, Vec<T>> = BTreeMap::new();
    for (day, file) in files {
        by_day.entry(day).or_default().push(file);
    }
    let Some(name) = album else {
        return Ok(by_day
            .into_iter()
            .map(|(day, files)| (AlbumTarget::Day(day), files))
            .collect());
    };
    validate_album_name(name)?;
    refuse_case_collision(library, name)?;
    let folders = library.folders_of_album(name)?;
    let days = by_day.keys().copied().collect();
    let Some(placement) = library.settle_album(name, folders, &days)? else {
        return Ok(Vec::new());
    };
    let mut sorted: Vec<(AlbumTarget, Vec<T>)> = Vec::new();
    for (day, files) in by_day {
        let target = placement.folder(day);
        match sorted.last_mut() {
            // An album within one day has one folder for all of it.
            Some((last, held)) if *last == target => held.extend(files),
            _ => sorted.push((target, files)),
        }
    }
    Ok(sorted)
}

/// How many copies in a row may come back different from their source
/// before the drive is held faulty and the import stops. One can be an
/// accident; a drive that fails every file must not be fed the whole card.
const MISMATCHES_BEFORE_STOPPING: u32 = 3;

/// Copies `files` into the folder `target`, creating it if needed. Nothing at
/// the origin is modified.
pub fn import(
    library: &mut Library,
    files: Vec<SourceFile>,
    target: &AlbumTarget,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
) -> Result<ImportReport> {
    lock::refuse(library.root())?;
    import_with(library, files, target, cancel, on_event, &|_| {})
}

/// `after_sync` is handed to each copy; tests use it to damage copies the
/// way a failing drive would.
fn import_with(
    library: &mut Library,
    files: Vec<SourceFile>,
    target: &AlbumTarget,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
    after_sync: &dyn Fn(&Path),
) -> Result<ImportReport> {
    let origin = Origin::Copied;
    import_from(library, origin, files, target, cancel, on_event, after_sync)
}

/// How many files are written, and about how many bytes, before they are read
/// back together and listed. A hard disk waits each time it is asked to
/// finish what it writes, however little that is: done several times for each
/// file, that took longer than copying it. A group not proven yet is lost
/// when an import stops, so it is a few seconds of work.
const FILES_IN_A_GROUP: usize = 20;
const BYTES_IN_A_GROUP: u64 = 512 * 1024 * 1024;

/// A file written beside the album, still to be read back.
struct Written {
    /// Its rank in the import.
    index: usize,
    source: SourceFile,
    name: String,
    renamed: bool,
    partial: Partial,
}

/// Content being read: each piece is told, and none comes once the import is
/// cancelled.
struct Followed<'a> {
    content: Box<dyn Read + 'a>,
    cancel: &'a AtomicBool,
    on_read: &'a mut dyn FnMut(u64),
}

impl Read for Followed<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other("cancelled"));
        }
        let read = self.content.read(buffer)?;
        (self.on_read)(read as u64);
        Ok(read)
    }
}

/// A file to move into the album, once what moves is written down.
struct ToMove {
    index: usize,
    source: SourceFile,
    name: String,
    renamed: bool,
    sha256: String,
}

/// A copy to look at: what took its photo, and its small picture when the
/// folder has none of this photo yet.
struct ToLookAt {
    record: FileRecord,
    wants_thumbnail: bool,
}

/// What was found in a copy.
struct LookedAt {
    taken: Result<HowTaken>,
    thumbnail: Result<Option<Vec<u8>>>,
}

/// Looks at the copies as they come, until no more can come. Done in a
/// thread of its own: making a small picture takes as long as copying a
/// file, and does not need the drive, which just read the copy back.
fn look_at_copies(album_dir: &Path, copies: Receiver<ToLookAt>, found: Sender<LookedAt>) {
    // One small picture per photo: the first of its files that holds a
    // picture gives it.
    let mut made = HashSet::new();
    for copy in copies {
        let stem = &copy.record.stem;
        let thumbnail = if copy.wants_thumbnail && !made.contains(stem) {
            make_thumbnail(&album_dir.join(&copy.record.name))
        } else {
            Ok(None)
        };
        if let Ok(Some(_)) = &thumbnail {
            made.insert(stem.clone());
        }
        let looked = LookedAt {
            taken: how_taken_in(album_dir, &copy.record),
            thumbnail,
        };
        if found.send(looked).is_err() {
            return;
        }
    }
}

/// The folder being filled, and the files copied to it that the databases
/// do not list yet. These are kept here rather than in an open transaction,
/// which would keep the rest of the application from writing in the master
/// meanwhile.
struct Filling {
    folder: FolderDb,
    album_id: i64,
    thumbs: ThumbStore,
    unlisted: Vec<FileRecord>,
}

/// The two ends of the thread that looks at copies: it answers in the order
/// it was asked.
struct Looker {
    copies: Sender<ToLookAt>,
    found: Receiver<LookedAt>,
}

impl Filling {
    /// Keeps a copy to be listed, and has it looked at.
    fn add(&mut self, record: FileRecord, looker: &Looker) -> Result<()> {
        let wants_thumbnail = !self.thumbs.has(&record.stem)?;
        // Kept only along with its question: `list` waits for one answer
        // for each.
        self.unlisted.push(record.clone());
        looker
            .copies
            .send(ToLookAt {
                record,
                wants_thumbnail,
            })
            .expect("the copies are looked at until the import ends");
        Ok(())
    }

    /// Lists the files copied since the last time, once all of them were
    /// looked at. What could not be read of a copy does not keep it from
    /// being listed.
    fn list(
        &mut self,
        library: &Library,
        looker: &Looker,
        on_event: &mut dyn FnMut(ImportEvent<'_>),
    ) -> Result<()> {
        let group = std::mem::take(&mut self.unlisted);
        if group.is_empty() {
            return Ok(());
        }
        let mut failure = None;
        let mut taken = Vec::new();
        self.thumbs.begin()?;
        for record in &group {
            let looked = looker
                .found
                .recv()
                .expect("the copies are looked at until the import ends");
            match looked.thumbnail {
                Ok(Some(jpeg)) => self.thumbs.put(&record.stem, &jpeg)?,
                Ok(None) => {}
                Err(Error::Picture { reason, .. }) => on_event(ImportEvent::NoThumbnail {
                    name: &record.name,
                    reason: &reason,
                }),
                Err(error) => failure = failure.or(Some(error)),
            }
            taken.push(looked.taken.unwrap_or_else(|error| {
                failure.get_or_insert(error);
                HowTaken::default()
            }));
        }
        self.thumbs.commit()?;
        self.folder.begin()?;
        for (record, taken) in group.iter().zip(&taken) {
            self.folder.insert_file(record)?;
            self.folder.keep_how_taken(&record.stem, taken)?;
        }
        self.folder.commit()?;
        library.add_files(self.album_id, group.iter().zip(&taken))?;
        failure.map_or(Ok(()), Err)
    }

    /// Reads the XMP files that came with photos, before anything else is
    /// said of these. Tells whether there was any. One that cannot be read
    /// stays, and is told when the drive is next looked at.
    fn take_what_is_said(
        &mut self,
        report: &ImportReport,
        about: &HashMap<PathBuf, About>,
    ) -> Result<bool> {
        let mut any = false;
        for file in &report.files {
            let Outcome::Copied { destination, .. } = &file.outcome else {
                continue;
            };
            let of_a_photo = about.get(&file.source.path).is_some_and(|of| !of.one_file);
            if of_a_photo && let Some(stem) = destination.file_stem().and_then(|stem| stem.to_str())
            {
                match self.folder.take_sidecar(stem) {
                    Ok(()) => any = true,
                    Err(Error::Sidecar { .. } | Error::NoSuchPhoto { .. }) => {}
                    Err(error) => return Err(error),
                }
            }
        }
        Ok(any)
    }

    fn lists(&self, name: &str) -> Result<bool> {
        let waiting = self.unlisted.iter().any(|record| record.name == name);
        Ok(waiting || self.folder.has_name(name)?)
    }
}

fn import_from(
    library: &mut Library,
    origin: Origin<'_>,
    mut files: Vec<SourceFile>,
    target: &AlbumTarget,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
    after_sync: &dyn Fn(&Path),
) -> Result<ImportReport> {
    if let Some(name) = target.name() {
        validate_album_name(name)?;
    }
    if origin.device().is_none() {
        refuse_source_inside_drive(&files, library.root())?;
    }
    let needed = origin.room(&files, library.root());
    let available = available_space(library.root()).map_err(Error::io(library.root()))?;
    ensure_space(needed, available)?;

    let album_dir = library.album_dir(target);
    if let Some(name) = target.name() {
        refuse_case_collision(library, name)?;
    }
    if has_folder_db(&album_dir) {
        // Duplicate detection relies on the master knowing this album as it is.
        library.refresh_album(target)?;
    }

    let mut report = ImportReport {
        album_dir: album_dir.clone(),
        files: Vec::new(),
        cancelled: false,
        stopped_by: None,
    };
    // Each XMP file comes right after its photo, which decides of its name.
    let about = what_xmp_files_are_about(&files);
    let ranks: HashMap<PathBuf, usize> = files
        .iter()
        .enumerate()
        .map(|(rank, file)| (file.path.clone(), rank))
        .collect();
    files.sort_by_key(|file| match about.get(&file.path) {
        Some(about) => (ranks[&about.photo], 1),
        None => (ranks[&file.path], 0),
    });
    // A phone or a camera answers one question at a time: its files are
    // fetched when they are wanted.
    let (reader, ahead) = match origin.device() {
        Some(_) => (None, None),
        None => {
            let paths = files.iter().map(|file| file.path.clone()).collect();
            let (reader, ahead) = read_ahead(paths);
            (Some(reader), Some(ahead))
        }
    };
    let (copies, to_look_at) = channel();
    let (looked, found) = channel();
    let looker = Looker { copies, found };
    let mut said = false;
    let (reading, folder, filled) = (&*library, &album_dir, &mut report);
    let anything_said = &mut said;
    // Both threads end when what this closure holds is dropped, however it
    // ends.
    thread::scope(move |scope| {
        if let Some(reader) = reader {
            scope.spawn(move || reader.run());
        }
        scope.spawn(move || look_at_copies(folder, to_look_at, looked));
        let mut run = Run {
            library: reading,
            origin,
            ahead,
            about,
            places: HashMap::new(),
            target,
            cancel,
            on_event,
            after_sync,
            report: filled,
            files: Vec::new(),
            written: Vec::new(),
            to_move: Vec::new(),
            moves_noted: false,
            mismatches_in_a_row: 0,
            album: None,
            looker,
        };
        let went = run.copy(files);
        // However the copying ended, what is in the album is listed.
        let listed = run.list();
        run.files.sort_by_key(|(index, _)| *index);
        let Run {
            album,
            about,
            files,
            report: filled,
            ..
        } = run;
        filled.files = files.into_iter().map(|(_, file)| file).collect();
        went?;
        listed?;
        let Some(mut filling) = album else {
            return Ok(());
        };
        *anything_said = filling.take_what_is_said(filled, &about)?;
        if filled.stopped_by.is_none() {
            remove_empty_incoming(folder).map_err(Error::io(folder))?;
            let state = filling.folder.write_manifest_and_state()?;
            reading.set_album_state(filling.album_id, &state)?;
        }
        Ok(())
    })?;
    if said {
        library.refresh_album(target)?;
    }
    Ok(report)
}

/// An import into one folder while it goes on.
struct Run<'a> {
    library: &'a Library,
    origin: Origin<'a>,
    /// Gives the content of the files, for those of the computer.
    ahead: Option<Ahead>,
    /// What the XMP files among the files are about.
    about: HashMap<PathBuf, About>,
    /// Where the files looked at are on the drive, or will be, and whether
    /// this import brings them.
    places: HashMap<PathBuf, (PathBuf, bool)>,
    target: &'a AlbumTarget,
    cancel: &'a AtomicBool,
    on_event: &'a mut dyn FnMut(ImportEvent<'_>),
    after_sync: &'a dyn Fn(&Path),
    report: &'a mut ImportReport,
    /// What became of the files, with their rank: those of a group are
    /// settled after others that came later.
    files: Vec<(usize, ImportedFile)>,
    written: Vec<Written>,
    to_move: Vec<ToMove>,
    /// Files were moved that the databases do not list yet.
    moves_noted: bool,
    mismatches_in_a_row: u32,
    /// Made when there is something to put in it.
    album: Option<Filling>,
    looker: Looker,
}

impl Run<'_> {
    /// Copies the files into the folder of the target, group by group.
    fn copy(&mut self, files: Vec<SourceFile>) -> Result<()> {
        let went = self.write_all(files);
        if went.is_ok() && !self.report.cancelled {
            return self.settle();
        }
        for file in self.written.drain(..) {
            file.partial.discard();
        }
        self.to_move.clear();
        went
    }

    fn write_all(&mut self, files: Vec<SourceFile>) -> Result<()> {
        let mut files = files.into_iter().enumerate().peekable();
        while let Some((index, source)) = files.next() {
            if self.cancel.load(Ordering::Relaxed) {
                self.report.cancelled = true;
            }
            if self.is_over() {
                break;
            }
            (self.on_event)(ImportEvent::FileStarted {
                index,
                name: &source.name,
            });
            self.write_one(index, source)?;
            let waiting = self.written.len()
                + self.to_move.len()
                + self
                    .album
                    .as_ref()
                    .map_or(0, |filling| filling.unlisted.len());
            let bytes: u64 = self.written.iter().map(|file| file.source.size).sum();
            // A photo and its XMP file are of one group: an import that stops
            // between two groups does not part them.
            let parts = files
                .peek()
                .is_some_and(|(_, next)| self.about.contains_key(&next.path));
            if !parts && (waiting >= FILES_IN_A_GROUP || bytes >= BYTES_IN_A_GROUP) {
                self.settle()?;
                self.list()?;
            }
        }
        Ok(())
    }

    fn is_over(&self) -> bool {
        self.report.cancelled || self.report.stopped_by.is_some()
    }

    fn finish(
        &mut self,
        index: usize,
        source: SourceFile,
        sha256: Option<String>,
        outcome: Outcome,
    ) {
        let file = ImportedFile {
            source,
            sha256,
            outcome,
        };
        (self.on_event)(ImportEvent::FileFinished { index, file: &file });
        self.files.push((index, file));
    }

    fn finish_failed(&mut self, index: usize, source: SourceFile, error: &CopyError) {
        let reason = error.to_string();
        self.finish(index, source, None, Outcome::Failed { reason });
    }

    /// Writes one file beside the album, unless the drive holds it already.
    fn write_one(&mut self, index: usize, source: SourceFile) -> Result<()> {
        if let Some(ahead) = &mut self.ahead {
            ahead.next_file();
        }
        if let Some(about) = self.about.get(&source.path) {
            let about = about.clone();
            return self.write_xmp(index, source, &about);
        }
        // Only a proven copy may pass for one the drive holds: its source
        // may be deleted.
        if self.waiting().any(|(_, size)| size == source.size) {
            self.settle()?;
            if self.is_over() {
                return Ok(());
            }
        }
        let album_dir = self.report.album_dir.clone();
        let mut same_size = self.library.find_by_size(source.size)?;
        same_size.extend(
            self.album
                .iter()
                .flat_map(|filling| &filling.unlisted)
                .filter(|record| record.size == source.size)
                .map(|record| KnownFile {
                    path: album_dir.join(&record.name),
                    sha256: record.sha256.clone(),
                }),
        );
        let mut source_hash = None;
        if !same_size.is_empty() {
            match hash_source(self.origin.device(), &mut self.ahead, &source) {
                Ok(hash) => {
                    if is_damaged(&source, &hash) {
                        self.finish_failed(index, source, &CopyError::Damaged);
                        return Ok(());
                    }
                    if let Some(known) = same_size.into_iter().find(|k| k.sha256 == hash) {
                        let place = (known.path.clone(), false);
                        self.places.insert(source.path.clone(), place);
                        let outcome = Outcome::AlreadyInLibrary {
                            existing: known.path,
                        };
                        self.finish(index, source, Some(hash), outcome);
                        return Ok(());
                    }
                    source_hash = Some(hash);
                }
                Err(error) => {
                    self.finish_failed(index, source, &CopyError::Source(error));
                    return Ok(());
                }
            }
        }

        if self.album.is_none() {
            let folder = FolderDb::open_or_create(&album_dir)?;
            let album_id = self.library.register_album(self.target)?;
            // Until the import ends and writes the album's STATE, the master
            // must not pass for up to date.
            self.library.mark_album_stale(album_id)?;
            self.album = Some(Filling {
                folder,
                album_id,
                thumbs: ThumbStore::open_or_create(&album_dir)?,
                unlisted: Vec::new(),
            });
        }

        let wanted = match source.kind {
            Kind::Raw => in_raw_dir(&source.name),
            Kind::Jpeg | Kind::Heif | Kind::Other => source.name.clone(),
        };
        let place = loop {
            let filling = self.album.as_ref().expect("just set");
            let place = place_for(filling, &album_dir, &wanted, source.size, &mut || {
                if source_hash.is_none() {
                    source_hash =
                        Some(hash_source(self.origin.device(), &mut self.ahead, &source)?);
                }
                Ok(source_hash.clone().expect("just set"))
            })?;
            let place = match place {
                Ok(place) => place,
                Err(error) => {
                    self.finish_failed(index, source, &CopyError::Source(error));
                    return Ok(());
                }
            };
            // The drive itself tells whether a name is taken, and whether it
            // takes two names for the same one: a file still waiting under
            // such a name is put in the album first.
            let aside = |name: &str| waiting_name(name).to_lowercase();
            if !self
                .waiting()
                .any(|(name, _)| aside(name) == aside(&place.name))
            {
                break place;
            }
            self.settle()?;
            if self.is_over() {
                return Ok(());
            }
        };
        let Placement {
            name,
            renamed,
            already_there,
        } = place;
        let place = (album_dir.join(&name), true);
        self.places.insert(source.path.clone(), place);
        if let Some(sha256) = already_there {
            if is_damaged(&source, &sha256) {
                self.finish_failed(index, source, &CopyError::Damaged);
                return Ok(());
            }
            return self.accept(index, source, name, renamed, false, sha256);
        }

        self.bring(index, source, name, renamed, source_hash)
    }

    /// Writes an XMP file where its photo is, under the name the photo has
    /// there. It stays at the origin when the photo did not come from there
    /// now: what is said of a photo of the drive is not replaced.
    fn write_xmp(&mut self, index: usize, source: SourceFile, about: &About) -> Result<()> {
        let Some((photo, comes)) = self.places.get(&about.photo).cloned() else {
            let reason = "its photo was not imported".to_string();
            self.finish(index, source, None, Outcome::Failed { reason });
            return Ok(());
        };
        let place = xmp_place(&photo, about.one_file);
        let there = place.is_file();
        if there || !comes {
            return match hash_source(self.origin.device(), &mut self.ahead, &source) {
                Ok(hash) => {
                    let existing = if there { place } else { photo };
                    let outcome = Outcome::AlreadyInLibrary { existing };
                    self.finish(index, source, Some(hash), outcome);
                    Ok(())
                }
                Err(error) => {
                    self.finish_failed(index, source, &CopyError::Source(error));
                    Ok(())
                }
            };
        }
        let name = place
            .strip_prefix(&self.report.album_dir)
            .ok()
            .and_then(with_slashes)
            .expect("the photo comes to this album, which names it");
        self.bring(index, source, name, false, None)
    }

    /// Writes one file beside the album under a name that is free, or keeps
    /// it to be moved there.
    fn bring(
        &mut self,
        index: usize,
        source: SourceFile,
        name: String,
        renamed: bool,
        source_hash: Option<String>,
    ) -> Result<()> {
        if self.origin.moves(&source, self.library.root()) {
            return self.keep_to_move(index, source, name, renamed, source_hash);
        }
        let album_dir = self.report.album_dir.clone();
        let device = self.origin.device();
        let content: io::Result<Box<dyn Read + '_>> = match (device, &mut self.ahead) {
            (Some(device), _) => arriving(device, &source).map(|arriving| Box::new(arriving) as _),
            (None, Some(ahead)) if ahead.is_untouched() => Ok(Box::new(ahead)),
            (None, _) => fs::File::open(&source.path).map(|file| Box::new(file) as _),
        };
        let partial = content.map_err(CopyError::Source).and_then(|mut content| {
            write_aside(
                &mut content,
                device.map(|_| source.size),
                &album_dir,
                &name,
                source.modified,
                self.cancel,
                &mut |bytes| (self.on_event)(ImportEvent::Bytes(bytes)),
            )
        });
        match partial {
            Ok(partial) => self.written.push(Written {
                index,
                source,
                name,
                renamed,
                partial,
            }),
            Err(CopyError::Cancelled) => self.report.cancelled = true,
            Err(CopyError::Destination(error)) => self.stop(&source, error),
            Err(error) => self.finish_failed(index, source, &error),
        }
        Ok(())
    }

    /// The names and the sizes of the files that are not in the album yet.
    fn waiting(&self) -> impl Iterator<Item = (&str, u64)> {
        let written = self.written.iter().map(|file| (&file.name, &file.source));
        let to_move = self.to_move.iter().map(|file| (&file.name, &file.source));
        written
            .chain(to_move)
            .map(|(name, source)| (name.as_str(), source.size))
    }

    /// Reads a file for its checksum, unless `sha256` tells it, and keeps it
    /// to be moved with its group.
    fn keep_to_move(
        &mut self,
        index: usize,
        source: SourceFile,
        name: String,
        renamed: bool,
        sha256: Option<String>,
    ) -> Result<()> {
        // As much as a copy tells, so that the import adds up.
        let sha256 = if let Some(sha256) = sha256 {
            (self.on_event)(ImportEvent::Bytes(2 * source.size));
            Ok(sha256)
        } else {
            let content: io::Result<Box<dyn Read + '_>> = match &mut self.ahead {
                Some(ahead) if ahead.is_untouched() => Ok(Box::new(ahead)),
                _ => fs::File::open(&source.path).map(|file| Box::new(file) as _),
            };
            content.and_then(|content| {
                hash_reader(Followed {
                    content,
                    cancel: self.cancel,
                    on_read: &mut |bytes| (self.on_event)(ImportEvent::Bytes(2 * bytes)),
                })
            })
        };
        let sha256 = match sha256 {
            Ok(sha256) => sha256,
            Err(_) if self.cancel.load(Ordering::Relaxed) => {
                self.report.cancelled = true;
                return Ok(());
            }
            Err(error) => {
                self.finish_failed(index, source, &CopyError::Source(error));
                return Ok(());
            }
        };
        if is_damaged(&source, &sha256) {
            self.finish_failed(index, source, &CopyError::Damaged);
            return Ok(());
        }
        self.to_move.push(ToMove {
            index,
            source,
            name,
            renamed,
            sha256,
        });
        Ok(())
    }

    /// Moves the files that wait into the album. They are written down first:
    /// until the databases list them, nothing else tells where they were.
    fn move_waiting(&mut self) -> Result<()> {
        let group = std::mem::take(&mut self.to_move);
        let Some(last) = group.last().map(|file| file.source.clone()) else {
            return Ok(());
        };
        let album_dir = self.report.album_dir.clone();
        let root = self.library.root();
        let moves = group.iter().map(|file| (&*file.source.path, &*file.name));
        moving::note(root, &album_dir, moves)?;
        self.moves_noted = true;
        let mut folders = BTreeSet::new();
        for file in group {
            if self.is_over() {
                break;
            }
            let ToMove {
                index,
                source,
                name,
                renamed,
                sha256,
            } = file;
            let destination = album_dir.join(&name);
            let folder = destination.parent().unwrap_or(&album_dir).to_path_buf();
            let moved = fs::create_dir_all(&folder)
                .and_then(|()| rename_to_free(&source.path, &destination));
            folders.insert(folder);
            if moved.is_ok() {
                self.accept(index, source, name, renamed, true, sha256)?;
                continue;
            }
            // What cannot be renamed can often be copied, as between two
            // folders of a network; if not, copying tells why.
            let copied = copy_verified(
                &source.path,
                &album_dir,
                &name,
                source.modified,
                self.cancel,
                &mut |_| {},
            );
            match copied {
                Ok(sha256) => self.accept(index, source, name, renamed, false, sha256)?,
                Err(CopyError::Cancelled) => self.report.cancelled = true,
                Err(CopyError::Destination(error)) => self.stop(&source, error),
                Err(error) => self.finish_failed(index, source, &error),
            }
        }
        for folder in &folders {
            if let Err(CopyError::Destination(error)) = make_entries_last(folder) {
                self.stop(&last, error);
            }
        }
        Ok(())
    }

    /// The drive failed: the first failure is the one told.
    fn stop(&mut self, source: &SourceFile, error: io::Error) {
        if self.report.stopped_by.is_none() {
            let error = destination_error(self.library.root(), source, error);
            self.report.stopped_by = Some(error);
        }
    }

    /// Has the drive finish writing the files that wait, reads each back and
    /// puts those proven in the album.
    fn settle(&mut self) -> Result<()> {
        self.move_waiting()?;
        let group = std::mem::take(&mut self.written);
        let Some(first) = group.first() else {
            return Ok(());
        };
        let album_dir = self.report.album_dir.clone();
        // All at once first: asked file by file, a hard disk waits each time.
        let sent = sync_file_system(&album_dir)
            .map_err(CopyError::Destination)
            .and_then(|()| {
                group
                    .iter()
                    .try_for_each(|file| send_to_drive(&file.partial.path))
            });
        if let Err(error) = sent {
            for file in &group {
                file.partial.discard();
            }
            if let CopyError::Destination(error) = error {
                self.stop(&first.source, error);
            }
            return Ok(());
        }

        let last = group.last().expect("not empty").source.clone();
        let mut folders = BTreeSet::from([album_dir.clone()]);
        let mut drive_failed = false;
        for file in group {
            if self.cancel.load(Ordering::Relaxed) {
                self.report.cancelled = true;
            }
            if self.report.cancelled || drive_failed {
                file.partial.discard();
                continue;
            }
            if is_damaged(&file.source, &file.partial.hash) {
                file.partial.discard();
                self.finish_failed(file.index, file.source, &CopyError::Damaged);
                continue;
            }
            (self.after_sync)(&file.partial.path);
            let destination = album_dir.join(&file.name);
            let proven = file
                .partial
                .prove(self.cancel, &mut |bytes| {
                    (self.on_event)(ImportEvent::Bytes(bytes))
                })
                .and_then(|()| file.partial.put_at(&destination));
            match proven {
                Ok(()) => {
                    self.mismatches_in_a_row = 0;
                    folders.extend(destination.parent().map(Path::to_path_buf));
                    self.accept(
                        file.index,
                        file.source,
                        file.name,
                        file.renamed,
                        false,
                        file.partial.hash,
                    )?;
                }
                Err(CopyError::Cancelled) => self.report.cancelled = true,
                Err(CopyError::Destination(error)) => {
                    drive_failed = true;
                    self.stop(&file.source, error);
                }
                Err(error @ (CopyError::Source(_) | CopyError::Mismatch | CopyError::Damaged)) => {
                    self.finish_failed(file.index, file.source, &error);
                    self.mismatches_in_a_row += 1;
                    if self.mismatches_in_a_row == MISMATCHES_BEFORE_STOPPING {
                        drive_failed = true;
                        self.report.stopped_by.get_or_insert(Error::DriveFaulty {
                            drive: self.library.root().to_path_buf(),
                            failures: self.mismatches_in_a_row,
                        });
                    }
                }
            }
        }
        for folder in &folders {
            if let Err(CopyError::Destination(error)) = make_entries_last(folder) {
                self.stop(&last, error);
            }
        }
        Ok(())
    }

    /// Takes a file proven and in its place for copied.
    fn accept(
        &mut self,
        index: usize,
        source: SourceFile,
        name: String,
        renamed: bool,
        moved: bool,
        sha256: String,
    ) -> Result<()> {
        let destination = self.report.album_dir.join(&name);
        // It is no photo: what it says is read once all is in place.
        if self.about.contains_key(&source.path) {
            let outcome = Outcome::Copied {
                destination,
                renamed,
                moved,
            };
            self.finish(index, source, Some(sha256), outcome);
            return Ok(());
        }
        // Read from the drive: its file system may keep a coarser time than
        // the card's.
        let modified = fs::metadata(&destination)
            .and_then(|metadata| metadata.modified())
            .map_err(Error::io(&destination))?;
        let record = FileRecord {
            // A raw file in its subfolder is the same photo as the JPEG of
            // that name beside it.
            stem: split_extension(file_part(&name)).0.to_string(),
            name,
            size: source.size,
            mtime: unix_seconds(modified),
            sha256: sha256.clone(),
            kind: source.kind,
            taken_at: source.taken_at.format(TAKEN_AT_FORMAT).to_string(),
            dated: source.dated,
            imported_at: now_utc(),
            verified_at: None,
            position: source.position,
            position_origin: if source.position_borrowed {
                PositionOrigin::Borrowed
            } else {
                PositionOrigin::Photo
            },
            marked: false,
        };
        let filling = self
            .album
            .as_mut()
            .expect("made before any file is written");
        filling.add(record, &self.looker)?;
        let outcome = Outcome::Copied {
            destination,
            renamed,
            moved,
        };
        self.finish(index, source, Some(sha256), outcome);
        Ok(())
    }

    fn list(&mut self) -> Result<()> {
        match &mut self.album {
            Some(filling) => filling.list(self.library, &self.looker, self.on_event)?,
            None => return Ok(()),
        }
        if std::mem::take(&mut self.moves_noted) {
            moving::forget(self.library.root())?;
        }
        Ok(())
    }
}

/// Where the XMP file about the photo at `photo`, on the drive, goes: beside
/// the very file it is about, or in the folder of the album.
fn xmp_place(photo: &Path, one_file: bool) -> PathBuf {
    let folder = photo.parent().unwrap_or(photo);
    let name = photo.file_name().unwrap_or_default().to_string_lossy();
    if one_file {
        return folder.join(sidecar_name(&name));
    }
    let album = match folder.ends_with(RAW_DIR) {
        true => folder.parent().unwrap_or(folder),
        false => folder,
    };
    album.join(sidecar_name(split_extension(&name).0))
}

/// Whether a file, read as `sha256`, is not what it is known to be.
fn is_damaged(source: &SourceFile, sha256: &str) -> bool {
    source.sha256.as_ref().is_some_and(|known| known != sha256)
}

/// Read once to tell whether the drive holds the file, and once more if it is
/// to be copied: only for a file of a size the drive already holds.
fn hash_source(
    device: Option<&dyn Device>,
    ahead: &mut Option<Ahead>,
    source: &SourceFile,
) -> io::Result<String> {
    match (device, ahead) {
        (Some(device), _) => arriving(device, source).and_then(hash_reader),
        (None, Some(ahead)) if ahead.is_untouched() => hash_reader(ahead),
        (None, _) => hash_file(&source.path),
    }
}

fn destination_error(root: &Path, source: &SourceFile, error: io::Error) -> Error {
    if error.kind() == io::ErrorKind::StorageFull {
        // Zero when the drive cannot even be asked: it is full either way.
        let available = available_space(root).unwrap_or(0);
        return Error::DriveFull {
            needed: source.size,
            available,
        };
    }
    Error::io(root)(error)
}

/// Importing a drive into itself would duplicate nothing and, with deletion
/// asked for, would remove the only copy.
fn refuse_source_inside_drive(files: &[SourceFile], root: &Path) -> Result<()> {
    let drive = root.canonicalize().map_err(Error::io(root))?;
    for file in files {
        let file = file.path.canonicalize().map_err(Error::io(&file.path))?;
        if file.starts_with(&drive) {
            return Err(Error::SourceInsideDrive { file, drive });
        }
    }
    Ok(())
}

/// On Windows and macOS two albums whose names differ only by case would be
/// one folder, so they are not allowed to coexist.
pub(crate) fn refuse_case_collision(library: &Library, name: &str) -> Result<()> {
    for path in library.album_paths()? {
        if let Some(folder) = AlbumTarget::from_relative_path(&path)
            && let Some(existing) = folder.name()
            && existing != name
            && existing.to_lowercase() == name.to_lowercase()
        {
            return Err(Error::AlbumNameCollision {
                name: name.to_string(),
                existing: existing.to_string(),
            });
        }
    }
    Ok(())
}

/// Where a file goes in the album.
struct Placement {
    name: String,
    /// Its own name was taken by different content.
    renamed: bool,
    /// The hash of the file when it is there already, only not listed.
    already_there: Option<String>,
}

/// The name the file will have in the album: its own, or a numbered one when
/// that name is taken by different content. An import cut short (the power
/// lost, the drive unplugged) leaves copies that no database lists: such a
/// copy is found again here, read from the drive and compared, rather than
/// copied once more under another name. The inner error is that of the
/// source.
fn place_for(
    filling: &Filling,
    album_dir: &Path,
    name: &str,
    size: u64,
    hash_source: &mut dyn FnMut() -> io::Result<String>,
) -> Result<io::Result<Placement>> {
    let mut candidate = name.to_string();
    let mut n = 1;
    let already_there = loop {
        let path = album_dir.join(&candidate);
        if !filling.lists(&candidate)? {
            let there = match fs::metadata(&path) {
                Ok(there) => there,
                Err(error) if error.kind() == io::ErrorKind::NotFound => break None,
                Err(error) => return Err(Error::io(&path)(error)),
            };
            if there.is_file() && there.len() == size {
                let wanted = match hash_source() {
                    Ok(hash) => hash,
                    Err(error) => return Ok(Err(error)),
                };
                if hash_file_from_drive(&path).map_err(Error::io(&path))? == wanted {
                    break Some(wanted);
                }
            }
        }
        n += 1;
        candidate = numbered(name, n);
    };
    Ok(Ok(Placement {
        name: candidate,
        renamed: n > 1,
        already_there,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn import_notes(
        contents: &[&str],
        cancel: &AtomicBool,
        on_event: &mut dyn FnMut(ImportEvent<'_>),
        after_sync: &dyn Fn(&Path),
    ) -> (tempfile::TempDir, ImportReport) {
        let origin = tempfile::tempdir().unwrap();
        for (number, content) in contents.iter().enumerate() {
            fs::write(origin.path().join(format!("NOTE{number}.TXT")), content).unwrap();
        }
        let files = crate::scan::scan_folder(origin.path()).unwrap();
        let drive = tempfile::tempdir().unwrap();
        let mut library = Library::open_or_create(drive.path()).unwrap();
        let day = chrono::NaiveDate::from_ymd_opt(2026, 6, 22).unwrap();
        let target = AlbumTarget::Day(day);
        let report =
            import_with(&mut library, files, &target, cancel, on_event, after_sync).unwrap();
        (drive, report)
    }

    #[test]
    fn a_copy_not_proven_yet_never_passes_for_one_the_drive_holds() {
        let first = std::cell::Cell::new(true);
        let (_drive, report) = import_notes(
            &["the same", "the same"],
            &AtomicBool::new(false),
            &mut |_| {},
            &|copy| {
                if first.replace(false) {
                    fs::write(copy, "damaged!").unwrap();
                }
            },
        );

        assert!(matches!(report.files[0].outcome, Outcome::Failed { .. }));
        let Outcome::Copied { destination, .. } = &report.files[1].outcome else {
            panic!("not copied: {:?}", report.files[1].outcome);
        };
        assert_eq!(fs::read_to_string(destination).unwrap(), "the same");
    }

    #[test]
    fn the_report_keeps_the_order_of_the_files() {
        // The second is found to be there already while the third waits.
        let (_drive, report) = import_notes(
            &["one", "one", "three", "one", "fifth"],
            &AtomicBool::new(false),
            &mut |_| {},
            &|_| {},
        );

        let names: Vec<&str> = report
            .files
            .iter()
            .map(|f| f.source.name.as_str())
            .collect();
        assert_eq!(
            names,
            [
                "NOTE0.TXT",
                "NOTE1.TXT",
                "NOTE2.TXT",
                "NOTE3.TXT",
                "NOTE4.TXT"
            ]
        );
    }

    #[test]
    fn what_was_not_proven_when_an_import_is_cancelled_leaves_nothing_behind() {
        let cancel = AtomicBool::new(false);
        let (_drive, report) = import_notes(
            &["a", "bb", "ccc", "dddd"],
            &cancel,
            &mut |event| {
                if let ImportEvent::FileStarted { index: 3, .. } = event {
                    cancel.store(true, Ordering::Relaxed);
                }
            },
            &|_| {},
        );

        assert!(report.cancelled);
        assert!(report.files.is_empty());
        assert!(!report.album_dir.join("NOTE0.TXT").exists());
        let incoming = report.album_dir.join(".rangee/incoming");
        assert!(!incoming.exists() || fs::read_dir(incoming).unwrap().next().is_none());
    }

    /// Imports six files while `damaged` says, copy after copy, whether the
    /// drive gives back something else than what was written.
    fn import_onto_a_drive_that_damages(damaged: &dyn Fn(usize) -> bool) -> ImportReport {
        let origin = tempfile::tempdir().unwrap();
        for number in 1..=6 {
            let name = format!("NOTE{number}.TXT");
            fs::write(origin.path().join(&name), format!("content of {name}")).unwrap();
        }
        let files = crate::scan::scan_folder(origin.path()).unwrap();
        let drive = tempfile::tempdir().unwrap();
        let mut library = Library::open_or_create(drive.path()).unwrap();
        let day = chrono::NaiveDate::from_ymd_opt(2026, 6, 22).unwrap();
        let copies = std::cell::Cell::new(0);
        let report = import_with(
            &mut library,
            files,
            &AlbumTarget::Day(day),
            &AtomicBool::new(false),
            &mut |_| {},
            &|copy| {
                if damaged(copies.get()) {
                    fs::write(copy, "not what was written").unwrap();
                }
                copies.set(copies.get() + 1);
            },
        )
        .unwrap();
        let kept = fs::read_dir(&report.album_dir)
            .unwrap()
            .filter(|entry| entry.as_ref().unwrap().path().is_file())
            .count();
        let copied = report
            .files
            .iter()
            .filter(|file| matches!(file.outcome, Outcome::Copied { .. }))
            .count();
        assert_eq!(kept, copied, "only verified copies are in the album");
        report
    }

    #[test]
    fn three_damaged_copies_in_a_row_stop_the_import() {
        let report = import_onto_a_drive_that_damages(&|_| true);
        assert_eq!(report.files.len(), 3, "the other three were not tried");
        assert!(
            report
                .files
                .iter()
                .all(|file| matches!(file.outcome, Outcome::Failed { .. }))
        );
        assert!(matches!(
            report.stopped_by,
            Some(Error::DriveFaulty { failures: 3, .. })
        ));
        assert!(!report.completed());
    }

    #[test]
    fn damaged_copies_that_are_not_in_a_row_do_not_stop_the_import() {
        // Two damaged, one sound, two damaged, one sound.
        let report = import_onto_a_drive_that_damages(&|copy| copy % 3 != 2);
        assert_eq!(report.files.len(), 6);
        assert!(report.stopped_by.is_none());
        let failed = report
            .files
            .iter()
            .filter(|file| matches!(file.outcome, Outcome::Failed { .. }))
            .count();
        assert_eq!(failed, 4);
    }

    /// A folder of `count` text files, all of the same size, scanned.
    fn files_to_import(count: usize) -> (tempfile::TempDir, Vec<SourceFile>) {
        let origin = tempfile::tempdir().unwrap();
        for number in 0..count {
            fs::write(
                origin.path().join(format!("NOTE{number:02}.TXT")),
                format!("content of note {number:02}"),
            )
            .unwrap();
        }
        let files = crate::scan::scan_folder(origin.path()).unwrap();
        (origin, files)
    }

    fn a_day() -> AlbumTarget {
        AlbumTarget::Day(chrono::NaiveDate::from_ymd_opt(2026, 6, 22).unwrap())
    }

    #[test]
    fn copied_files_are_listed_group_by_group_and_all_of_them_in_the_end() {
        let count = 2 * FILES_IN_A_GROUP + 3;
        let (_origin, files) = files_to_import(count);
        let drive = tempfile::tempdir().unwrap();
        let mut library = Library::open_or_create(drive.path()).unwrap();
        let album_dir = library.album_dir(&a_day());
        let mut listed = Vec::new();
        let report = import(
            &mut library,
            files,
            &a_day(),
            &AtomicBool::new(false),
            &mut |event| {
                if let ImportEvent::FileFinished { .. } = event {
                    let folder = FolderDb::open_read_only(&album_dir).unwrap();
                    listed.push(folder.files().unwrap().len());
                }
            },
        )
        .unwrap();
        assert!(report.completed());
        assert_eq!(listed[0], 0);
        assert_eq!(listed[FILES_IN_A_GROUP], FILES_IN_A_GROUP);
        assert_eq!(listed[count - 1], 2 * FILES_IN_A_GROUP);
        let folder = FolderDb::open_or_create(&album_dir).unwrap();
        assert_eq!(folder.files().unwrap().len(), count);
        let size = report.files[0].source.size;
        assert_eq!(library.find_by_size(size).unwrap().len(), count);
    }

    #[test]
    fn what_was_copied_before_a_cancellation_is_listed() {
        let (_origin, files) = files_to_import(8);
        let drive = tempfile::tempdir().unwrap();
        let mut library = Library::open_or_create(drive.path()).unwrap();
        let cancel = AtomicBool::new(false);
        let report = import(&mut library, files, &a_day(), &cancel, &mut |event| {
            if let ImportEvent::FileFinished { index: 4, .. } = event {
                cancel.store(true, Ordering::Relaxed);
            }
        })
        .unwrap();
        assert!(report.cancelled);
        let folder = FolderDb::open_or_create(&report.album_dir).unwrap();
        assert_eq!(folder.files().unwrap().len(), 5);
    }

    #[test]
    fn two_files_of_one_group_with_the_same_content_are_copied_once() {
        let (origin, _) = files_to_import(2);
        fs::copy(
            origin.path().join("NOTE00.TXT"),
            origin.path().join("TWIN.TXT"),
        )
        .unwrap();
        let files = crate::scan::scan_folder(origin.path()).unwrap();
        let drive = tempfile::tempdir().unwrap();
        let mut library = Library::open_or_create(drive.path()).unwrap();
        let report = import(
            &mut library,
            files,
            &a_day(),
            &AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap();
        let known = report
            .files
            .iter()
            .filter(|file| matches!(file.outcome, Outcome::AlreadyInLibrary { .. }))
            .count();
        assert_eq!((report.files.len(), known), (3, 1));
    }

    #[test]
    fn a_copy_an_import_cut_short_left_unlisted_is_found_again() {
        let (origin, files) = files_to_import(3);
        let drive = tempfile::tempdir().unwrap();
        let mut library = Library::open_or_create(drive.path()).unwrap();
        let album_dir = library.album_dir(&a_day());
        fs::create_dir_all(&album_dir).unwrap();
        // One whole copy, and one of the right size with other content.
        fs::copy(
            origin.path().join("NOTE00.TXT"),
            album_dir.join("NOTE00.TXT"),
        )
        .unwrap();
        fs::write(album_dir.join("NOTE01.TXT"), "CONTENT of note 01").unwrap();
        let report = import(
            &mut library,
            files,
            &a_day(),
            &AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap();
        let placed: Vec<(String, bool)> = report
            .files
            .iter()
            .map(|file| match &file.outcome {
                Outcome::Copied {
                    destination,
                    renamed,
                    ..
                } => (
                    destination
                        .file_name()
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .to_string(),
                    *renamed,
                ),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(placed[0], ("NOTE00.TXT".to_string(), false));
        assert_eq!(placed[1], (numbered("NOTE01.TXT", 2), true));
        assert_eq!(placed[2], ("NOTE02.TXT".to_string(), false));
        let folder = FolderDb::open_or_create(&album_dir).unwrap();
        assert_eq!(folder.files().unwrap().len(), 3);
    }

    #[test]
    fn refuses_to_start_without_enough_space() {
        ensure_space(10, 10).unwrap();
        assert!(matches!(
            ensure_space(11, 10),
            Err(Error::DriveFull {
                needed: 11,
                available: 10
            })
        ));
    }
}
