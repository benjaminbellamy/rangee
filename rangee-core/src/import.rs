//! Brings files from a card or a folder into a library, filed by day or by
//! album.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::albums::Change;
use crate::copy::{CopyError, copy_verified_from, copy_verified_with, remove_empty_incoming};
use crate::device::{Device, described};
use crate::folder_db::{FileRecord, FolderDb, PositionOrigin, TAKEN_AT_FORMAT, has_folder_db};
use crate::hash::{hash_file, hash_reader};
use crate::library_db::{AlbumTarget, Library, unix_seconds};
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
    let mut album: Option<(FolderDb, i64, ThumbStore)> = None;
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

        let same_size = library.find_by_size(source.size)?;
        if !same_size.is_empty() {
            let hashed = match device {
                // Fetched once to tell, and once more if it is to be copied:
                // only for a file of a size the drive already holds.
                Some(device) => arriving(device, &source).and_then(hash_reader),
                None => hash_file(&source.path),
            };
            match hashed {
                Ok(hash) => {
                    if let Some(known) = same_size.into_iter().find(|k| k.sha256 == hash) {
                        let outcome = Outcome::AlreadyInLibrary {
                            existing: known.path,
                        };
                        finish(&mut report, on_event, Some(hash), outcome);
                        continue;
                    }
                }
                Err(error) => {
                    let reason = CopyError::Source(error).to_string();
                    finish(&mut report, on_event, None, Outcome::Failed { reason });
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
            album = Some((folder, album_id, ThumbStore::open_or_create(&album_dir)?));
        }
        let (folder, album_id, thumbs) = album.as_mut().expect("just set");

        let wanted = match source.kind {
            Kind::Raw => in_raw_dir(&source.name),
            Kind::Jpeg | Kind::Heif | Kind::Other => source.name.clone(),
        };
        let (dest_name, renamed) = free_name(folder, &album_dir, &wanted)?;
        let copied = match device {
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
            None => copy_verified_with(
                &source.path,
                &album_dir,
                &dest_name,
                source.modified,
                cancel,
                &mut |bytes| on_event(ImportEvent::Bytes(bytes)),
                after_sync,
            ),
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
                folder.insert_file(&record)?;
                // The copy was just read back: reading it again costs little.
                if let Some(taken) = folder.note_how_taken(&record)? {
                    library.keep_how_taken(*album_id, &record.stem, &taken)?;
                }
                library.add_file(*album_id, &record)?;
                // The copy was just read back, so reading it again costs
                // little. One small picture per photo: the first of its
                // files that holds a picture gives it.
                if !thumbs.has(&record.stem)? {
                    match make_thumbnail(&destination) {
                        Ok(Some(jpeg)) => thumbs.put(&record.stem, &jpeg)?,
                        Ok(None) => {}
                        Err(Error::Picture { reason, .. }) => on_event(ImportEvent::NoThumbnail {
                            name: &record.name,
                            reason: &reason,
                        }),
                        Err(error) => return Err(error),
                    }
                }
                let outcome = Outcome::Copied {
                    destination,
                    renamed,
                };
                finish(&mut report, on_event, Some(sha256), outcome);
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
                finish(&mut report, on_event, None, Outcome::Failed { reason });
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

    if let Some((folder, album_id, _)) = &album
        && report.stopped_by.is_none()
    {
        remove_empty_incoming(&album_dir).map_err(Error::io(&album_dir))?;
        let state = folder.write_manifest_and_state()?;
        library.set_album_state(*album_id, &state)?;
    }
    Ok(report)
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

/// The name the file will have in the album: its own, or a numbered one when
/// that name is taken by different content.
fn free_name(folder: &FolderDb, album_dir: &Path, name: &str) -> Result<(String, bool)> {
    let mut candidate = name.to_string();
    let mut n = 1;
    while folder.has_name(&candidate)? || album_dir.join(&candidate).exists() {
        n += 1;
        candidate = numbered(name, n);
    }
    Ok((candidate, n > 1))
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
