//! Health reports of drives and memory cards, kept on a working drive so
//! that they can be compared over time, and the reading of every file of a
//! card, which is the check a memory card allows: it gives no health data.

use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use crate::folder_db::RANGEE_DIR;
use crate::platform::drop_page_cache;
use crate::{Error, Result};

const REPORTS_DIR: &str = "health-reports";
const CARDS_DIR: &str = "cards";

/// What a report is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// What a drive says of itself, in full.
    Full,
    /// Every file of a card was read.
    Files,
    /// A whole card was read, its empty room included.
    Whole,
    /// How fast it writes and reads was measured.
    Speed,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Full => "full",
            Kind::Files => "files",
            Kind::Whole => "whole",
            Kind::Speed => "speed",
        }
    }

    fn from_word(word: &str) -> Option<Kind> {
        [Kind::Full, Kind::Files, Kind::Whole, Kind::Speed]
            .into_iter()
            .find(|kind| kind.word() == word)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// When it was made, as a UTC timestamp.
    pub when: String,
    pub kind: Kind,
    pub path: PathBuf,
}

/// Where the reports are kept on the working drive `root`: its own, or
/// those of the memory card `card`, told by a name that stays the same
/// each time that card is plugged in.
pub fn reports_dir(root: &Path, card: Option<&str>) -> PathBuf {
    let reports = root.join(RANGEE_DIR).join(REPORTS_DIR);
    match card {
        Some(card) => reports.join(CARDS_DIR).join(card),
        None => reports,
    }
}

/// Keeps a report, and returns the file it is in.
pub fn save(dir: &Path, when: &str, kind: Kind, text: &str) -> Result<PathBuf> {
    fs::create_dir_all(dir).map_err(Error::io(dir))?;
    // Timestamps hold colons, which some drives refuse in names.
    let path = dir.join(format!("{} {}.txt", when.replace(':', "."), kind.word()));
    fs::write(&path, text).map_err(Error::io(&path))?;
    Ok(path)
}

/// The reports kept in `dir`, the latest first. Files that are not reports
/// are left out.
pub fn list(dir: &Path) -> Result<Vec<Report>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::io(dir)(error)),
    };
    let mut reports = Vec::new();
    for entry in entries {
        let path = entry.map_err(Error::io(dir))?.path();
        let named = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_suffix(".txt"))
            .and_then(|name| name.rsplit_once(' '));
        if let Some((when, word)) = named
            && let Some(kind) = Kind::from_word(word)
        {
            reports.push(Report {
                when: when.replace('.', ":"),
                kind,
                path,
            });
        }
    }
    reports.sort_by(|a, b| b.when.cmp(&a.when));
    Ok(reports)
}

/// What reading every file of a folder gave.
#[derive(Debug, Default)]
pub struct FilesRead {
    pub files: u64,
    pub bytes: u64,
    pub seconds: f64,
    /// What could not be read, each with why.
    pub unreadable: Vec<(PathBuf, String)>,
    /// Whether it was stopped before the end.
    pub stopped: bool,
}

/// How much is read at once.
const CHUNK: usize = 4 * 1024 * 1024;

/// Reads every file under `root`, from the drive itself and not from what
/// the computer remembers of it, and tells which ones cannot be read.
/// Nothing is written. `progress` is told the bytes read so far, the bytes
/// to read, and the file being read.
pub fn read_all_files(
    root: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64, &Path),
) -> FilesRead {
    let mut read = FilesRead::default();
    let mut files = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        if let Err(error) = list_folder(&folder, &mut folders, &mut files) {
            read.unreadable.push((folder, error.to_string()));
        }
    }
    files.sort();
    let total: u64 = files.iter().map(|(_, size)| size).sum();

    let begun = Instant::now();
    let mut chunk = vec![0; CHUNK];
    for (path, _) in &files {
        if cancel.load(Ordering::Relaxed) {
            read.stopped = true;
            break;
        }
        let mut whole = |read: &mut FilesRead| -> std::io::Result<bool> {
            let mut file = File::open(path)?;
            drop_page_cache(&file)?;
            loop {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(false);
                }
                let got = file.read(&mut chunk)?;
                if got == 0 {
                    return Ok(true);
                }
                read.bytes += got as u64;
                progress(read.bytes, total, path);
            }
        };
        match whole(&mut read) {
            Ok(true) => read.files += 1,
            Ok(false) => read.stopped = true,
            Err(error) => read.unreadable.push((path.clone(), error.to_string())),
        }
    }
    read.seconds = begun.elapsed().as_secs_f64();
    read
}

pub(crate) fn list_folder(
    folder: &Path,
    folders: &mut Vec<PathBuf>,
    files: &mut Vec<(PathBuf, u64)>,
) -> std::io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            folders.push(entry.path());
        } else if kind.is_file() {
            files.push((entry.path(), entry.metadata()?.len()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_are_kept_and_listed_latest_first() {
        let dir = tempfile::tempdir().unwrap();
        let reports = reports_dir(dir.path(), None);
        save(&reports, "2026-12-19T10:00:00Z", Kind::Full, "first").unwrap();
        let second = save(&reports, "2026-12-20T09:30:00Z", Kind::Full, "second").unwrap();
        fs::write(reports.join("notes.txt"), "not a report").unwrap();

        let listed = list(&reports).unwrap();

        assert_eq!(
            listed,
            [
                Report {
                    when: "2026-12-20T09:30:00Z".to_string(),
                    kind: Kind::Full,
                    path: second.clone(),
                },
                Report {
                    when: "2026-12-19T10:00:00Z".to_string(),
                    kind: Kind::Full,
                    path: reports.join("2026-12-19T10.00.00Z full.txt"),
                },
            ]
        );
        assert_eq!(fs::read_to_string(second).unwrap(), "second");
    }

    #[test]
    fn each_card_has_its_own_reports_apart_from_those_of_the_drive() {
        let dir = tempfile::tempdir().unwrap();
        let of_card = reports_dir(dir.path(), Some("serial-0x1234"));
        save(&of_card, "2026-12-19T10:00:00Z", Kind::Files, "card").unwrap();

        assert!(list(&reports_dir(dir.path(), None)).unwrap().is_empty());
        assert!(
            list(&reports_dir(dir.path(), Some("serial-0x9999")))
                .unwrap()
                .is_empty()
        );
        assert_eq!(list(&of_card).unwrap()[0].kind, Kind::Files);
    }

    #[test]
    fn every_file_of_a_folder_is_read_subfolders_included() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("DCIM/100_FUJI")).unwrap();
        fs::write(dir.path().join("DCIM/100_FUJI/DSCF0001.JPG"), vec![1; 5000]).unwrap();
        fs::write(dir.path().join("DCIM/100_FUJI/DSCF0001.RAF"), vec![2; 7000]).unwrap();
        fs::write(dir.path().join("notes.txt"), vec![3; 10]).unwrap();
        let mut told = Vec::new();

        let read = read_all_files(
            dir.path(),
            &AtomicBool::new(false),
            &mut |done, total, _| told.push((done, total)),
        );

        assert_eq!((read.files, read.bytes), (3, 12_010));
        assert!(read.unreadable.is_empty() && !read.stopped);
        assert_eq!(told.last(), Some(&(12_010, 12_010)));
    }

    #[test]
    fn a_file_that_cannot_be_read_is_told_and_the_others_still_are() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("good.jpg"), vec![1; 100]).unwrap();
        // A folder nobody may enter cannot be listed.
        let closed = dir.path().join("closed");
        fs::create_dir(&closed).unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();

        let read = read_all_files(dir.path(), &AtomicBool::new(false), &mut |_, _, _| {});

        fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(read.files, 1);
        assert_eq!(read.unreadable.len(), 1);
        assert_eq!(read.unreadable[0].0, closed);
    }

    #[test]
    fn a_stopped_reading_says_so() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.jpg"), vec![1; 100]).unwrap();

        let read = read_all_files(dir.path(), &AtomicBool::new(true), &mut |_, _, _| {});

        assert!(read.stopped);
        assert_eq!(read.files, 0);
    }
}
