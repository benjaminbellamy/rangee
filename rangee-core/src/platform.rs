//! Everything that differs per operating system. Linux and macOS are written
//! so far.

use std::fs::File;
use std::io;
use std::path::Path;

#[cfg(target_os = "linux")]
#[path = "platform/linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "platform/macos.rs"]
pub(crate) mod system;
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
compile_error!("rangee-core has no platform layer for this system yet");

/// What a file system says of itself, in bytes.
pub(crate) struct Room {
    /// What an unprivileged user can still write.
    available: u64,
    total: u64,
    read_only: bool,
}

/// Asks the kernel to forget its cached copy of `file`, so that the next read
/// comes from the drive. The file must have been synced first: dirty pages are
/// not dropped.
pub fn drop_page_cache(file: &File) -> io::Result<()> {
    system::drop_page_cache(file)
}

/// Has the file system holding `path` write to the drive everything that
/// still waits in memory, in one go. A network share may do nothing of it:
/// `File::sync_all` remains to be asked of each file that matters, and costs
/// next to nothing after this.
pub fn sync_file_system(path: &Path) -> io::Result<()> {
    system::sync_file_system(path)
}

/// Whether a file goes from `a` to `b` by changing its name only. Where this
/// says yes the system may still refuse, as between two network folders.
pub fn on_same_file_system(a: &Path, b: &Path) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    Ok(std::fs::metadata(a)?.dev() == std::fs::metadata(b)?.dev())
}

/// Bytes an unprivileged user can still write on the file system holding `path`.
pub fn available_space(path: &Path) -> io::Result<u64> {
    Ok(system::room(path)?.available)
}

/// Size in bytes of the file system holding `path`.
pub fn total_space(path: &Path) -> io::Result<u64> {
    Ok(system::room(path)?.total)
}

/// Whether the file system holding `path` is mounted read-only, as a memory
/// card with its lock switch on is.
pub fn is_read_only(path: &Path) -> crate::Result<bool> {
    Ok(system::room(path)
        .map_err(crate::Error::io(path))?
        .read_only)
}

/// True when a read failed because the drive or the file system could not
/// return the data. Btrfs answers this way for a block whose checksum is wrong.
pub fn is_device_read_error(error: &io::Error) -> bool {
    error.raw_os_error() == Some(libc::EIO)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_can_be_written_to_is_not_read_only() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!is_read_only(dir.path()).unwrap());
        assert!(is_read_only(&dir.path().join("missing")).is_err());
    }
}
