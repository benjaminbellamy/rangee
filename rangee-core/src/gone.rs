//! The files of the albums that were deleted from a drive, kept at its
//! root: a deleted album goes to the trash of the drive whole, with its
//! own database, and cannot say itself that its files left. Bringing two
//! copies of a drive together reads it, so that a deleted album is not put
//! back from the copy that still holds it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::folder_db::{RANGEE_DIR, write_atomically};

const FILE_NAME: &str = "GONE";

/// A file of an album that was deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoneFile {
    /// Where it was on the drive, from its root, with `/`.
    pub place: String,
    pub sha256: String,
    /// When its album was deleted, as `now_utc` writes it.
    pub at: String,
}

fn file(root: &Path) -> PathBuf {
    root.join(RANGEE_DIR).join(FILE_NAME)
}

/// The files of the albums deleted from the drive, in the order they
/// were.
pub fn read(root: &Path) -> Result<Vec<GoneFile>> {
    let path = file(root);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::io(&path)(error)),
    };
    text.lines()
        .map(|line| {
            // The place comes last: it is the one that may hold spaces.
            let mut parts = line.splitn(3, ' ');
            match (parts.next(), parts.next(), parts.next()) {
                (Some(at), Some(sha256), Some(place)) => Ok(GoneFile {
                    place: place.to_string(),
                    sha256: sha256.to_string(),
                    at: at.to_string(),
                }),
                _ => Err(Error::BadValue {
                    path: path.clone(),
                    value: line.to_string(),
                }),
            }
        })
        .collect()
}

/// Adds files to those of the albums deleted from the drive.
pub(crate) fn add(root: &Path, files: &[GoneFile]) -> Result<()> {
    let mut all = read(root)?;
    all.extend_from_slice(files);
    let text: String = all
        .iter()
        .map(|file| format!("{} {} {}\n", file.at, file.sha256, file.place))
        .collect();
    write_atomically(&file(root), &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gone(place: &str, at: &str) -> GoneFile {
        GoneFile {
            place: place.to_string(),
            sha256: "abc".to_string(),
            at: at.to_string(),
        }
    }

    #[test]
    fn the_files_of_deleted_albums_are_kept_one_deletion_after_the_other() {
        let drive = tempfile::tempdir().unwrap();
        fs::create_dir(drive.path().join(RANGEE_DIR)).unwrap();
        assert!(read(drive.path()).unwrap().is_empty());

        let first = [gone(
            "2026/2026-08 On tour/DSCF0001.JPG",
            "2026-12-19T15:00:00Z",
        )];
        let second = [gone(
            "2026/2026-09 Home/raw/DSCF0002.RAF",
            "2026-12-20T15:00:00Z",
        )];
        add(drive.path(), &first).unwrap();
        add(drive.path(), &second).unwrap();
        assert_eq!(
            read(drive.path()).unwrap(),
            [first[0].clone(), second[0].clone()]
        );
    }

    #[test]
    fn a_list_that_cannot_be_understood_is_refused_and_kept() {
        let drive = tempfile::tempdir().unwrap();
        fs::create_dir(drive.path().join(RANGEE_DIR)).unwrap();
        fs::write(file(drive.path()), "something\n").unwrap();
        assert!(matches!(read(drive.path()), Err(Error::BadValue { .. })));
        let more = [gone(
            "2026/2026-08 Tour/DSCF0001.JPG",
            "2026-12-19T15:00:00Z",
        )];
        assert!(add(drive.path(), &more).is_err());
        assert_eq!(
            fs::read_to_string(file(drive.path())).unwrap(),
            "something\n"
        );
    }
}
