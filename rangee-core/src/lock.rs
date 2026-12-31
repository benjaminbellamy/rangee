//! The lock the user puts on a drive, so that nothing on it is changed by
//! mistake: neither its photos, nor its albums, nor what is said of them. It
//! is kept on the drive, and so holds on every computer.
//!
//! What rangée keeps for itself still changes: the index, the small
//! pictures, what is known of the other drives, and where photos are shared.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::folder_db::{RANGEE_DIR, write_atomically};

pub(crate) const FILE_NAME: &str = "LOCKED";

/// The deepest a folder with a database is under the root of its drive: the
/// trash of a day of an album of several years.
const DEEPEST: usize = 6;

fn file(root: &Path) -> PathBuf {
    root.join(RANGEE_DIR).join(FILE_NAME)
}

pub fn is_locked(root: &Path) -> bool {
    file(root).is_file()
}

pub fn set(root: &Path, locked: bool) -> Result<()> {
    let path = file(root);
    if locked {
        return write_atomically(&path, "");
    }
    match fs::remove_file(&path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(Error::io(&path)(error)),
        _ => Ok(()),
    }
}

/// To be asked before anything on a drive is changed.
pub fn refuse(root: &Path) -> Result<()> {
    match is_locked(root) {
        true => Err(Error::DriveLocked(root.to_path_buf())),
        false => Ok(()),
    }
}

/// The locked drive that holds this folder or file.
pub(crate) fn drive_of(path: &Path) -> Option<&Path> {
    // Itself, and one more for a file in the `.rangee` of the deepest folder.
    path.ancestors()
        .take(DEEPEST + 3)
        .find(|above| is_locked(above))
}
