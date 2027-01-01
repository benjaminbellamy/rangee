//! Everything that differs per operating system. Only Linux is written so far.

#[cfg(not(target_os = "linux"))]
compile_error!("rangee-core has only its Linux platform layer so far");

use std::ffi::CString;
use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// Asks the kernel to forget its cached copy of `file`, so that the next read
/// comes from the drive. The file must have been synced first: dirty pages are
/// not dropped.
pub fn drop_page_cache(file: &File) -> io::Result<()> {
    // SAFETY: the descriptor is valid for the lifetime of `file`.
    let code = unsafe { libc::posix_fadvise(file.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code))
    }
}

/// Has the file system holding `path` write to the drive everything that
/// still waits in memory, in one go. A network share may do nothing of it:
/// `File::sync_all` remains to be asked of each file that matters, and costs
/// next to nothing after this.
pub fn sync_file_system(path: &Path) -> io::Result<()> {
    let directory = File::open(path)?;
    // SAFETY: the descriptor is valid for the lifetime of `directory`.
    if unsafe { libc::syncfs(directory.as_raw_fd()) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Whether a file goes from `a` to `b` by changing its name only. Where this
/// says yes the system may still refuse, as between two network folders.
pub fn on_same_file_system(a: &Path, b: &Path) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    Ok(std::fs::metadata(a)?.dev() == std::fs::metadata(b)?.dev())
}

/// Bytes an unprivileged user can still write on the file system holding `path`.
pub fn available_space(path: &Path) -> io::Result<u64> {
    let stats = file_system_stats(path)?;
    Ok(stats.f_bavail * stats.f_frsize)
}

/// Size in bytes of the file system holding `path`.
pub fn total_space(path: &Path) -> io::Result<u64> {
    let stats = file_system_stats(path)?;
    Ok(stats.f_blocks * stats.f_frsize)
}

/// Whether the file system holding `path` is mounted read-only, as a memory
/// card with its lock switch on is.
pub fn is_read_only(path: &Path) -> crate::Result<bool> {
    let stats = file_system_stats(path).map_err(crate::Error::io(path))?;
    Ok(stats.f_flag & libc::ST_RDONLY != 0)
}

fn file_system_stats(path: &Path) -> io::Result<libc::statvfs> {
    let c_path = CString::new(path.as_os_str().as_bytes())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `c_path` is NUL-terminated and `stats` is writable.
    if unsafe { libc::statvfs(c_path.as_ptr(), stats.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: statvfs succeeded, so it filled the structure.
    Ok(unsafe { stats.assume_init() })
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
