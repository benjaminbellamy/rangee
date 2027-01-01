//! Copies one file into an album and proves the copy by reading it back.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use sha2::{Digest, Sha256};

use crate::folder_db::RANGEE_DIR;
use crate::hash::{CHUNK_SIZE, to_hex};
use crate::platform::drop_page_cache;

/// Files being copied wait here until they are verified, so an album never
/// shows a file that has not been proven identical to its source.
const INCOMING_DIR: &str = "incoming";

#[derive(Debug, thiserror::Error)]
pub enum CopyError {
    #[error("cannot read the source: {0}")]
    Source(io::Error),
    #[error("cannot write to the library: {0}")]
    Destination(io::Error),
    #[error("the copy read back from the library differs from the source")]
    Mismatch,
    #[error("the file no longer matches the checksum its library keeps of it")]
    Damaged,
    #[error("cancelled")]
    Cancelled,
}

/// Copies what `source` hands over to `album_dir/dest_name` and returns its
/// SHA-256, for a source that is not a file of the computer. `size` is what
/// the source said the file weighs: handing over fewer or more bytes is a
/// failure of the source, so a transfer cut short is never taken for a file.
///
/// `on_bytes` is called as in [`copy_verified`].
pub fn copy_verified_from(
    source: &mut dyn Read,
    size: u64,
    album_dir: &Path,
    dest_name: &str,
    modified: SystemTime,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<String, CopyError> {
    place_verified(
        source,
        Some(size),
        album_dir,
        dest_name,
        modified,
        cancel,
        on_bytes,
        &|_| {},
    )
}

/// Copies `source` to `album_dir/dest_name` and returns its SHA-256.
///
/// `on_bytes` is called with the size of each chunk, once when it is written
/// and once when it is read back, so a file reports twice its size in total.
pub fn copy_verified(
    source: &Path,
    album_dir: &Path,
    dest_name: &str,
    modified: SystemTime,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<String, CopyError> {
    copy_verified_with(
        source,
        album_dir,
        dest_name,
        modified,
        cancel,
        on_bytes,
        &|_| {},
    )
}

/// `after_sync` runs between writing the copy and reading it back; tests use
/// it to damage the copy the way a failing drive would.
pub(crate) fn copy_verified_with(
    source: &Path,
    album_dir: &Path,
    dest_name: &str,
    modified: SystemTime,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
    after_sync: &dyn Fn(&Path),
) -> Result<String, CopyError> {
    let mut reader = File::open(source).map_err(CopyError::Source)?;
    place_verified(
        &mut reader,
        None,
        album_dir,
        dest_name,
        modified,
        cancel,
        on_bytes,
        after_sync,
    )
}

/// Copies what `source` hands over, one file on its own; what
/// [`copy_verified_from`] and [`copy_verified_with`] have in common.
#[allow(clippy::too_many_arguments)]
fn place_verified(
    source: &mut dyn Read,
    size: Option<u64>,
    album_dir: &Path,
    dest_name: &str,
    modified: SystemTime,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
    after_sync: &dyn Fn(&Path),
) -> Result<String, CopyError> {
    let partial = write_aside(
        source, size, album_dir, dest_name, modified, cancel, on_bytes,
    )?;
    send_to_drive(&partial.path).inspect_err(|_| partial.discard())?;
    after_sync(&partial.path);
    partial.prove(cancel, on_bytes)?;
    let destination = album_dir.join(dest_name);
    partial.put_at(&destination)?;
    make_entries_last(destination.parent().unwrap_or(album_dir))?;
    Ok(partial.hash)
}

/// A copy written in the waiting area of an album, not proven yet. The steps
/// that remain, in this order: have it sent to the drive (`send_to_drive`),
/// `prove` it, `put_at` its place, and `make_entries_last` for the folder it
/// is in. An import takes each step for several files at a time, for a hard
/// disk is slow at each thing it is asked to finish.
pub(crate) struct Partial {
    pub(crate) path: PathBuf,
    /// Of what the source handed over.
    pub(crate) hash: String,
}

/// The name of a file while it waits. `dest_name` may lead into a subfolder;
/// the waiting area is flat.
pub(crate) fn waiting_name(dest_name: &str) -> String {
    dest_name.replace('/', "-")
}

/// Writes what `source` hands over in the waiting area of the album.
pub(crate) fn write_aside(
    source: &mut dyn Read,
    size: Option<u64>,
    album_dir: &Path,
    dest_name: &str,
    modified: SystemTime,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<Partial, CopyError> {
    let incoming = album_dir.join(RANGEE_DIR).join(INCOMING_DIR);
    fs::create_dir_all(&incoming).map_err(CopyError::Destination)?;
    // The same name each time: what an import cut short left there is
    // written over by the next one.
    let path = incoming.join(waiting_name(dest_name));
    match write(source, size, &path, modified, cancel, on_bytes) {
        Ok(hash) => Ok(Partial { path, hash }),
        Err(error) => {
            // The copy already failed and that failure is what gets reported;
            // a leftover partial file stays hidden and is overwritten next time.
            let _ = fs::remove_file(&path);
            Err(error)
        }
    }
}

/// Waits until the drive holds the file, and forgets what memory holds of
/// it, so that it is then read from the drive.
pub(crate) fn send_to_drive(partial: &Path) -> Result<(), CopyError> {
    File::open(partial)
        .and_then(|file| {
            file.sync_all()?;
            drop_page_cache(&file)
        })
        .map_err(CopyError::Destination)
}

/// Waits until the drive holds the names of the files put in `folder`.
pub(crate) fn make_entries_last(folder: &Path) -> Result<(), CopyError> {
    File::open(folder)
        .and_then(|dir| dir.sync_all())
        .map_err(CopyError::Destination)
}

impl Partial {
    /// Takes the copy away. It is not in the album yet: one that cannot be
    /// removed stays hidden, and is overwritten next time.
    pub(crate) fn discard(&self) {
        let _ = fs::remove_file(&self.path);
    }

    /// Reads the copy back and compares it with what the source handed
    /// over. A copy that differs, or could not be read to its end, is taken
    /// away.
    pub(crate) fn prove(
        &self,
        cancel: &AtomicBool,
        on_bytes: &mut dyn FnMut(u64),
    ) -> Result<(), CopyError> {
        self.read_back(cancel, on_bytes)
            .inspect_err(|_| self.discard())
    }

    fn read_back(
        &self,
        cancel: &AtomicBool,
        on_bytes: &mut dyn FnMut(u64),
    ) -> Result<(), CopyError> {
        let mut copy = File::open(&self.path).map_err(CopyError::Destination)?;
        let mut buffer = vec![0u8; CHUNK_SIZE];
        let mut hasher = Sha256::new();
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(CopyError::Cancelled);
            }
            let read = copy.read(&mut buffer).map_err(CopyError::Destination)?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            on_bytes(read as u64);
        }
        if to_hex(&hasher.finalize()) != self.hash {
            return Err(CopyError::Mismatch);
        }
        Ok(())
    }

    /// Moves the copy to its place in the album.
    pub(crate) fn put_at(&self, destination: &Path) -> Result<(), CopyError> {
        if let Some(folder) = destination.parent() {
            fs::create_dir_all(folder).map_err(CopyError::Destination)?;
        }
        rename_to_free(&self.path, destination).map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                self.discard();
            }
            CopyError::Destination(error)
        })
    }
}

/// Renames a file to a name that must be free: `rename` alone would silently
/// replace an existing photo.
pub(crate) fn rename_to_free(from: &Path, to: &Path) -> io::Result<()> {
    if to.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} already exists", to.display()),
        ));
    }
    fs::rename(from, to)
}

/// Removes the waiting area once no copy is in progress, so a finished album
/// holds nothing but its files and its database.
pub(crate) fn remove_empty_incoming(album_dir: &Path) -> io::Result<()> {
    match fs::remove_dir(album_dir.join(RANGEE_DIR).join(INCOMING_DIR)) {
        Err(error)
            if error.kind() != io::ErrorKind::NotFound
                && error.kind() != io::ErrorKind::DirectoryNotEmpty =>
        {
            Err(error)
        }
        _ => Ok(()),
    }
}

/// Writes a file and returns the hash of what was written.
fn write(
    reader: &mut dyn Read,
    size: Option<u64>,
    partial: &Path,
    modified: SystemTime,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<String, CopyError> {
    let mut writer = File::create(partial).map_err(CopyError::Destination)?;
    let mut buffer = vec![0u8; CHUNK_SIZE];

    let mut source_hasher = Sha256::new();
    let mut handed_over = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(CopyError::Cancelled);
        }
        let read = reader.read(&mut buffer).map_err(CopyError::Source)?;
        if read == 0 {
            break;
        }
        source_hasher.update(&buffer[..read]);
        writer
            .write_all(&buffer[..read])
            .map_err(CopyError::Destination)?;
        handed_over += read as u64;
        on_bytes(read as u64);
    }
    if let Some(size) = size
        && size != handed_over
    {
        return Err(CopyError::Source(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{handed_over} bytes handed over where {size} were announced"),
        )));
    }
    writer
        .set_modified(modified)
        .map_err(CopyError::Destination)?;
    Ok(to_hex(&source_hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash::hash_file;

    fn never() -> AtomicBool {
        AtomicBool::new(false)
    }

    #[test]
    fn copies_and_keeps_the_modification_time() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("a.jpg");
        fs::write(&source, vec![7u8; 3 * CHUNK_SIZE + 5]).unwrap();
        let modified = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        let album = dir.path().join("album");
        fs::create_dir(&album).unwrap();

        let mut reported = 0;
        let hash = copy_verified(&source, &album, "a.jpg", modified, &never(), &mut |n| {
            reported += n
        })
        .unwrap();

        let copy = album.join("a.jpg");
        assert_eq!(hash, hash_file(&source).unwrap());
        assert_eq!(hash, hash_file(&copy).unwrap());
        assert_eq!(fs::metadata(&copy).unwrap().modified().unwrap(), modified);
        assert_eq!(reported, 2 * (3 * CHUNK_SIZE as u64 + 5));
    }

    #[test]
    fn what_a_source_hands_over_is_copied_like_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let bytes = vec![9u8; 2 * CHUNK_SIZE + 3];
        let modified = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);

        let hash = copy_verified_from(
            &mut io::Cursor::new(&bytes),
            bytes.len() as u64,
            dir.path(),
            "a.jpg",
            modified,
            &never(),
            &mut |_| {},
        )
        .unwrap();

        let copy = dir.path().join("a.jpg");
        assert_eq!(fs::read(&copy).unwrap(), bytes);
        assert_eq!(hash, hash_file(&copy).unwrap());
        assert_eq!(fs::metadata(&copy).unwrap().modified().unwrap(), modified);
    }

    #[test]
    fn a_transfer_cut_short_never_appears_in_the_album() {
        /// Hands over its bytes, then fails the way an unplugged device does.
        struct Unplugged(io::Cursor<Vec<u8>>);
        impl Read for Unplugged {
            fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
                match self.0.read(buffer)? {
                    0 => Err(io::Error::other("unplugged")),
                    read => Ok(read),
                }
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let incoming = dir.path().join(RANGEE_DIR).join(INCOMING_DIR);

        let failed = copy_verified_from(
            &mut Unplugged(io::Cursor::new(vec![1u8; 10])),
            20,
            dir.path(),
            "a.jpg",
            SystemTime::now(),
            &never(),
            &mut |_| {},
        );
        // The same ten bytes with no failure said, where twenty were announced.
        let short = copy_verified_from(
            &mut io::Cursor::new(vec![1u8; 10]),
            20,
            dir.path(),
            "b.jpg",
            SystemTime::now(),
            &never(),
            &mut |_| {},
        );

        assert!(matches!(failed, Err(CopyError::Source(_))));
        assert!(matches!(short, Err(CopyError::Source(_))));
        assert!(!dir.path().join("a.jpg").exists());
        assert!(!dir.path().join("b.jpg").exists());
        assert_eq!(fs::read_dir(incoming).unwrap().count(), 0);
    }

    #[test]
    fn a_damaged_copy_never_appears_in_the_album() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("a.jpg");
        fs::write(&source, b"the original bytes").unwrap();
        let album = dir.path().join("album");
        fs::create_dir(&album).unwrap();

        let damage = |partial: &Path| {
            let mut bytes = fs::read(partial).unwrap();
            bytes[3] ^= 0x01;
            fs::write(partial, bytes).unwrap();
        };
        let result = copy_verified_with(
            &source,
            &album,
            "a.jpg",
            SystemTime::now(),
            &never(),
            &mut |_| {},
            &damage,
        );

        assert!(matches!(result, Err(CopyError::Mismatch)));
        assert!(!album.join("a.jpg").exists());
        let incoming = album.join(RANGEE_DIR).join(INCOMING_DIR);
        assert_eq!(fs::read_dir(incoming).unwrap().count(), 0);
        assert_eq!(fs::read(&source).unwrap(), b"the original bytes");
    }

    #[test]
    fn an_existing_file_is_never_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("a.jpg");
        fs::write(&source, b"new").unwrap();
        let album = dir.path().join("album");
        fs::create_dir(&album).unwrap();
        fs::write(album.join("a.jpg"), b"old").unwrap();

        let result = copy_verified(
            &source,
            &album,
            "a.jpg",
            SystemTime::now(),
            &never(),
            &mut |_| {},
        );

        assert!(matches!(result, Err(CopyError::Destination(_))));
        assert_eq!(fs::read(album.join("a.jpg")).unwrap(), b"old");
    }

    #[test]
    fn cancelling_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("a.jpg");
        fs::write(&source, b"bytes").unwrap();
        let album = dir.path().join("album");
        fs::create_dir(&album).unwrap();

        let result = copy_verified(
            &source,
            &album,
            "a.jpg",
            SystemTime::now(),
            &AtomicBool::new(true),
            &mut |_| {},
        );

        assert!(matches!(result, Err(CopyError::Cancelled)));
        assert!(!album.join("a.jpg").exists());
    }
}
