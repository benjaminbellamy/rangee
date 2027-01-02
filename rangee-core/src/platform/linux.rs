use std::ffi::CString;
use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use super::Room;

pub fn open_from_drive(path: &Path) -> io::Result<File> {
    let file = File::open(path)?;
    drop_page_cache(&file)?;
    Ok(file)
}

pub fn sync_file(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}

pub fn sync_folder(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}

pub fn file_system_number(path: &Path) -> io::Result<u64> {
    Ok(std::fs::metadata(path)?.dev())
}

/// What a read answers when the drive or the file system could not return
/// the data.
pub const DEVICE_READ_ERRORS: [i32; 1] = [libc::EIO];

fn drop_page_cache(file: &File) -> io::Result<()> {
    // SAFETY: the descriptor is valid for the lifetime of `file`.
    let code = unsafe { libc::posix_fadvise(file.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code))
    }
}

pub fn sync_file_system(path: &Path) -> io::Result<()> {
    let directory = File::open(path)?;
    // SAFETY: the descriptor is valid for the lifetime of `directory`.
    if unsafe { libc::syncfs(directory.as_raw_fd()) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

pub fn room(path: &Path) -> io::Result<Room> {
    let c_path = CString::new(path.as_os_str().as_bytes())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `c_path` is NUL-terminated and `stats` is writable.
    if unsafe { libc::statvfs(c_path.as_ptr(), stats.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: statvfs succeeded, so it filled the structure.
    let stats = unsafe { stats.assume_init() };
    Ok(Room {
        available: stats.f_bavail * stats.f_frsize,
        total: stats.f_blocks * stats.f_frsize,
        read_only: stats.f_flag & libc::ST_RDONLY != 0,
    })
}
