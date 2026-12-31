//! The files a drive no longer needs to keep: those of a laptop, taken on a
//! trip, that were brought to the drive at home, or thrown away and deleted
//! when the laptop was emptied. The list stays at the root of the drive once
//! the photos are gone, so that they are not taken for new ones when their
//! card is read again.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::folder_db::{FileRecord, RANGEE_DIR, write_atomically};
use crate::names::file_part;
use crate::sync::album_of;

const FILE_NAME: &str = "BROUGHT_HOME";

/// A file that was brought to another drive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BroughtHome {
    pub sha256: String,
    pub size: u64,
    /// In seconds since the Unix epoch.
    pub mtime: i64,
    pub taken_at: String,
    /// When this drive took it in, as a UTC timestamp.
    pub imported_at: String,
    /// The folder it was in on this drive, from its root with `/`.
    pub folder: String,
    /// Its name there, out of the folder of raw files.
    pub name: String,
}

impl BroughtHome {
    pub fn new(folder: &str, record: &FileRecord) -> BroughtHome {
        BroughtHome {
            sha256: record.sha256.clone(),
            size: record.size,
            mtime: record.mtime,
            taken_at: record.taken_at.clone(),
            imported_at: record.imported_at.clone(),
            folder: folder.to_string(),
            name: file_part(&record.name).to_string(),
        }
    }

    fn line(&self) -> String {
        format!(
            "{} {} {} {} {} {}/{}\n",
            self.sha256,
            self.size,
            self.mtime,
            self.taken_at,
            self.imported_at,
            self.folder,
            self.name
        )
    }

    fn of_line(line: &str) -> Option<BroughtHome> {
        // The place comes last: it is the one that may hold spaces.
        let mut parts = line.splitn(6, ' ');
        let mut next = || parts.next();
        let (sha256, size, mtime) = (next()?, next()?, next()?);
        let (taken_at, imported_at) = (next()?, next()?);
        let (folder, name) = next()?.rsplit_once('/')?;
        Some(BroughtHome {
            sha256: sha256.to_string(),
            size: size.parse().ok()?,
            mtime: mtime.parse().ok()?,
            taken_at: taken_at.to_string(),
            imported_at: imported_at.to_string(),
            folder: folder.to_string(),
            name: name.to_string(),
        })
    }
}

fn file(root: &Path) -> PathBuf {
    root.join(RANGEE_DIR).join(FILE_NAME)
}

fn read(root: &Path) -> Result<Vec<BroughtHome>> {
    let path = file(root);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::io(&path)(error)),
    };
    text.lines()
        .map(|line| {
            BroughtHome::of_line(line).ok_or_else(|| Error::BadValue {
                path: path.clone(),
                value: line.to_string(),
            })
        })
        .collect()
}

/// The checksums of the files of the list.
pub(crate) fn checksums(root: &Path) -> Result<HashSet<String>> {
    Ok(read(root)?.into_iter().map(|file| file.sha256).collect())
}

/// The names of the albums the files of the list were in.
pub(crate) fn albums(root: &Path) -> Result<HashSet<String>> {
    let files = read(root)?;
    Ok(files
        .iter()
        .filter_map(|file| album_of(&file.folder))
        .collect())
}

/// Adds files to the list of the drive, but for those it has already.
pub(crate) fn add(root: &Path, files: Vec<BroughtHome>) -> Result<()> {
    let mut all = read(root)?;
    let known: HashSet<String> = all.iter().map(|file| file.sha256.clone()).collect();
    let before = all.len();
    all.extend(
        files
            .into_iter()
            .filter(|file| !known.contains(&file.sha256)),
    );
    if all.len() == before {
        return Ok(());
    }
    let text: String = all.iter().map(BroughtHome::line).collect();
    write_atomically(&file(root), &text)
}

/// The files brought to another drive, by what a card tells of a file
/// without its content being read: its size and its name in lower case.
#[derive(Default)]
pub(crate) struct BroughtFiles(HashMap<(u64, String), Vec<BroughtHome>>);

impl BroughtFiles {
    pub fn read(root: &Path) -> Result<BroughtFiles> {
        let mut files = BroughtFiles::default();
        for file in read(root)? {
            let key = (file.size, file.name.to_lowercase());
            files.0.entry(key).or_default().push(file);
        }
        Ok(files)
    }

    /// The one that seems to be this file, taken or last changed then.
    pub fn find(&self, name: &str, size: u64, taken_at: &str, mtime: i64) -> Option<&BroughtHome> {
        self.0
            .get(&(size, name.to_lowercase()))?
            .iter()
            .find(|file| file.taken_at == taken_at || file.mtime == mtime)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brought(name: &str, sha256: &str) -> BroughtHome {
        BroughtHome {
            sha256: sha256.to_string(),
            size: 12,
            mtime: 1_786_000_000,
            taken_at: "2026-08-14T10:00:00".to_string(),
            imported_at: "2026-08-15T09:00:00Z".to_string(),
            folder: "2026/2026-08 On tour".to_string(),
            name: name.to_string(),
        }
    }

    fn drive() -> tempfile::TempDir {
        let drive = tempfile::tempdir().unwrap();
        fs::create_dir(drive.path().join(RANGEE_DIR)).unwrap();
        drive
    }

    #[test]
    fn files_are_listed_once_whatever_the_times_they_are_added() {
        let drive = drive();
        assert!(read(drive.path()).unwrap().is_empty());
        let (one, two) = (brought("My photo.JPG", "abc"), brought("B.JPG", "def"));
        add(drive.path(), vec![one.clone()]).unwrap();
        add(drive.path(), vec![one.clone(), two.clone()]).unwrap();
        assert_eq!(read(drive.path()).unwrap(), [one, two]);
    }

    #[test]
    fn a_file_is_known_by_its_name_its_size_and_one_of_its_times() {
        let drive = drive();
        add(drive.path(), vec![brought("A.JPG", "abc")]).unwrap();
        let files = BroughtFiles::read(drive.path()).unwrap();
        let (taken, changed) = ("2026-08-14T10:00:00", 1_786_000_000);
        assert!(files.find("a.jpg", 12, taken, 0).is_some());
        assert!(files.find("A.JPG", 12, "", changed).is_some());
        assert!(files.find("A.JPG", 12, "", 0).is_none());
        assert!(files.find("A.JPG", 13, taken, changed).is_none());
        assert!(files.find("B.JPG", 12, taken, changed).is_none());
    }

    #[test]
    fn a_list_that_cannot_be_understood_is_refused_and_kept() {
        let drive = drive();
        fs::write(file(drive.path()), "something\n").unwrap();
        assert!(add(drive.path(), vec![brought("A.JPG", "abc")]).is_err());
        assert_eq!(
            fs::read_to_string(file(drive.path())).unwrap(),
            "something\n"
        );
    }
}
