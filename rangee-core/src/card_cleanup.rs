//! Deletes from the card, or from the phone or camera, the files an import
//! has proven safe on the drive.

use std::fs;
use std::io;
use std::path::PathBuf;

use crate::device::{Device, described};
use crate::hash::hash_file_from_drive;
use crate::import::{ImportReport, ImportedFile, Outcome};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeepReason {
    /// The import was cancelled or stopped; nothing is deleted after that.
    ImportIncomplete,
    CopyFailed,
    /// Stored under another name because the album already had this one;
    /// left on the card for a human to look at.
    Renamed,
    /// Size or modification time changed on the card since it was read.
    ChangedOnCard,
    /// The copy already in the library no longer matches its recorded content.
    LibraryCopyDiffers,
    ReadOnlyCard,
    Error(String),
}

#[derive(Debug, Default)]
pub struct CleanupReport {
    pub deleted: Vec<PathBuf>,
    pub kept: Vec<(PathBuf, KeepReason)>,
}

/// Deletes each file of the origin whose copy is verified. Every other file
/// stays, with the reason why. Nothing at all is deleted unless every folder
/// of the import was completed.
pub fn delete_verified_from_card(reports: &[ImportReport]) -> CleanupReport {
    delete_verified(reports, &remove_from_card)
}

/// [`delete_verified_from_card`] for an import from a phone or a camera
/// plugged by USB.
pub fn delete_verified_from_device(device: &dyn Device, reports: &[ImportReport]) -> CleanupReport {
    delete_verified(reports, &|file| remove_from_device(device, file))
}

/// `remove` deletes a file from where it was imported, unless it changed
/// there since it was read.
fn delete_verified(
    reports: &[ImportReport],
    remove: &dyn Fn(&ImportedFile) -> Result<(), KeepReason>,
) -> CleanupReport {
    let completed = reports.iter().all(ImportReport::completed);
    let mut cleanup = CleanupReport::default();
    for file in reports.iter().flat_map(|report| &report.files) {
        let path = file.source.path.clone();
        let decision = if completed {
            proven_safe(file).and_then(|()| remove(file))
        } else {
            Err(KeepReason::ImportIncomplete)
        };
        match decision {
            Ok(()) => cleanup.deleted.push(path),
            Err(reason) => cleanup.kept.push((path, reason)),
        }
    }
    cleanup
}

/// How many files of an import its origin could lose: those copied under
/// their own name or already on the drive, when the import went to its end.
/// Each is still checked when deleted, so fewer may go.
pub fn could_be_deleted(reports: &[ImportReport]) -> usize {
    if !reports.iter().all(ImportReport::completed) {
        return 0;
    }
    reports
        .iter()
        .flat_map(|report| &report.files)
        .filter(|file| {
            matches!(
                file.outcome,
                Outcome::Copied { renamed: false, .. } | Outcome::AlreadyInLibrary { .. }
            )
        })
        .count()
}

/// Whether the copy of a file on the drive is proven the same as the file.
fn proven_safe(file: &ImportedFile) -> Result<(), KeepReason> {
    match &file.outcome {
        Outcome::Failed { .. } => return Err(KeepReason::CopyFailed),
        Outcome::Copied { renamed: true, .. } => return Err(KeepReason::Renamed),
        // Read back from the drive during this import.
        Outcome::Copied { renamed: false, .. } => {}
        Outcome::AlreadyInLibrary { existing } => {
            // That copy was verified in the past, not now.
            let stored = hash_file_from_drive(existing).map_err(error_reason)?;
            if file.sha256.as_deref() != Some(stored.as_str()) {
                return Err(KeepReason::LibraryCopyDiffers);
            }
        }
    }
    Ok(())
}

fn remove_from_card(file: &ImportedFile) -> Result<(), KeepReason> {
    let source = &file.source;
    let metadata = fs::metadata(&source.path).map_err(error_reason)?;
    let modified = metadata.modified().map_err(error_reason)?;
    if metadata.len() != source.size || modified != source.modified {
        return Err(KeepReason::ChangedOnCard);
    }
    fs::remove_file(&source.path).map_err(error_reason)
}

fn remove_from_device(device: &dyn Device, file: &ImportedFile) -> Result<(), KeepReason> {
    let told = |error: crate::Error| KeepReason::Error(error.to_string());
    let held = described(&file.source)
        .ok_or_else(|| KeepReason::Error("not a file of a device".to_string()))?;
    if !device.still_holds(&held).map_err(told)? {
        return Err(KeepReason::ChangedOnCard);
    }
    device.delete(&held).map_err(told)
}

fn error_reason(error: io::Error) -> KeepReason {
    if error.kind() == io::ErrorKind::ReadOnlyFilesystem {
        KeepReason::ReadOnlyCard
    } else {
        KeepReason::Error(error.to_string())
    }
}
