//! Re-reads the files of an album and compares them with their recorded hashes.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::folder_db::{FolderDb, listed_files};
use crate::hash::hash_file_from_drive;
use crate::lock;
use crate::platform::is_device_read_error;
use crate::xmp::sidecar_name;
use crate::{Result, now_utc};

/// Verification dates are saved every this many files, so stopping a long
/// check loses little.
const SAVE_EVERY: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Missing,
    /// The file reads fine but its content is not what was imported.
    ChecksumMismatch,
    /// The drive or the file system refused to return the data.
    DeviceReadError(String),
    Unreadable(String),
}

#[derive(Debug, Default)]
pub struct VerifyReport {
    pub intact: usize,
    /// Files skipped because they were verified after `skip_verified_since`.
    pub skipped: usize,
    pub problems: Vec<(PathBuf, Problem)>,
    /// Files in the album's folder that its database does not know, the XMP
    /// files of its photos left out.
    pub untracked: Vec<PathBuf>,
    pub cancelled: bool,
}

/// Checks every file of one album.
///
/// With `skip_verified_since`, files verified at or after that timestamp are
/// not read again: pass the time a check started to resume it later.
pub fn verify_album(
    album_dir: &Path,
    skip_verified_since: Option<&str>,
    cancel: &AtomicBool,
    on_file: &mut dyn FnMut(&Path),
) -> Result<VerifyReport> {
    let mut folder = FolderDb::open_or_create(album_dir)?;
    // The files of a locked drive are read all the same: only the date is
    // not written.
    let locked = lock::drive_of(album_dir).is_some();
    let files = folder.files()?;
    let mut report = VerifyReport::default();
    let mut verified_now = Vec::new();

    for file in &files {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            break;
        }
        if let (Some(since), Some(verified_at)) = (skip_verified_since, &file.verified_at)
            && verified_at.as_str() >= since
        {
            report.skipped += 1;
            continue;
        }
        let path = album_dir.join(&file.name);
        on_file(&path);
        match hash_file_from_drive(&path) {
            Ok(hash) if hash == file.sha256 => {
                report.intact += 1;
                verified_now.push(file.name.clone());
            }
            Ok(_) => report.problems.push((path, Problem::ChecksumMismatch)),
            Err(error) => report.problems.push((path, read_problem(error))),
        }
        if verified_now.len() >= SAVE_EVERY && !locked {
            folder.set_verified(&verified_now, &now_utc())?;
            verified_now.clear();
        }
    }
    if !locked {
        folder.set_verified(&verified_now, &now_utc())?;
    }

    // The XMP files that go with a photo are not photos: its own, and the
    // one darktable writes for a file (`DSCF1234.RAF.xmp`).
    let sidecars: HashSet<String> = files
        .iter()
        .flat_map(|file| [&file.stem, &file.name])
        .map(|about| sidecar_name(about).to_lowercase())
        .collect();
    for listed in listed_files(album_dir)? {
        let expected = listed.name.is_some_and(|name| {
            sidecars.contains(&name.to_lowercase()) || files.iter().any(|f| f.name == name)
        });
        if !expected {
            report.untracked.push(listed.path);
        }
    }
    report.untracked.sort();
    Ok(report)
}

fn read_problem(error: io::Error) -> Problem {
    if error.kind() == io::ErrorKind::NotFound {
        Problem::Missing
    } else if is_device_read_error(&error) {
        Problem::DeviceReadError(error.to_string())
    } else {
        Problem::Unreadable(error.to_string())
    }
}
