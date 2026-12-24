//! Brings files from a card or a folder into a library, filed by day or by
//! album.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use crate::ahead::{Ahead, read_ahead};
use crate::albums::Change;
use crate::copy::{CopyError, copy_verified_from, place_verified, remove_empty_incoming};
use crate::device::{Device, described};
use crate::folder_db::{
    FileRecord, FolderDb, PositionOrigin, TAKEN_AT_FORMAT, has_folder_db, how_taken_in,
};
use crate::hash::{hash_file, hash_file_from_drive, hash_reader};
use crate::library_db::{AlbumTarget, KnownFile, Library, unix_seconds};
use crate::metadata::HowTaken;
use crate::names::{file_part, in_raw_dir, numbered, split_extension, validate_album_name};
use crate::platform::available_space;
use crate::scan::{Kind, SourceFile};
use crate::thumbs::{ThumbStore, make_thumbnail};
use crate::{Error, Result, now_utc};

use chrono::NaiveDate;

#[derive(Debug)]
pub enum Outcome {
    /// Copied and read back identical. `renamed` is true when another file of
    /// the album already had this name.
    Copied {
        destination: PathBuf,
        renamed: bool,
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
    batches_from(library, None, batches, cancel, on_event)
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
    batches_from(library, Some(device), batches, cancel, on_event)
}

/// The whole of a file of a device, handed over as it arrives.
fn arriving<'a>(device: &'a dyn Device, source: &SourceFile) -> io::Result<Box<dyn Read + 'a>> {
    let file = described(source)
        .ok_or_else(|| io::Error::other(format!("{}: not a file of a device", source.name)))?;
    device.read(&file).map_err(io::Error::other)
}

fn batches_from(
    library: &mut Library,
    device: Option<&dyn Device>,
    batches: Vec<Batch>,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
) -> Result<Vec<ImportReport>> {
    let batches = one_batch_per_album(batches)?;
    let mut needed = 0;
    for batch in &batches {
        // A device is no folder of the computer: it cannot be the drive.
        if device.is_none() {
            refuse_source_inside_drive(&batch.files, library.root())?;
        }
        needed += batch.files.iter().map(|file| file.size).sum::<u64>();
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
            let report = import_from(library, device, files, &target, cancel, numbered, &|_| {})?;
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

/// The photos a report says were copied, each once whatever its files.
fn copied_photos(report: &ImportReport) -> Vec<String> {
    let mut photos: Vec<String> = Vec::new();
    for file in &report.files {
        if let Outcome::Copied { destination, .. } = &file.outcome
            && let Some(name) = destination.file_name().and_then(|name| name.to_str())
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
    import_from(library, None, files, target, cancel, on_event, after_sync)
}

/// How many files are copied between two writes of the databases. Each write
/// makes a hard disk wait several times, whatever it writes: done for each
/// file, that took longer than copying it.
const FILES_IN_A_GROUP: usize = 20;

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

    fn lists(&self, name: &str) -> Result<bool> {
        let waiting = self.unlisted.iter().any(|record| record.name == name);
        Ok(waiting || self.folder.has_name(name)?)
    }
}

/// The files are those of `device` when there is one, of the computer
/// otherwise.
fn import_from(
    library: &mut Library,
    device: Option<&dyn Device>,
    files: Vec<SourceFile>,
    target: &AlbumTarget,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
    after_sync: &dyn Fn(&Path),
) -> Result<ImportReport> {
    if let Some(name) = target.name() {
        validate_album_name(name)?;
    }
    if device.is_none() {
        refuse_source_inside_drive(&files, library.root())?;
    }
    let needed = files.iter().map(|file| file.size).sum();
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
    // A phone or a camera answers one question at a time: its files are
    // fetched when they are wanted.
    let (reader, ahead) = match device {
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
    let library: &Library = library;
    let (folder, filled) = (&album_dir, &mut report);
    // Both threads end when what this closure holds is dropped, however it
    // ends.
    thread::scope(move |scope| {
        if let Some(reader) = reader {
            scope.spawn(move || reader.run());
        }
        scope.spawn(move || look_at_copies(folder, to_look_at, looked));
        let looker = looker;
        let mut album: Option<Filling> = None;
        let went = copy_files(
            library, device, ahead, files, target, cancel, on_event, after_sync, filled,
            &mut album, &looker,
        );
        let Some(mut filling) = album else {
            return went;
        };
        // However the copying ended, what was copied is listed.
        let listed = filling.list(library, &looker, on_event);
        went?;
        listed?;
        if filled.stopped_by.is_none() {
            remove_empty_incoming(folder).map_err(Error::io(folder))?;
            let state = filling.folder.write_manifest_and_state()?;
            library.set_album_state(filling.album_id, &state)?;
        }
        Ok(())
    })?;
    Ok(report)
}

/// Copies the files one after the other into the folder of `target`, which
/// is made when there is something to put in it. `ahead` gives the content
/// of these same files, for those of the computer.
#[allow(clippy::too_many_arguments)]
fn copy_files(
    library: &Library,
    device: Option<&dyn Device>,
    mut ahead: Option<Ahead>,
    files: Vec<SourceFile>,
    target: &AlbumTarget,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ImportEvent<'_>),
    after_sync: &dyn Fn(&Path),
    report: &mut ImportReport,
    album: &mut Option<Filling>,
    looker: &Looker,
) -> Result<()> {
    let album_dir = report.album_dir.clone();
    let mut mismatches_in_a_row = 0;

    for (index, source) in files.into_iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            break;
        }
        on_event(ImportEvent::FileStarted {
            index,
            name: &source.name,
        });

        let finish = |report: &mut ImportReport,
                      on_event: &mut dyn FnMut(ImportEvent<'_>),
                      sha256,
                      outcome| {
            report.files.push(ImportedFile {
                source: source.clone(),
                sha256,
                outcome,
            });
            let file = report.files.last().expect("just pushed");
            on_event(ImportEvent::FileFinished { index, file });
        };

        if let Some(ahead) = &mut ahead {
            ahead.next_file();
        }
        // Read once to tell, and once more if it is to be copied: only for
        // a file of a size the drive already holds.
        let mut hash_source = || match (device, &mut ahead) {
            (Some(device), _) => arriving(device, &source).and_then(hash_reader),
            (None, Some(ahead)) => hash_reader(ahead),
            (None, None) => hash_file(&source.path),
        };
        let mut same_size = library.find_by_size(source.size)?;
        same_size.extend(
            album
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
            match hash_source() {
                Ok(hash) => {
                    if let Some(known) = same_size.into_iter().find(|k| k.sha256 == hash) {
                        let outcome = Outcome::AlreadyInLibrary {
                            existing: known.path,
                        };
                        finish(report, on_event, Some(hash), outcome);
                        continue;
                    }
                    source_hash = Some(hash);
                }
                Err(error) => {
                    let reason = CopyError::Source(error).to_string();
                    finish(report, on_event, None, Outcome::Failed { reason });
                    continue;
                }
            }
        }

        if album.is_none() {
            let folder = FolderDb::open_or_create(&album_dir)?;
            let album_id = library.register_album(target)?;
            // Until the import ends and writes the album's STATE, the master
            // must not pass for up to date.
            library.mark_album_stale(album_id)?;
            *album = Some(Filling {
                folder,
                album_id,
                thumbs: ThumbStore::open_or_create(&album_dir)?,
                unlisted: Vec::new(),
            });
        }
        let filling = album.as_mut().expect("just set");

        let wanted = match source.kind {
            Kind::Raw => in_raw_dir(&source.name),
            Kind::Jpeg | Kind::Heif | Kind::Other => source.name.clone(),
        };
        let place = match place_for(filling, &album_dir, &wanted, source.size, &mut || {
            if source_hash.is_none() {
                source_hash = Some(hash_source()?);
            }
            Ok(source_hash.clone().expect("just set"))
        })? {
            Ok(place) => place,
            Err(error) => {
                let reason = CopyError::Source(error).to_string();
                finish(report, on_event, None, Outcome::Failed { reason });
                continue;
            }
        };
        let Placement {
            name: dest_name,
            renamed,
            already_there,
        } = place;
        let copied = match device {
            _ if already_there.is_some() => Ok(already_there.expect("just checked")),
            Some(device) => arriving(device, &source)
                .map_err(CopyError::Source)
                .and_then(|mut arriving| {
                    copy_verified_from(
                        &mut arriving,
                        source.size,
                        &album_dir,
                        &dest_name,
                        source.modified,
                        cancel,
                        &mut |bytes| on_event(ImportEvent::Bytes(bytes)),
                    )
                }),
            None => {
                let content: io::Result<Box<dyn Read + '_>> = match &mut ahead {
                    Some(ahead) if ahead.is_untouched() => Ok(Box::new(ahead)),
                    _ => fs::File::open(&source.path).map(|file| Box::new(file) as _),
                };
                content.map_err(CopyError::Source).and_then(|mut content| {
                    place_verified(
                        &mut content,
                        None,
                        &album_dir,
                        &dest_name,
                        source.modified,
                        cancel,
                        &mut |bytes| on_event(ImportEvent::Bytes(bytes)),
                        after_sync,
                    )
                })
            }
        };
        match copied {
            Ok(sha256) => {
                mismatches_in_a_row = 0;
                let destination = album_dir.join(&dest_name);
                // Read from the drive: its file system may keep a coarser
                // time than the card's.
                let modified = fs::metadata(&destination)
                    .and_then(|metadata| metadata.modified())
                    .map_err(Error::io(&destination))?;
                let record = FileRecord {
                    // A raw file in its subfolder is the same photo as the
                    // JPEG of that name beside it.
                    stem: split_extension(file_part(&dest_name)).0.to_string(),
                    name: dest_name,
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
                filling.add(record, looker)?;
                if filling.unlisted.len() >= FILES_IN_A_GROUP {
                    filling.list(library, looker, on_event)?;
                }
                let outcome = Outcome::Copied {
                    destination,
                    renamed,
                };
                finish(report, on_event, Some(sha256), outcome);
            }
            Err(CopyError::Cancelled) => {
                report.cancelled = true;
                break;
            }
            Err(CopyError::Destination(error)) => {
                report.stopped_by = Some(destination_error(library.root(), &source, error));
                break;
            }
            Err(error @ (CopyError::Source(_) | CopyError::Mismatch)) => {
                // A file the origin cannot give says nothing of the drive.
                if matches!(error, CopyError::Mismatch) {
                    mismatches_in_a_row += 1;
                }
                let reason = error.to_string();
                finish(report, on_event, None, Outcome::Failed { reason });
                if mismatches_in_a_row == MISMATCHES_BEFORE_STOPPING {
                    report.stopped_by = Some(Error::DriveFaulty {
                        drive: library.root().to_path_buf(),
                        failures: mismatches_in_a_row,
                    });
                    break;
                }
            }
        }
    }

    Ok(())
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
        assert_eq!(listed[FILES_IN_A_GROUP - 1], FILES_IN_A_GROUP);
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
                } => (
                    file_part(destination.to_str().unwrap()).to_string(),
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
