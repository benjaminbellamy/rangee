use std::ffi::{CStr, CString, c_char};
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
    // What is read from here on is not kept either.
    // SAFETY: the descriptor is valid for the lifetime of `file`.
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_NOCACHE, 1) } == -1 {
        return Err(io::Error::last_os_error());
    }
    let length = usize::try_from(file.metadata()?.len()).map_err(io::Error::other)?;
    if length == 0 {
        // Nothing to forget, and nothing that can be mapped.
        return Ok(());
    }
    // What memory already holds would still be given: only a mapping of the
    // file can have it thrown away.
    // SAFETY: a new mapping, that is only read, and not even that.
    let map = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            length,
            libc::PROT_READ,
            libc::MAP_SHARED,
            file.as_raw_fd(),
            0,
        )
    };
    if map == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `map` is the mapping made above, of this length, and nothing
    // uses it after it is undone.
    unsafe {
        let dropped = match libc::msync(map, length, libc::MS_SYNC | libc::MS_INVALIDATE) {
            0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        };
        libc::munmap(map, length);
        dropped
    }
}

/// Here the system only begins to write, without saying when it is done:
/// each file has less left to wait for.
pub fn sync_file_system(_path: &Path) -> io::Result<()> {
    // SAFETY: it takes nothing and cannot fail.
    unsafe { libc::sync() };
    Ok(())
}

pub fn room(path: &Path) -> io::Result<Room> {
    let stats = file_system(path)?;
    let block = u64::from(stats.f_bsize);
    Ok(Room {
        available: stats.f_bavail * block,
        total: stats.f_blocks * block,
        read_only: stats.f_flags & libc::MNT_RDONLY as u32 != 0,
    })
}

/// `statfs` rather than `statvfs`, which counts blocks on 32 bits here: too
/// few for a large disk.
pub(crate) fn file_system(path: &Path) -> io::Result<libc::statfs> {
    let c_path = CString::new(path.as_os_str().as_bytes())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let mut stats = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: `c_path` is NUL-terminated and `stats` is writable.
    if unsafe { libc::statfs(c_path.as_ptr(), stats.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: statfs succeeded, so it filled the structure.
    Ok(unsafe { stats.assume_init() })
}

/// A text of what `file_system` gives.
pub(crate) fn text(field: &[c_char]) -> String {
    // SAFETY: the system ends its texts with a NUL, within the field.
    unsafe { CStr::from_ptr(field.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many pages of the file memory holds.
    fn pages_in_memory(file: &File) -> usize {
        let length = file.metadata().unwrap().len() as usize;
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as usize;
        let mut pages = vec![0u8; length.div_ceil(page)];
        unsafe {
            let map = libc::mmap(
                std::ptr::null_mut(),
                length,
                libc::PROT_READ,
                libc::MAP_SHARED,
                file.as_raw_fd(),
                0,
            );
            assert_ne!(map, libc::MAP_FAILED);
            assert_eq!(libc::mincore(map, length, pages.as_mut_ptr().cast()), 0);
            libc::munmap(map, length);
        }
        pages.iter().filter(|page| **page & 1 != 0).count()
    }

    #[test]
    fn a_file_is_forgotten_by_memory() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file");
        std::fs::write(&path, vec![7; 4 * 1024 * 1024]).unwrap();
        let file = File::open(&path).unwrap();
        file.sync_all().unwrap();
        assert!(pages_in_memory(&file) > 0);

        drop_page_cache(&file).unwrap();

        assert_eq!(pages_in_memory(&file), 0);
        assert_eq!(std::fs::read(&path).unwrap(), vec![7; 4 * 1024 * 1024]);
    }
}
