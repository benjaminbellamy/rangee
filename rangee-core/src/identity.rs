//! Which library a drive holds, and which copy of it the drive is: a small
//! file at the root of the drive, beside the master database but not
//! rebuilt with it.

use std::fs;
use std::io;
use std::path::Path;

use crate::error::{Error, Result};
use crate::folder_db::{RANGEE_DIR, write_atomically};

const FILE_NAME: &str = "IDENTITY";

/// Who a drive is among the drives that hold the same photos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// The same on every drive that holds a copy of the same library.
    pub library: String,
    /// Its own on each drive.
    pub copy: String,
}

impl Identity {
    /// The identity written on the drive, or `None` when it has none yet.
    pub fn read(root: &Path) -> Result<Option<Identity>> {
        let path = root.join(RANGEE_DIR).join(FILE_NAME);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(Error::io(&path)(error)),
        };
        let value = |key: &str| {
            text.lines()
                .find_map(|line| line.strip_prefix(key)?.strip_prefix(' '))
                .filter(|value| is_identifier(value))
                .map(str::to_string)
        };
        match (value("library"), value("copy")) {
            (Some(library), Some(copy)) => Ok(Some(Identity { library, copy })),
            _ => Err(Error::Identity(path)),
        }
    }

    /// The identity of the drive, given to it now if it had none: a library
    /// of its own, of which it is the first copy.
    pub fn of(root: &Path) -> Result<Identity> {
        if let Some(identity) = Identity::read(root)? {
            return Ok(identity);
        }
        let identity = Identity {
            library: new_identifier(root)?,
            copy: new_identifier(root)?,
        };
        identity.write(root)?;
        Ok(identity)
    }

    /// Makes the drive, which has no identity yet, a new copy of `library`.
    pub fn new_copy_of(library: &str, root: &Path) -> Result<Identity> {
        let identity = Identity {
            library: library.to_string(),
            copy: new_identifier(root)?,
        };
        identity.write(root)?;
        Ok(identity)
    }

    fn write(&self, root: &Path) -> Result<()> {
        write_atomically(
            &root.join(RANGEE_DIR).join(FILE_NAME),
            &format!("library {}\ncopy {}\n", self.library, self.copy),
        )
    }
}

fn is_identifier(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Drawn at random, so that two drives never share one by accident.
fn new_identifier(root: &Path) -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|error| Error::io(root)(io::Error::from(error)))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drive() -> tempfile::TempDir {
        let drive = tempfile::tempdir().unwrap();
        fs::create_dir(drive.path().join(RANGEE_DIR)).unwrap();
        drive
    }

    #[test]
    fn a_drive_without_identity_has_none_until_it_is_given_one() {
        let drive = drive();
        assert_eq!(Identity::read(drive.path()).unwrap(), None);
        let given = Identity::of(drive.path()).unwrap();
        assert_ne!(given.library, given.copy);
        assert_eq!(Identity::read(drive.path()).unwrap(), Some(given));
    }

    #[test]
    fn the_identity_of_a_drive_stays_the_same() {
        let drive = drive();
        let first = Identity::of(drive.path()).unwrap();
        assert_eq!(Identity::of(drive.path()).unwrap(), first);
    }

    #[test]
    fn two_drives_are_given_different_libraries_and_copies() {
        let (one, other) = (drive(), drive());
        let (one, other) = (
            Identity::of(one.path()).unwrap(),
            Identity::of(other.path()).unwrap(),
        );
        assert_ne!(one.library, other.library);
        assert_ne!(one.copy, other.copy);
    }

    #[test]
    fn an_identity_that_cannot_be_read_is_an_error_and_is_not_replaced() {
        let drive = drive();
        let path = drive.path().join(RANGEE_DIR).join(FILE_NAME);
        fs::write(&path, "library abc\n").unwrap();
        assert!(matches!(
            Identity::of(drive.path()),
            Err(Error::Identity(_))
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), "library abc\n");
    }
}
