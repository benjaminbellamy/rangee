//! Deletes from the card the files an import has proven safe on the drive.

use std::fs;
use std::io;
use std::path::PathBuf;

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
    let completed = reports.iter().all(ImportReport::completed);
    let mut cleanup = CleanupReport::default();
    for file in reports.iter().flat_map(|report| &report.files) {
        let path = file.source.path.clone();
        let decision = if completed {
            delete_if_safe(file)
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

fn delete_if_safe(file: &ImportedFile) -> Result<(), KeepReason> {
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

    let source = &file.source;
    let metadata = fs::metadata(&source.path).map_err(error_reason)?;
    let modified = metadata.modified().map_err(error_reason)?;
    if metadata.len() != source.size || modified != source.modified {
        return Err(KeepReason::ChangedOnCard);
    }
    fs::remove_file(&source.path).map_err(error_reason)
}

fn error_reason(error: io::Error) -> KeepReason {
    if error.kind() == io::ErrorKind::ReadOnlyFilesystem {
        KeepReason::ReadOnlyCard
    } else {
        KeepReason::Error(error.to_string())
    }
}
