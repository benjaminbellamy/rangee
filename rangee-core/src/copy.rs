//! Copies one file into an album and proves the copy by reading it back.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use sha2::{Digest, Sha256};

use crate::folder_db::RANGEE_DIR;
use crate::hash::{CHUNK_SIZE, to_hex};
use crate::names::file_part;
use crate::platform::drop_page_cache;

/// Files being copied wait here until they are verified, so an album never
/// shows a file that has not been proven identical to its source.
const INCOMING_DIR: &str = "incoming";

#[derive(Debug, thiserror::Error)]
pub enum CopyError {
    #[error("cannot read the source: {0}")]
    Source(io::Error),
    #[error("cannot write to the drive: {0}")]
    Destination(io::Error),
    #[error("the copy read back from the drive differs from the source")]
    Mismatch,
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

/// Copies what `source` hands over; what [`copy_verified_from`] and
/// [`copy_verified_with`] have in common.
#[allow(clippy::too_many_arguments)]
pub(crate) fn place_verified(
    source: &mut dyn Read,
    size: Option<u64>,
    album_dir: &Path,
    dest_name: &str,
    modified: SystemTime,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
    after_sync: &dyn Fn(&Path),
) -> Result<String, CopyError> {
    let incoming = album_dir.join(RANGEE_DIR).join(INCOMING_DIR);
    fs::create_dir_all(&incoming).map_err(CopyError::Destination)?;
    // `dest_name` may lead into a subfolder; the waiting area is flat.
    let partial = incoming.join(file_part(dest_name));

    let hash = match write_and_read_back(
        source, size, &partial, modified, cancel, on_bytes, after_sync,
    ) {
        Ok(hash) => hash,
        Err(error) => {
            // The copy already failed and that failure is what gets reported;
            // a leftover partial file stays hidden and is overwritten next time.
            let _ = fs::remove_file(&partial);
            return Err(error);
        }
    };

    let destination = album_dir.join(dest_name);
    let folder = destination.parent().unwrap_or(album_dir);
    fs::create_dir_all(folder).map_err(CopyError::Destination)?;
    // `rename` would silently replace an existing photo.
    if destination.exists() {
        let _ = fs::remove_file(&partial);
        return Err(CopyError::Destination(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} already exists", destination.display()),
        )));
    }
    fs::rename(&partial, &destination).map_err(CopyError::Destination)?;
    // The new directory entry is not durable until the directory is synced.
    File::open(folder)
        .and_then(|dir| dir.sync_all())
        .map_err(CopyError::Destination)?;
    Ok(hash)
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

fn write_and_read_back(
    reader: &mut dyn Read,
    size: Option<u64>,
    partial: &Path,
    modified: SystemTime,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
    after_sync: &dyn Fn(&Path),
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
    let source_hash = to_hex(&source_hasher.finalize());

    writer
        .set_modified(modified)
        .map_err(CopyError::Destination)?;
    writer.sync_all().map_err(CopyError::Destination)?;
    drop_page_cache(&writer).map_err(CopyError::Destination)?;
    drop(writer);
    after_sync(partial);

    let mut copy = File::open(partial).map_err(CopyError::Destination)?;
    let mut copy_hasher = Sha256::new();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(CopyError::Cancelled);
        }
        let read = copy.read(&mut buffer).map_err(CopyError::Destination)?;
        if read == 0 {
            break;
        }
        copy_hasher.update(&buffer[..read]);
        on_bytes(read as u64);
    }
    if to_hex(&copy_hasher.finalize()) != source_hash {
        return Err(CopyError::Mismatch);
    }
    Ok(source_hash)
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
